// Enum variants are upper case (e.g. PinState.HIGH, UARTParity.NONE) because they are the Python API.
#![allow(clippy::upper_case_acronyms)]

mod gpio_module;
mod pwm_module;
mod i2c_module;
mod spi_module;
mod uart_module;
mod system_module;
mod pinctrl;


use pyo3::prelude::*;
use rppal::gpio::{InputPin, OutputPin};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, RwLock};

pub fn compute_pwm_values(frequency_hz: &Option<f64>, duty_cycle: &Option<f64>, period_ms: &Option<f64>, pulse_width_ms: &Option<f64>) -> (f64, f64) {
    let frequency = match period_ms {
        Some(period_ms) => {
            1f64 / (period_ms / 1000f64)
        }
        None => { -1f64 }
    };

    let frequency = match frequency_hz {
        Some(frequency) => {
            *frequency
        }
        None => {
            if period_ms.is_some() {
                frequency
            } else {
                1000f64
            }
        }
    };

    let duty_cycle_percent = match pulse_width_ms {
        Some(pulse_width) => {
            if frequency > 0f64 {
                (pulse_width / (1f64 / frequency * 1000f64)) * 100f64
            } else { 0f64 }
        }
        None => { -1f64 }
    };


    let duty_cycle_percent = match duty_cycle {
        Some(duty_cycle) => {
            *duty_cycle
        }
        None => {
            if pulse_width_ms.is_some() {
                duty_cycle_percent
            } else {
                0f64
            }
        }
    };

    (frequency, duty_cycle_percent)
}
pub fn check_pwm_values(frequency_hz: &Option<f64>, duty_cycle: &Option<f64>, period_ms: &Option<f64>, pulse_width_ms: &Option<f64>) -> PyResult<()> {
    if duty_cycle.is_some() && (duty_cycle.unwrap() > 100f64 || duty_cycle.unwrap() < 0f64) {
        return Err(PyErr::new::<pyo3::exceptions::PyValueError, _>(format!("Duty cycle must be between 0 and 100, The value {} does not meet this condition", duty_cycle.unwrap())));
    }
    if period_ms.is_some() && period_ms.unwrap() < 0f64 {
        return Err(PyErr::new::<pyo3::exceptions::PyValueError, _>(format!("Period must be greater than 0, The value {} does not meet this condition", period_ms.unwrap())));
    }
    if pulse_width_ms.is_some() && pulse_width_ms.unwrap() < 0f64 {
        return Err(PyErr::new::<pyo3::exceptions::PyValueError, _>(format!("Pulse width must be greater than 0, The value {} does not meet this condition", pulse_width_ms.unwrap())));
    }
    if pulse_width_ms.is_some() && period_ms.is_some() && pulse_width_ms.unwrap() > period_ms.unwrap() {
        return Err(PyErr::new::<pyo3::exceptions::PyValueError, _>(format!("Pulse width must be less than the period, The value {} does not meet this condition", pulse_width_ms.unwrap())));
    }
    if frequency_hz.is_some() && frequency_hz.unwrap() < 0f64 {
        return Err(PyErr::new::<pyo3::exceptions::PyValueError, _>(format!("Frequency must be greater than 0, The value {} does not meet this condition", frequency_hz.unwrap())));
    }
    Ok(())
}

#[derive(Clone, Debug)]
struct Callback {
    callable: Arc<Mutex<Py<PyAny>>>,
    trigger_edge: TriggerEdge,
    args: Arc<Mutex<Py<PyAny>>>,
    send_time: bool,
    send_edge: bool,
}

/// Shared state of all managed pins.
///
/// Locking rule: this manager lock is only held for short map lookups/updates and is never held while
/// locking an individual pin, so an operation that is busy on one pin (e.g. waiting for an edge) never
/// blocks other pins.
pub struct PinManager {
    input_pins: HashMap<u8, Pin>,
    output_pins: HashMap<u8, Pin>,
    callbacks: HashMap<u8, Vec<Callback>>,
    pwm_setup: HashMap<u8, PwmConfig>,
}


struct PwmConfig {
    frequency: f64,
    duty_cycle: f64,
    logic_level: LogicLevel,
    is_active: bool,
}


#[derive(Clone, Debug)]
enum PinType {
    /// RwLock so reading a pin (and waiting for edges, which only needs shared access) doesn't block other readers.
    Input(Arc<RwLock<InputPin>>),
    Output(Arc<Mutex<OutputPin>>),
}


