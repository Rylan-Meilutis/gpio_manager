use crate::pwm_module::PWMManager;
use crate::{check_pwm_values, compute_pwm_values, Callback, InternPullResistorState, LogicLevel, Pin, PinManager, PinMode, PinState, PinType, PwmConfig, TriggerEdge};
use once_cell::sync::Lazy;
use pyo3::prelude::*;
use pyo3::types::PyTuple;
use pyo3::IntoPyObjectExt;
use pyo3::{pyclass, pymethods, Py, PyErr, PyResult, Python};
use rppal::gpio::{Bias, Gpio, InputPin, OutputPin, Trigger};
use std::collections::HashMap;
use std::fmt::Display;
use std::sync::{mpsc, Arc, Mutex, MutexGuard, RwLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};


/// How long a single interrupt poll blocks while waiting for an edge. Between polls all pin locks
/// (and rppal's interrupt lock) are released, so other threads are delayed by at most this long, and
/// Python signals such as Ctrl+C are checked.
const WAIT_POLL_INTERVAL: Duration = Duration::from_millis(100);

const NOT_INPUT_PIN: &str = "Pin not found in input pins (pin is either output or not setup)";
const NOT_OUTPUT_PIN: &str = "Pin not found in output pins (pin is either input or not setup)";

type InputHandle = Arc<RwLock<InputPin>>;
type OutputHandle = Arc<Mutex<OutputPin>>;


fn value_err(msg: impl Into<String>) -> PyErr {
    PyErr::new::<pyo3::exceptions::PyValueError, _>(msg.into())
}


fn runtime_err(action: &str, e: impl Display) -> PyErr {
    PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(format!("Failed to {}: {}", action, e))
}


/// Converts a logic level edge into the physical (voltage) edge for a pin with the given logic level.
fn physical_trigger(trigger_edge: TriggerEdge, logic_level: LogicLevel) -> Trigger {
    match (trigger_edge, logic_level) {
        (TriggerEdge::BOTH, _) => Trigger::Both,
        (TriggerEdge::RISING, LogicLevel::HIGH) | (TriggerEdge::FALLING, LogicLevel::LOW) => Trigger::RisingEdge,
        (TriggerEdge::FALLING, LogicLevel::HIGH) | (TriggerEdge::RISING, LogicLevel::LOW) => Trigger::FallingEdge,
    }
}


/// Converts a physical (voltage) edge into the logic level edge for a pin with the given logic level.
fn logical_edge(trigger: Trigger, logic_level: LogicLevel) -> Option<TriggerEdge> {
    let rising = match trigger {
        Trigger::RisingEdge => true,
        Trigger::FallingEdge => false,
        _ => return None,
    };
    Some(if rising == (logic_level == LogicLevel::HIGH) { TriggerEdge::RISING } else { TriggerEdge::FALLING })
}


/// Converts an interrupt event timestamp into seconds since the unix epoch.
///
/// Kernels before 5.7 report event timestamps using the realtime clock, newer kernels use the
/// monotonic clock (time since boot). A realtime timestamp is always far larger than any realistic
/// uptime, which tells the two apart.
fn event_unix_time(timestamp: Duration) -> f64 {
    let now_unix = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    if timestamp.as_secs() > 1_000_000_000 {
        return timestamp.as_secs_f64();
    }
    let mut ts: libc::timespec = unsafe { std::mem::zeroed() };
    if unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut ts) } != 0 {
        return now_unix.as_secs_f64();
    }
    let now_monotonic = Duration::new(ts.tv_sec as u64, ts.tv_nsec as u32);
    let age = now_monotonic.saturating_sub(timestamp);
    now_unix.saturating_sub(age).as_secs_f64()
}


// Singleton instance of GPIOManager
static GPIO_MANAGER: Lazy<Arc<Mutex<GPIOManager>>> = Lazy::new(|| {
    Arc::new(Mutex::new(GPIOManager::new_singleton().expect("Failed to initialize GPIOManager")))
});


#[pyclass]
/// GPIOManager provides methods to manage GPIO pins and register callbacks.
///
/// Example usage in Python:
///
///
/// ```manager = gpio_manager.GPIOManager()```
///
/// ```manager.add_input_pin(18, gpio_manager.IPinState.PULLUP)```
///
/// ```manager.assign_callback(18, gpio_manager.TriggerEdge.FALLING, button_callback)```
///
/// ```manager.set_output_pin(25, gpio_manager.OPinState.HIGH)```
///
pub struct GPIOManager {
    gpio: Arc<Mutex<PinManager>>,
}


impl GPIOManager {
    /// Internal method to initialize the GPIOManager singleton.
    fn new_singleton() -> PyResult<Self> {
        Ok(Self {
            gpio: Arc::new(Mutex::new(PinManager {
                input_pins: HashMap::new(),
                output_pins: HashMap::new(),
                callbacks: HashMap::new(),
                pwm_setup: HashMap::new(),
            })),
        })
    }
    pub fn get_manager(&self) -> Arc<Mutex<PinManager>> {
        Arc::clone(&self.gpio)
    }

    fn shared(py: Python) -> PyResult<Py<GPIOManager>> {
        let manager = GPIO_MANAGER.lock().unwrap();

        Py::new(py, GPIOManager {
            gpio: Arc::clone(&manager.gpio),
        })
    }

    pub fn new_rust_reference() -> GPIOManager {
        let manager = GPIO_MANAGER.lock().unwrap();
        GPIOManager {
            gpio: Arc::clone(&manager.gpio),
        }
    }

    pub fn is_input_pin(&self, pin_num: u8, manager: &MutexGuard<PinManager>) -> bool {
        manager.input_pins.contains_key(&pin_num)
    }

    pub fn is_output_pin(&self, pin_num: u8, manager: &MutexGuard<PinManager>) -> bool {
        manager.output_pins.contains_key(&pin_num)
    }

    /// Returns the handle and logic level of an input pin. The manager lock is released before
    /// returning, so the caller can lock the pin without blocking other pins.
    fn input_pin(&self, pin_num: u8) -> PyResult<(InputHandle, LogicLevel)> {
        let manager = self.gpio.lock().unwrap();
        match manager.input_pins.get(&pin_num) {
            Some(Pin { pin: PinType::Input(handle), logic_level }) => Ok((Arc::clone(handle), *logic_level)),
            _ => Err(value_err(NOT_INPUT_PIN)),
        }
    }

    /// Returns the handle and logic level of an output pin. The manager lock is released before
    /// returning, so the caller can lock the pin without blocking other pins.
    fn output_pin(&self, pin_num: u8) -> PyResult<(OutputHandle, LogicLevel)> {
        let manager = self.gpio.lock().unwrap();
        match manager.output_pins.get(&pin_num) {
            Some(Pin { pin: PinType::Output(handle), logic_level }) => Ok((Arc::clone(handle), *logic_level)),
            _ => Err(value_err(NOT_OUTPUT_PIN)),
        }
    }

    /// Applies the stored software PWM configuration of a pin to the hardware.
    fn set_pwm(&self, pwm_pin: u8) -> PyResult<()> {
        let (frequency, duty_cycle, logic_level, is_active) = {
            let manager = self.gpio.lock().unwrap();
            let config = manager.pwm_setup.get(&pwm_pin).ok_or_else(|| value_err("Pin not setup for pwm"))?;
            (config.frequency, config.duty_cycle, config.logic_level, config.is_active)
        };
        let (handle, _) = self.output_pin(pwm_pin)?;
        let mut pin = handle.lock().unwrap();
        if !is_active {
            pin.clear_pwm().map_err(|e| runtime_err("stop pwm", e))?;
            if logic_level == LogicLevel::LOW {
                pin.set_high();
            } else {
                pin.set_low();
            }
            return Ok(());
        }
        let duty_cycle = if logic_level == LogicLevel::LOW { 100f64 - duty_cycle } else { duty_cycle };
        pin.set_pwm_frequency(frequency, duty_cycle / 100f64).map_err(|e| runtime_err("set pwm frequency", e))
    }

    fn is_pin_pwm(&self, pin_num: u8) -> bool {
        let pwm = PWMManager::new_rust_reference();
        let pwm = pwm.lock().unwrap();
        pwm.is_pin_pwm(pin_num)
    }

    fn ms_to_duration(&self, ms: Option<f64>) -> Option<Duration> {
        match ms {
            Some(ms) if ms >= 0f64 && ms.is_finite() => Some(Duration::from_secs_f64(ms / 1000f64)),
            _ => None,
        }
    }

    fn write_output(pin: &mut OutputPin, pin_state: PinState, logic_level: LogicLevel) {
        if (pin_state == PinState::HIGH) == (logic_level == LogicLevel::HIGH) {
            pin.set_high();
        } else {
            pin.set_low();
        }
    }

    /// Runs the Python callbacks for an interrupt event. Called on the pin's dispatcher thread
    /// (see assign_callback), never on rppal's interrupt thread.
    fn input_callback(&self, pin_num: u8, event: rppal::gpio::Event) {
        let (callbacks, logic_level) = {
            let manager = self.gpio.lock().unwrap();
            let callbacks = manager.callbacks.get(&pin_num).cloned().unwrap_or_default();
            let logic_level = manager.input_pins.get(&pin_num).map_or(LogicLevel::HIGH, |pin| pin.logic_level);
            (callbacks, logic_level)
        };
        if callbacks.is_empty() {
            return;
        }
        let physical_edge = match event.trigger {
            Trigger::RisingEdge => TriggerEdge::RISING,
            Trigger::FallingEdge => TriggerEdge::FALLING,
            _ => {
                eprintln!("Unknown trigger event");
                return;
            }
        };
        let edge = match logical_edge(event.trigger, logic_level) {
            Some(edge) => edge,
            None => return,
        };
        let trigger_time = event_unix_time(event.timestamp);

        Python::attach(|py| {
            for callback in callbacks {
                // callback.trigger_edge holds the physical edge (see assign_callback)
                if callback.trigger_edge != TriggerEdge::BOTH && callback.trigger_edge != physical_edge {
                    continue;
                }
                let cb = callback.callable.lock().unwrap().clone_ref(py);
                let args = callback.args.lock().unwrap().clone_ref(py);

                let mut new_args: Vec<Py<PyAny>> = Vec::new();
                if callback.send_time {
                    match trigger_time.into_py_any(py) { // Add timestamp as the first argument
                        Ok(obj) => new_args.push(obj),
                        Err(e) => { e.print(py); continue; }
                    }
                }
                if callback.send_edge {
                    match edge.into_py_any(py) { // Add the logic level edge as the second argument
                        Ok(obj) => new_args.push(obj),
                        Err(e) => { e.print(py); continue; }
                    }
                }
                if let Ok(py_tuple) = args.cast_bound::<PyTuple>(py) {
                    for item in py_tuple.iter() {
                        new_args.push(item.unbind());
                    }
                }

                let new_args_tuple = match PyTuple::new(py, new_args) {
                    Ok(tuple) => tuple,
                    Err(e) => { e.print(py); continue; }
                };
                if let Err(e) = cb.call1(py, new_args_tuple) {
                    e.print(py);
                }
            }
        });
    }
}