#[derive(Clone, Debug)]
struct Pin {
    pin: PinType,
    logic_level: LogicLevel,
}


#[pyclass(eq, from_py_object)]
#[derive(Clone, Copy, Debug, PartialEq)]
/// Enum representing the GPIO pin state types.
pub enum InternPullResistorState {
    PULLUP,
    PULLDOWN,
    EXTERNAL,
    AUTO,
}


#[pyclass(eq, from_py_object)]
#[derive(Clone, Copy, Debug, PartialEq)]
/// Enum representing the GPIO pin state types.
pub enum PinState {
    HIGH,
    LOW,
}


#[pyclass(eq, from_py_object)]
#[derive(Clone, Copy, Debug, PartialEq)]
/// Enum representing the GPIO pin state types.
pub enum LogicLevel {
    HIGH,
    LOW,
}


#[pyclass(eq, from_py_object)]
#[derive(Clone, Copy, Debug, PartialEq)]
/// Enum representing the GPIO pin state types.
pub enum TriggerEdge {
    RISING,
    FALLING,
    BOTH,
}


#[pyclass(eq, eq_int, from_py_object)]
#[derive(Clone, Copy, Debug, PartialEq)]
/// Enum representing the function selected for a GPIO pin.
pub enum PinMode {
    INPUT,
    OUTPUT,
    ALT0,
    ALT1,
    ALT2,
    ALT3,
    ALT4,
    ALT5,
    ALT6,
    ALT7,
    ALT8,
    /// No function selected (Raspberry Pi 5 only).
    NULL,
}


impl From<rppal::gpio::Mode> for PinMode {
    fn from(mode: rppal::gpio::Mode) -> Self {
        use rppal::gpio::Mode;
        match mode {
            Mode::Input => PinMode::INPUT,
            Mode::Output => PinMode::OUTPUT,
            Mode::Alt0 => PinMode::ALT0,
            Mode::Alt1 => PinMode::ALT1,
            Mode::Alt2 => PinMode::ALT2,
            Mode::Alt3 => PinMode::ALT3,
            Mode::Alt4 => PinMode::ALT4,
            Mode::Alt5 => PinMode::ALT5,
            Mode::Alt6 => PinMode::ALT6,
            Mode::Alt7 => PinMode::ALT7,
            Mode::Alt8 => PinMode::ALT8,
            Mode::Null => PinMode::NULL,
        }
    }
}


impl From<PinMode> for rppal::gpio::Mode {
    fn from(mode: PinMode) -> Self {
        use rppal::gpio::Mode;
        match mode {
            PinMode::INPUT => Mode::Input,
            PinMode::OUTPUT => Mode::Output,
            PinMode::ALT0 => Mode::Alt0,
            PinMode::ALT1 => Mode::Alt1,
            PinMode::ALT2 => Mode::Alt2,
            PinMode::ALT3 => Mode::Alt3,
            PinMode::ALT4 => Mode::Alt4,
            PinMode::ALT5 => Mode::Alt5,
            PinMode::ALT6 => Mode::Alt6,
            PinMode::ALT7 => Mode::Alt7,
            PinMode::ALT8 => Mode::Alt8,
            PinMode::NULL => Mode::Null,
        }
    }
}


#[pymodule]
fn gpio_manager(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<gpio_module::GPIOManager>()?;
    m.add_class::<pwm_module::PWMManager>()?;
    m.add_class::<pwm_module::PWMPolarity>()?;
    m.add_class::<i2c_module::I2CManager>()?;
    m.add_class::<spi_module::SPIManager>()?;
    m.add_class::<spi_module::SPIMode>()?;
    m.add_class::<spi_module::SPIBitOrder>()?;
    m.add_class::<spi_module::SPISlaveSelectPolarity>()?;
    m.add_class::<spi_module::SPISegment>()?;
    m.add_class::<uart_module::UARTManager>()?;
    m.add_class::<uart_module::UARTParity>()?;
    m.add_class::<uart_module::UARTQueue>()?;
    m.add_class::<uart_module::UARTParityCheck>()?;
    m.add_class::<InternPullResistorState>()?;
    m.add_class::<PinState>()?;
    m.add_class::<LogicLevel>()?;
    m.add_class::<TriggerEdge>()?;
    m.add_class::<PinMode>()?;
    m.add_class::<system_module::DeviceInfo>()?;
    Ok(())
}