#[pymethods]
impl GPIOManager {
    #[new]
    /// Initializes a new GPIOManager instance.
    ///
    /// Example usage:
    /// ```manager = gpio_manager.GPIOManager()```
    ///
    fn new(py: Python) -> PyResult<Py<GPIOManager>> {
        GPIOManager::shared(py)
    }


    /// Sets up an input pin but does not assign a callback yet.
    ///
    /// Parameters:
    /// - ```pin_num``` (int): The GPIO pin to configure as input.
    ///
    /// Example usage:
    /// ```manager.add_input_pin(18)```
    ///
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (pin_num, pull_resistor_state = InternPullResistorState::AUTO, logic_level = LogicLevel::HIGH, reset_on_exit = true)
    )]
    fn add_input_pin(&self, pin_num: u8, pull_resistor_state: InternPullResistorState, logic_level: LogicLevel, reset_on_exit: bool) -> PyResult<()> {
        if self.is_pin_pwm(pin_num) {
            return Err(value_err("Pin configured for hardware PWM, please reset the pin to use as regular input pin"));
        }
        let mut manager = self.gpio.lock().unwrap();
        if self.is_output_pin(pin_num, &manager) {
            return Err(value_err("Pin found in output pins (pin is already setup as an output pin"));
        }
        if self.is_input_pin(pin_num, &manager) {
            return Err(value_err("Pin is already setup as an input pin"));
        }
        let gpio = Gpio::new().map_err(|e| runtime_err("access gpio", e))?;
        let pin = gpio.get(pin_num).map_err(|e| runtime_err(&format!("get pin {}", pin_num), e))?;
        let mut input_pin = match pull_resistor_state {
            InternPullResistorState::PULLUP => pin.into_input_pullup(),
            InternPullResistorState::PULLDOWN => pin.into_input_pulldown(),
            InternPullResistorState::EXTERNAL => pin.into_input(),
            InternPullResistorState::AUTO => if logic_level == LogicLevel::HIGH {
                pin.into_input_pulldown()
            } else {
                pin.into_input_pullup()
            },
        };
        input_pin.set_reset_on_drop(reset_on_exit);
        manager.input_pins.insert(pin_num, Pin {
            pin: PinType::Input(Arc::new(RwLock::new(input_pin))),
            logic_level,
        });
        Ok(())
    }

    /// Assigns a callback to an input pin, specifying the edge trigger.
    ///
    /// Parameters:
    /// - ```pin_num``` (int): The GPIO pin.
    /// - ```trigger_edge``` (str): The edge trigger type ("rising", "falling", or "both").
    /// - ```callback``` (function): The callback function to be invoked on pin change.
    /// - ```args``` (tuple): The arguments to pass to the callback function.
    /// - ```debounce_time_ms``` (int): The debounce time in milliseconds.
    ///
    /// Example usage:
    /// ```manager.assign_callback(18, gpio_manager.TriggerEdge.FALLING, button_callback)```
    ///
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (pin_num, callback, trigger_edge = TriggerEdge::BOTH, debounce_time_ms = 2f64, args = None, include_trigger_time = false,
    include_trigger_edge = false))]
    fn assign_callback(
        &self,
        py: Python,
        pin_num: u8,
        callback: Py<PyAny>,
        trigger_edge: TriggerEdge,
        debounce_time_ms: f64,
        args: Option<&Bound<'_, PyTuple>>, // Using Option to allow args to be None
        include_trigger_time: bool,
        include_trigger_edge: bool,
    ) -> PyResult<()> {
        let (handle, logic_level) = self.input_pin(pin_num)?;
        if !callback.bind(py).is_callable() {
            return Err(PyErr::new::<pyo3::exceptions::PyTypeError, _>("Object is not callable"));
        }
        let args = match args {
            Some(args) => args.clone().into_any().unbind(),
            None => PyTuple::empty(py).into_any().unbind(),
        };

        // Callbacks store the physical edge, input_callback compares it against the raw event
        let physical_edge = match physical_trigger(trigger_edge, logic_level) {
            Trigger::RisingEdge => TriggerEdge::RISING,
            Trigger::FallingEdge => TriggerEdge::FALLING,
            _ => TriggerEdge::BOTH,
        };
        let callback = Callback {
            callable: Arc::new(Mutex::new(callback)),
            trigger_edge: physical_edge,
            args: Arc::new(Mutex::new(args)),
            send_time: include_trigger_time,
            send_edge: include_trigger_edge,
        };

        let is_first_callback = {
            let mut manager = self.gpio.lock().unwrap();
            let callbacks = manager.callbacks.entry(pin_num).or_default();
            callbacks.push(callback);
            callbacks.len() == 1
        };

        if is_first_callback {
            let debounce = self.ms_to_duration(Some(debounce_time_ms));
            // rppal's interrupt thread only queues events; a dispatcher thread runs the Python callbacks.
            // Clearing the interrupt joins rppal's thread, so it must never be busy running Python code
            // (which may need the GIL or this pin's lock). The dispatcher exits by itself once the
            // interrupt is cleared and the sender is dropped, so it never has to be joined.
            let (sender, receiver) = mpsc::channel::<rppal::gpio::Event>();
            std::thread::Builder::new()
                .name(format!("gpio-callbacks-{}", pin_num))
                .spawn(move || {
                    for event in receiver {
                        GPIOManager::new_rust_reference().input_callback(pin_num, event);
                    }
                })
                .map_err(|e| {
                    self.gpio.lock().unwrap().callbacks.remove(&pin_num);
                    runtime_err("start callback thread", e)
                })?;
            // Released GIL: this may wait briefly for another thread's edge poll to finish.
            let result = py.detach(|| {
                handle.write().unwrap().set_async_interrupt(Trigger::Both, debounce, move |event| {
                    let _ = sender.send(event);
                })
            });
            if let Err(e) = result {
                self.gpio.lock().unwrap().callbacks.remove(&pin_num);
                return Err(runtime_err("set up interrupt", e));
            }
        }
        Ok(())
    }

    /// Sets up an output pin.
    ///
    /// Parameters:
    /// - ```pin_num``` (int): The GPIO pin to configure as output.
    ///
    /// Example usage:
    /// ```manager.add_output_pin(25)```
    ///
    #[pyo3(signature = (pin_num, pin_state = PinState::LOW, logic_level = LogicLevel::HIGH, reset_on_exit = true))]
    fn add_output_pin(&self, pin_num: u8, pin_state: PinState, logic_level: LogicLevel, reset_on_exit: bool) -> PyResult<()> {
        if self.is_pin_pwm(pin_num) {
            return Err(value_err("Pin configured for hardware PWM, please reset the pin to use as regular input pin"));
        }
        let mut manager = self.gpio.lock().unwrap();
        if self.is_input_pin(pin_num, &manager) {
            return Err(value_err("Pin found in input pins (pin is already setup as an input pin)"));
        }
        if self.is_output_pin(pin_num, &manager) {
            return Err(value_err("Pin is already setup as an output pin"));
        }
        let gpio = Gpio::new().map_err(|e| runtime_err("access gpio", e))?;
        let pin = gpio.get(pin_num).map_err(|e| runtime_err(&format!("get pin {}", pin_num), e))?;
        // Set the requested level before switching to output, so the pin never glitches
        let initial_high = (pin_state == PinState::HIGH) == (logic_level == LogicLevel::HIGH);
        let mut output_pin = if initial_high { pin.into_output_high() } else { pin.into_output_low() };
        output_pin.set_reset_on_drop(reset_on_exit);

        manager.output_pins.insert(pin_num, Pin {
            pin: PinType::Output(Arc::new(Mutex::new(output_pin))),
            logic_level,
        });
        Ok(())
    }

    /// Sets up a PWM output pin.
    ///
    /// Parameters:
    /// - ```pin_num``` (int): The GPIO pin to configure as output.
    /// - ```period_ms``` (int): The period of the PWM signal in milliseconds.
    /// - ```pulse_width_us``` (int): The pulse width of the PWM signal in microseconds.
    ///
    /// Example usage:
    /// ```manager.set_pwm(25, 20, 1200)```
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (pin_num, frequency_hz = None, duty_cycle = None, period_ms = None, pulse_width_ms = None, logic_level = LogicLevel::HIGH, reset_on_exit = true)
    )]
    fn setup_pwm(&self, pin_num: u8, frequency_hz: Option<f64>, duty_cycle: Option<f64>, period_ms: Option<f64>, pulse_width_ms: Option<f64>, logic_level:
    LogicLevel, reset_on_exit: bool) -> PyResult<()> {
        if self.is_pin_pwm(pin_num) {
            return Err(value_err("Pin configured for hardware PWM, please reset the pin to use as regular input pin"));
        }
        check_pwm_values(&frequency_hz, &duty_cycle, &period_ms, &pulse_width_ms)?;
        let (frequency, duty_cycle_percent) = compute_pwm_values(&frequency_hz, &duty_cycle, &period_ms, &pulse_width_ms);
        if pulse_width_ms.is_some() && pulse_width_ms.unwrap() / 1000f64 > 1f64 / frequency {
            return Err(value_err("Pulse width must be less than period (pwm not setup"));
        }

        {
            let manager = self.gpio.lock().unwrap();
            if manager.pwm_setup.contains_key(&pin_num) {
                return Err(value_err("Pin already configured for PWM"));
            } else if self.is_input_pin(pin_num, &manager) {
                return Err(value_err("Pin found in input pins (pin is already setup as an input pin)"));
            } else if self.is_output_pin(pin_num, &manager) {
                return Err(value_err("Pin found in output pins (pin is already setup as an output pin)"));
            }
        }

        self.add_output_pin(pin_num, PinState::LOW, logic_level, reset_on_exit)?;

        let mut manager = self.gpio.lock().unwrap();
        manager.pwm_setup.insert(pin_num, PwmConfig {
            frequency,
            duty_cycle: duty_cycle_percent,
            logic_level,
            is_active: false,
        });
        Ok(())
    }

    #[pyo3(signature = (pin_num, reset_on_exit))]
    fn set_reset_on_exit(&self, pin_num: u8, reset_on_exit: bool) -> PyResult<()> {
        let pin = {
            let manager = self.gpio.lock().unwrap();
            manager.output_pins.get(&pin_num).or_else(|| manager.input_pins.get(&pin_num)).cloned()
        };
        match pin {
            Some(Pin { pin: PinType::Output(handle), .. }) => handle.lock().unwrap().set_reset_on_drop(reset_on_exit),
            Some(Pin { pin: PinType::Input(handle), .. }) => handle.write().unwrap().set_reset_on_drop(reset_on_exit),
            None => return Err(value_err("Pin not found in input or output pins (pin is not setup)")),
        }
        Ok(())
    }

    #[pyo3(signature = (pin_num, duty_cycle = 0f64))]
    fn set_pwm_duty_cycle(&self, pin_num: u8, duty_cycle: f64) -> PyResult<()> {
        if duty_cycle > 100f64 || duty_cycle < 0f64 {
            return Err(value_err(format!("Duty cycle must be between 0 and 100, The value {} does not meet this condition", duty_cycle)));
        }
        {
            let mut manager = self.gpio.lock().unwrap();
            let config = manager.pwm_setup.get_mut(&pin_num).ok_or_else(|| value_err("Pin not setup for PWM"))?;
            config.duty_cycle = duty_cycle;
        }
        self.set_pwm(pin_num)
    }

    #[pyo3(signature = (pin_num, frequency_hz))]
    fn set_pwm_frequency(&self, pin_num: u8, frequency_hz: f64) -> PyResult<()> {
        if frequency_hz < 0f64 {
            return Err(value_err(format!("Frequency must be greater than 0, The value {} does not meet this condition", frequency_hz)));
        }
        {
            let mut manager = self.gpio.lock().unwrap();
            let config = manager.pwm_setup.get_mut(&pin_num).ok_or_else(|| value_err("Pin not setup for pwm"))?;
            config.frequency = frequency_hz;
        }
        self.set_pwm(pin_num)
    }

    #[pyo3(signature = (pin_num, period_ms))]
    fn set_pwm_period(&self, pin_num: u8, period_ms: f64) -> PyResult<()> {
        if period_ms < 0f64 {
            return Err(value_err(format!("period must be greater than 0, The value {} does not meet this condition", period_ms)));
        }
        {
            let mut manager = self.gpio.lock().unwrap();
            let config = manager.pwm_setup.get_mut(&pin_num).ok_or_else(|| value_err("Pin not setup for pwm"))?;
            config.frequency = 1f64 / (period_ms / 1000f64);
        }
        self.set_pwm(pin_num)
    }


    #[pyo3(signature = (pin_num, pulse_width_ms))]
    fn set_pwm_pulse_width(&self, pin_num: u8, pulse_width_ms: f64) -> PyResult<()> {
        if pulse_width_ms < 0f64 {
            return Err(value_err(format!("period must be greater than 0, The value {} does not meet this condition", pulse_width_ms)));
        }
        {
            let mut manager = self.gpio.lock().unwrap();
            let config = manager.pwm_setup.get_mut(&pin_num).ok_or_else(|| value_err("Pin not setup for pwm"))?;
            let frequency = config.frequency;
            if pulse_width_ms / 1000f64 > 1f64 / frequency {
                return Err(value_err("Pulse width must be less than period"));
            }
            config.duty_cycle = pulse_width_ms / ((1f64 / frequency) * 1000f64) * 100f64;
        }
        self.set_pwm(pin_num)
    }


    #[pyo3(signature = (pin_num))]
    fn start_pwm(&self, pin_num: u8) -> PyResult<()> {
        {
            let mut manager = self.gpio.lock().unwrap();
            let config = manager.pwm_setup.get_mut(&pin_num).ok_or_else(|| value_err(NOT_OUTPUT_PIN))?;
            config.is_active = true;
        }
        self.set_pwm(pin_num)
    }


    #[pyo3(signature = (pin_num))]
    fn stop_pwm(&self, pin_num: u8) -> PyResult<()> {
        {
            let mut manager = self.gpio.lock().unwrap();
            let config = manager.pwm_setup.get_mut(&pin_num).ok_or_else(|| value_err(NOT_OUTPUT_PIN))?;
            config.is_active = false;
        }
        self.set_pwm(pin_num)
    }


    /// Sets the state of an output pin.
    ///
    /// Parameters:
    /// - ```pin_num``` (int): The GPIO pin.
    /// - ```state``` (bool): The desired state (True for high, False for low).
    ///
    /// Example usage:
    /// ```manager.set_output_pin(25, True)```
    #[pyo3(signature = (pin_num, pin_state))]
    fn set_output_pin(&self, pin_num: u8, pin_state: PinState) -> PyResult<()> {
        {
            let manager = self.gpio.lock().unwrap();
            if self.is_input_pin(pin_num, &manager) {
                return Err(value_err("Pin found in input pins (pin is setup as an input pin)"));
            }
            if manager.pwm_setup.contains_key(&pin_num) {
                return Err(value_err("Pin configured for PWM, please reset the pin to use as regular output pin"));
            }
        }
        let (handle, logic_level) = self.output_pin(pin_num)?;
        GPIOManager::write_output(&mut handle.lock().unwrap(), pin_state, logic_level);
        Ok(())
    }

    /// Polls the current state of an input pin.
    ///
    /// Parameters:
    /// - ```pin_num``` (int): The GPIO pin to poll.
    ///
    /// Returns:
    /// - ```bool```: The current state of the pin (True for high, False for low).
    ///
    /// Example usage:
    /// ```state = manager.poll_pin(18)```
    ///
    #[pyo3(signature = (pin_num))]
    fn get_pin(&self, pin_num: u8) -> PyResult<PinState> {
        if self.is_output_pin(pin_num, &self.gpio.lock().unwrap()) {
            return Err(value_err("Pin found in output pins (pin is already setup as an output pin)"));
        }
        let (handle, logic_level) = self.input_pin(pin_num)?;
        // Shared access, so this works even while another thread waits for an edge on the pin
        let is_high = handle.read().unwrap().is_high();
        Ok(if is_high == (logic_level == LogicLevel::HIGH) { PinState::HIGH } else { PinState::LOW })
    }

    /// Unassigns a callback from an input pin.
    ///
    /// Parameters:
    /// - ```pin_num``` (int): The GPIO pin whose callback is to be reset.
    ///
    /// Example usage:
    /// ```state = manager.poll_pin(18)```
    ///
    #[pyo3(signature = (pin_num))]
    fn unassign_callbacks(&self, py: Python, pin_num: u8) -> PyResult<()> {
        let (handle, _) = self.input_pin(pin_num)?;
        // Stopping the interrupt joins rppal's interrupt thread; release the GIL in case it is busy.
        // This is safe to call from inside a callback, since callbacks run on a separate dispatcher thread.
        py.detach(|| handle.write().unwrap().clear_async_interrupt())
          .map_err(|e| runtime_err("clear interrupt", e))?;
        self.gpio.lock().unwrap().callbacks.remove(&pin_num);
        Ok(())
    }


    #[pyo3(signature = (pin_num, callback))]
    fn unassign_callback(&self, py: Python, pin_num: u8, callback: Py<PyAny>) -> PyResult<()> {
        if !callback.bind(py).is_callable() {
            return Err(PyErr::new::<pyo3::exceptions::PyTypeError, _>("Object is not callable"));
        }
        self.input_pin(pin_num)?;

        let now_empty = {
            let mut manager = self.gpio.lock().unwrap();
            let callbacks = manager.callbacks.get_mut(&pin_num).ok_or_else(|| value_err("No callbacks are assigned to this pin"))?;
            let index = callbacks
                .iter()
                .position(|registered| registered.callable.lock().unwrap().is(&callback))
                .ok_or_else(|| value_err("Callback is not assigned to this pin"))?;
            callbacks.remove(index);
            callbacks.is_empty()
        };
        if now_empty {
            self.unassign_callbacks(py, pin_num)?;
        }
        Ok(())
    }

    /// Waits for an edge on an input pin, or until the timeout elapses.
    ///
    /// The GIL and all locks are released while waiting, so other Python threads and other pins keep
    /// working. Pins with callbacks assigned can't be waited on (waiting would disable their callbacks).
    #[pyo3(signature = (pin_num, trigger_edge = TriggerEdge::BOTH, timeout_ms = None, debounce_ms = 2f64))]
    fn wait_for_edge(&self, py: Python, pin_num: u8, trigger_edge: TriggerEdge, timeout_ms: Option<f64>, debounce_ms: Option<f64>) -> PyResult<()> {
        self.wait_for_edges(py, vec![pin_num], trigger_edge, timeout_ms, debounce_ms)?;
        Ok(())
    }

    /// Reset the gpio_pin allowing it to be remapped to input or output
    #[pyo3(signature = (pin_num))]
    fn reset_pin(&self, py: Python, pin_num: u8) -> PyResult<()> {
        let (is_input, is_output, has_pwm) = {
            let manager = self.gpio.lock().unwrap();
            (manager.input_pins.contains_key(&pin_num), manager.output_pins.contains_key(&pin_num), manager.pwm_setup.contains_key(&pin_num))
        };

        if is_input {
            self.unassign_callbacks(py, pin_num)?;
            self.set_reset_on_exit(pin_num, true)?;
            let removed = self.gpio.lock().unwrap().input_pins.remove(&pin_num);
            drop(removed); // dropped outside the manager lock
        } else if is_output {
            self.set_reset_on_exit(pin_num, true)?;
            if has_pwm {
                // Stops the software PWM and drives the pin to its inactive level
                self.stop_pwm(pin_num)?;
                self.gpio.lock().unwrap().pwm_setup.remove(&pin_num);
            } else {
                let (handle, logic_level) = self.output_pin(pin_num)?;
                GPIOManager::write_output(&mut handle.lock().unwrap(), PinState::LOW, logic_level);
            }
            let removed = self.gpio.lock().unwrap().output_pins.remove(&pin_num);
            drop(removed);
        }
        Ok(())
    }

    /// Cleanup the GPIO pins by setting all outputs to low and clearing all interrupts
    #[pyo3(signature = ())]
    fn cleanup(&self, py: Python) -> PyResult<()> {
        let pin_nums: Vec<u8> = {
            let manager = self.gpio.lock().unwrap();
            manager.input_pins.keys().chain(manager.output_pins.keys()).copied().collect()
        };
        for pin_num in pin_nums {
            self.reset_pin(py, pin_num)?;
        }
        Ok(())
    }

    /// Inverts the state of an output pin.
    #[pyo3(signature = (pin_num))]
    fn toggle_output_pin(&self, pin_num: u8) -> PyResult<()> {
        if self.gpio.lock().unwrap().pwm_setup.contains_key(&pin_num) {
            return Err(value_err("Pin configured for PWM, please reset the pin to use as regular output pin"));
        }
        let (handle, _) = self.output_pin(pin_num)?;
        handle.lock().unwrap().toggle();
        Ok(())
    }

    /// Returns the logic state an output pin is currently set to.
    #[pyo3(signature = (pin_num))]
    fn get_output_pin_state(&self, pin_num: u8) -> PyResult<PinState> {
        let (handle, logic_level) = self.output_pin(pin_num)?;
        let is_high = handle.lock().unwrap().is_set_high();
        Ok(if is_high == (logic_level == LogicLevel::HIGH) { PinState::HIGH } else { PinState::LOW })
    }

    /// Changes the internal pull resistor of an input pin.
    #[pyo3(signature = (pin_num, pull_resistor_state))]
    fn set_pull_resistor(&self, pin_num: u8, pull_resistor_state: InternPullResistorState) -> PyResult<()> {
        let (handle, logic_level) = self.input_pin(pin_num)?;
        let bias = match pull_resistor_state {
            InternPullResistorState::PULLUP => Bias::PullUp,
            InternPullResistorState::PULLDOWN => Bias::PullDown,
            InternPullResistorState::EXTERNAL => Bias::Off,
            InternPullResistorState::AUTO => if logic_level == LogicLevel::HIGH { Bias::PullDown } else { Bias::PullUp },
        };
        handle.write().unwrap().set_bias(bias);
        Ok(())
    }

    /// Returns the function currently selected for any GPIO pin, including pins not managed by
    /// this library (e.g. pins used by SPI, I2C or UART).
    #[pyo3(signature = (pin_num))]
    fn get_pin_mode(&self, pin_num: u8) -> PyResult<PinMode> {
        {
            let manager = self.gpio.lock().unwrap();
            if manager.input_pins.contains_key(&pin_num) {
                return Ok(PinMode::INPUT);
            }
            if manager.output_pins.contains_key(&pin_num) {
                return Ok(PinMode::OUTPUT);
            }
        }
        let gpio = Gpio::new().map_err(|e| runtime_err("access gpio", e))?;
        let pin = gpio.get(pin_num).map_err(|e| runtime_err(&format!("get pin {}", pin_num), e))?;
        Ok(pin.mode().into())
    }

    /// Returns the raw voltage level (True = high) of any GPIO pin without configuring it.
    /// Unlike get_pin, this ignores the pin's logic level setting.
    #[pyo3(signature = (pin_num))]
    fn read_pin_level(&self, pin_num: u8) -> PyResult<bool> {
        let pin = {
            let manager = self.gpio.lock().unwrap();
            manager.input_pins.get(&pin_num).or_else(|| manager.output_pins.get(&pin_num)).cloned()
        };
        match pin {
            Some(Pin { pin: PinType::Input(handle), .. }) => Ok(handle.read().unwrap().is_high()),
            Some(Pin { pin: PinType::Output(handle), .. }) => Ok(handle.lock().unwrap().is_set_high()),
            None => {
                let gpio = Gpio::new().map_err(|e| runtime_err("access gpio", e))?;
                let pin = gpio.get(pin_num).map_err(|e| runtime_err(&format!("get pin {}", pin_num), e))?;
                Ok(pin.read() == rppal::gpio::Level::High)
            }
        }
    }

    /// Selects the function of a GPIO pin that isn't managed by this library, e.g. to route a pin to an
    /// alternate function (ALT0-ALT8). The pin keeps this mode after the program exits.
    #[pyo3(signature = (pin_num, mode))]
    fn set_pin_mode(&self, pin_num: u8, mode: PinMode) -> PyResult<()> {
        {
            let manager = self.gpio.lock().unwrap();
            if manager.input_pins.contains_key(&pin_num) || manager.output_pins.contains_key(&pin_num) {
                return Err(value_err("Pin is set up as an input or output pin, please reset the pin first"));
            }
        }
        if self.is_pin_pwm(pin_num) {
            return Err(value_err("Pin configured for hardware PWM, please reset the pin first"));
        }
        let gpio = Gpio::new().map_err(|e| runtime_err("access gpio", e))?;
        let pin = gpio.get(pin_num).map_err(|e| runtime_err(&format!("get pin {}", pin_num), e))?;
        let mut io_pin = pin.into_io(mode.into());
        io_pin.set_reset_on_drop(false);
        Ok(())
    }

    /// Waits for an edge on any of the given input pins.
    ///
    /// Returns a tuple of (pin_num, TriggerEdge) for the first edge detected, or None if the timeout
    /// elapsed. The GIL and all locks are released while waiting (other threads are delayed by at most
    /// 0.1 seconds), and Ctrl+C interrupts the wait. Pins with callbacks assigned can't be waited on.
    #[pyo3(signature = (pin_nums, trigger_edge = TriggerEdge::BOTH, timeout_ms = None, debounce_ms = 2f64))]
    fn wait_for_edges(&self, py: Python, pin_nums: Vec<u8>, trigger_edge: TriggerEdge, timeout_ms: Option<f64>, debounce_ms: Option<f64>)
                      -> PyResult<Option<(u8, TriggerEdge)>> {
        if pin_nums.is_empty() {
            return Err(value_err("At least one pin is required"));
        }
        // Sorted, so concurrent waits always lock pins in the same order (no lock order deadlocks)
        let mut unique_pins = pin_nums;
        unique_pins.sort_unstable();
        unique_pins.dedup();

        let has_callbacks = |pin_num: &u8| self.gpio.lock().unwrap().callbacks.get(pin_num).is_some_and(|callbacks| !callbacks.is_empty());
        let mut pins: Vec<(u8, LogicLevel, InputHandle)> = Vec::with_capacity(unique_pins.len());
        for &pin_num in &unique_pins {
            let (handle, logic_level) = self.input_pin(pin_num)
                                            .map_err(|_| value_err(format!("Pin {} not found in input pins (pin is either output or not setup)", pin_num)))?;
            if has_callbacks(&pin_num) {
                return Err(value_err(format!("Pin {} has callbacks assigned, unassign them first", pin_num)));
            }
            pins.push((pin_num, logic_level, handle));
        }

        let timeout = self.ms_to_duration(timeout_ms);
        let debounce = self.ms_to_duration(debounce_ms);
        let deadline = timeout.map(|timeout| Instant::now() + timeout);
        let gpio = Gpio::new().map_err(|e| runtime_err("access gpio", e))?;

        let result = py.detach(|| -> PyResult<Option<(u8, Trigger)>> {
            for (_, logic_level, handle) in &pins {
                handle.write().unwrap().set_interrupt(physical_trigger(trigger_edge, *logic_level), debounce)
                      .map_err(|e| runtime_err("set up interrupt", e))?;
            }

            let mut first_poll = true;
            let outcome = loop {
                let wait = match deadline {
                    None => WAIT_POLL_INTERVAL,
                    Some(deadline) => deadline.saturating_duration_since(Instant::now()).min(WAIT_POLL_INTERVAL),
                };
                // Only shared locks are held while polling, and only for one interval at a time
                let polled = {
                    let guards: Vec<_> = pins.iter().map(|(_, _, handle)| handle.read().unwrap()).collect();
                    let refs: Vec<&InputPin> = guards.iter().map(|guard| &**guard).collect();
                    gpio.poll_interrupts(&refs, first_poll, Some(wait))
                        .map(|event| event.map(|(pin, event)| (pin.pin(), event.trigger)))
                };
                first_poll = false;

                match polled {
                    Err(e) => break Err(runtime_err("poll interrupt", e)),
                    Ok(Some(event)) => break Ok(Some(event)),
                    Ok(None) => {}
                }
                if deadline.is_some_and(|deadline| Instant::now() >= deadline) {
                    break Ok(None);
                }
                // Allow Ctrl+C to interrupt the wait
                if let Err(e) = Python::attach(|py| py.check_signals()) {
                    break Err(e);
                }
                // Assigning a callback replaces this pin's interrupt, so the wait can't continue
                if let Some((pin_num, _, _)) = pins.iter().find(|(pin_num, _, _)| has_callbacks(pin_num)) {
                    break Err(value_err(format!("A callback was assigned to pin {} while waiting for an edge", pin_num)));
                }
            };

            for (_, _, handle) in &pins {
                // Best effort: the wait's own result is more useful than a cleanup error
                let _ = handle.write().unwrap().clear_interrupt();
            }
            outcome
        })?;

        Ok(result.and_then(|(pin_num, trigger)| {
            let logic_level = pins.iter().find(|(num, _, _)| *num == pin_num).map_or(LogicLevel::HIGH, |(_, level, _)| *level);
            logical_edge(trigger, logic_level).map(|edge| (pin_num, edge))
        }))
    }
}
