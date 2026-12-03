use once_cell::sync::Lazy;
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict};
use pyo3::{pyclass, pymethods, Py, PyErr, PyResult, Python};
use rppal::uart::{Parity, ParityCheck, Queue, Uart};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};


/// How long a single blocking read waits before the port lock is released and Python signals
/// (e.g. Ctrl+C) are checked. termios has a 0.1 second resolution, so this is the smallest
/// useful value.
const READ_POLL_INTERVAL: Duration = Duration::from_millis(100);


#[pyclass(eq, eq_int, from_py_object)]
#[derive(Clone, Copy, Debug, PartialEq)]
/// UART parity bit mode.
pub enum UARTParity {
    NONE,
    EVEN,
    ODD,
    MARK,
    SPACE,
}


impl From<UARTParity> for Parity {
    fn from(parity: UARTParity) -> Self {
        match parity {
            UARTParity::NONE => Parity::None,
            UARTParity::EVEN => Parity::Even,
            UARTParity::ODD => Parity::Odd,
            UARTParity::MARK => Parity::Mark,
            UARTParity::SPACE => Parity::Space,
        }
    }
}


impl From<Parity> for UARTParity {
    fn from(parity: Parity) -> Self {
        match parity {
            Parity::None => UARTParity::NONE,
            Parity::Even => UARTParity::EVEN,
            Parity::Odd => UARTParity::ODD,
            Parity::Mark => UARTParity::MARK,
            Parity::Space => UARTParity::SPACE,
        }
    }
}


#[pyclass(eq, eq_int, from_py_object)]
#[derive(Clone, Copy, Debug, PartialEq)]
/// Selects which UART queue(s) to flush.
pub enum UARTQueue {
    INPUT,
    OUTPUT,
    BOTH,
}


impl From<UARTQueue> for Queue {
    fn from(queue: UARTQueue) -> Self {
        match queue {
            UARTQueue::INPUT => Queue::Input,
            UARTQueue::OUTPUT => Queue::Output,
            UARTQueue::BOTH => Queue::Both,
        }
    }
}


#[pyclass(eq, eq_int, from_py_object)]
#[derive(Clone, Copy, Debug, PartialEq)]
/// How received bytes with parity errors are handled.
pub enum UARTParityCheck {
    /// Ignores parity errors (Default).
    NONE,
    /// Removes bytes with parity errors from the input queue.
    STRIP,
    /// Replaces bytes with parity errors with a 0 byte.
    REPLACE,
    /// Marks bytes with parity errors with a preceding 255 and 0 byte (real 255 bytes are doubled).
    MARK,
}


impl From<UARTParityCheck> for ParityCheck {
    fn from(check: UARTParityCheck) -> Self {
        match check {
            UARTParityCheck::NONE => ParityCheck::None,
            UARTParityCheck::STRIP => ParityCheck::Strip,
            UARTParityCheck::REPLACE => ParityCheck::Replace,
            UARTParityCheck::MARK => ParityCheck::Mark,
        }
    }
}


impl From<ParityCheck> for UARTParityCheck {
    fn from(check: ParityCheck) -> Self {
        match check {
            ParityCheck::None => UARTParityCheck::NONE,
            ParityCheck::Strip => UARTParityCheck::STRIP,
            ParityCheck::Replace => UARTParityCheck::REPLACE,
            ParityCheck::Mark => UARTParityCheck::MARK,
        }
    }
}


fn uart_err(action: &str, e: rppal::uart::Error) -> PyErr {
    PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(format!("Failed to {}: {}", action, e))
}


fn port_name(port: &Option<String>) -> &str {
    port.as_deref().unwrap_or("primary UART")
}


/// `None` is the primary UART (BCM GPIO 14/15), auto-detected by rppal.
type PortKey = Option<String>;


// Singleton instance of UARTManager
static UART_MANAGER: Lazy<Arc<Mutex<UARTManager>>> = Lazy::new(|| {
    Arc::new(Mutex::new(UARTManager::new_singleton()))
});


#[pyclass]
/// UARTManager provides methods to communicate over serial (UART) ports.
///
/// Each port is identified by its device path (e.g. "/dev/ttyUSB0"). Leaving `port` as None uses
/// the primary UART on BCM GPIO 14 (TX) and 15 (RX). Multiple ports can be open at the same time.
///
/// Example usage in Python:
///
/// ```python
/// uart = gpio_manager.UARTManager()
/// uart.open(baud_rate=9600)
/// uart.write(b'hello\n')
/// line = uart.read_until(b'\n', timeout_ms=1000)
/// uart.close()
/// ```
pub struct UARTManager {
    ports: Arc<Mutex<HashMap<PortKey, Arc<Mutex<Uart>>>>>,
}


impl UARTManager {
    fn new_singleton() -> Self {
        Self {
            ports: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    fn shared(py: Python) -> PyResult<Py<UARTManager>> {
        let manager = UART_MANAGER.lock().unwrap();
        Py::new(py, UARTManager {
            ports: Arc::clone(&manager.ports),
        })
    }

    /// Returns the port without holding the port map lock, so blocking on one port never
    /// blocks another.
    fn device(&self, port: &PortKey) -> PyResult<Arc<Mutex<Uart>>> {
        self.ports
            .lock()
            .unwrap()
            .get(port)
            .cloned()
            .ok_or_else(|| PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(format!("UART port {} is not opened", port_name(port))))
    }

    /// Reads from `device` until `length` bytes are received, `terminator` is received, or
    /// `timeout` elapses (None waits forever, zero only returns data that is already waiting).
    ///
    /// The port lock is only held for one poll interval at a time, so other threads can keep
    /// writing to the port while a read is waiting.
    fn read_inner(py: Python, device: Arc<Mutex<Uart>>, length: Option<usize>, terminator: Option<Vec<u8>>, timeout: Option<Duration>)
                  -> PyResult<Vec<u8>> {
        py.detach(move || {
            let deadline = timeout.map(|timeout| Instant::now() + timeout);
            let mut data: Vec<u8> = Vec::new();
            let mut chunk = [0u8; 256];

            loop {
                if let Some(length) = length {
                    if data.len() >= length {
                        break;
                    }
                }
                if let Some(ref terminator) = terminator {
                    if !terminator.is_empty() && data.ends_with(terminator) {
                        break;
                    }
                }

                let wait = match deadline {
                    None => READ_POLL_INTERVAL,
                    Some(deadline) => deadline.saturating_duration_since(Instant::now()).min(READ_POLL_INTERVAL),
                };

                // When looking for a terminator, read one byte at a time so nothing past the
                // terminator is consumed from the input queue.
                let max_read = if terminator.is_some() {
                    1
                } else {
                    length.map_or(chunk.len(), |length| (length - data.len()).min(chunk.len()))
                };

                let read = {
                    let mut uart = device.lock().unwrap();
                    // Durations under 0.1s would round down to a non-blocking read, so only use
                    // them for an explicit non-blocking read (zero timeout).
                    let wait = if wait.is_zero() { Duration::ZERO } else { wait.max(READ_POLL_INTERVAL) };
                    uart.set_read_mode(0, wait).map_err(|e| uart_err("configure read mode", e))?;
                    match uart.read(&mut chunk[..max_read]) {
                        Ok(read) => read,
                        // A signal (e.g. Ctrl+C) interrupted the read; check_signals below raises it.
                        Err(rppal::uart::Error::Io(ref e)) if e.kind() == std::io::ErrorKind::Interrupted => 0,
                        Err(e) => return Err(uart_err("read data", e)),
                    }
                };
                data.extend_from_slice(&chunk[..read]);

                if read == 0 {
                    if let Some(deadline) = deadline {
                        if Instant::now() >= deadline {
                            break;
                        }
                    }
                }

                // Allow Ctrl+C to interrupt a long read.
                Python::attach(|py| py.check_signals())?;
            }
            Ok(data)
        })
    }
}


fn ms_to_timeout(timeout_ms: Option<f64>) -> PyResult<Option<Duration>> {
    match timeout_ms {
        None => Ok(None),
        Some(ms) if ms < 0f64 || !ms.is_finite() => Err(PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
            "Timeout must be a finite value of 0 or greater, The value {} does not meet this condition", ms
        ))),
        Some(ms) => Ok(Some(Duration::from_secs_f64(ms / 1000f64))),
    }
}


#[pymethods]
impl UARTManager {
    #[new]
    /// Initializes a new UARTManager instance. All instances share the same open ports.
    fn new(py: Python) -> PyResult<Py<UARTManager>> {
        UARTManager::shared(py)
    }

    /// Opens a UART port.
    ///
    /// Parameters:
    /// - `port` (str | None): Device path such as "/dev/ttyUSB0". None uses the primary UART (GPIO 14/15).
    /// - `baud_rate` (int): The line speed (default 115200).
    /// - `parity` (UARTParity): The parity mode (default NONE).
    /// - `data_bits` (int): Data bits per character, 5-8 (default 8).
    /// - `stop_bits` (int): Stop bits, 1 or 2 (default 1).
    #[pyo3(signature = (port = None, baud_rate = 115_200, parity = UARTParity::NONE, data_bits = 8, stop_bits = 1))]
    fn open(&self, port: Option<String>, baud_rate: u32, parity: UARTParity, data_bits: u8, stop_bits: u8) -> PyResult<()> {
        let mut ports = self.ports.lock().unwrap();
        if ports.contains_key(&port) {
            return Err(PyErr::new::<pyo3::exceptions::PyConnectionRefusedError, _>(format!("UART port {} is already opened", port_name(&port))));
        }
        let action = format!("open UART port {}", port_name(&port));
        let mut uart = match port {
            Some(ref path) => Uart::with_path(path, baud_rate, parity.into(), data_bits, stop_bits),
            None => Uart::new(baud_rate, parity.into(), data_bits, stop_bits),
        }.map_err(|e| uart_err(&action, e))?;
        // Writes block until all data is queued, so write() always sends everything it is given.
        uart.set_write_mode(true).map_err(|e| uart_err("configure write mode", e))?;
        ports.insert(port, Arc::new(Mutex::new(uart)));
        Ok(())
    }

    /// Closes a UART port.
    #[pyo3(signature = (port = None))]
    fn close(&self, port: Option<String>) -> PyResult<()> {
        if self.ports.lock().unwrap().remove(&port).is_none() {
            return Err(PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(format!("UART port {} is not opened", port_name(&port))));
        }
        Ok(())
    }

    /// Returns True if the given UART port is open.
    #[pyo3(signature = (port = None))]
    fn is_open(&self, port: Option<String>) -> bool {
        self.ports.lock().unwrap().contains_key(&port)
    }

    /// Writes data to the port, blocking until all of it has been queued for transmission.
    /// Returns the number of bytes written.
    #[pyo3(signature = (data, port = None))]
    fn write(&self, py: Python, data: &[u8], port: Option<String>) -> PyResult<usize> {
        let device = self.device(&port)?;
        let data = data.to_vec();
        py.detach(|| {
            let mut uart = device.lock().unwrap();
            let mut written = 0;
            while written < data.len() {
                written += uart.write(&data[written..])?;
            }
            Ok(written)
        }).map_err(|e| uart_err("write data", e))
    }

    /// Reads up to `length` bytes.
    ///
    /// - `timeout_ms` None (default): blocks until `length` bytes are received.
    /// - `timeout_ms` 0: returns immediately with whatever data is already waiting.
    /// - otherwise: returns once `length` bytes are received or the timeout elapses, whichever is first.
    #[pyo3(signature = (length, timeout_ms = None, port = None))]
    fn read<'py>(&self, py: Python<'py>, length: usize, timeout_ms: Option<f64>, port: Option<String>) -> PyResult<Bound<'py, PyBytes>> {
        let timeout = ms_to_timeout(timeout_ms)?;
        let device = self.device(&port)?;
        let data = UARTManager::read_inner(py, device, Some(length), None, timeout)?;
        Ok(PyBytes::new(py, &data))
    }

    /// Reads until `terminator` is received (included in the result), `max_length` bytes are
    /// received, or `timeout_ms` elapses. Useful for line based protocols.
    #[pyo3(signature = (terminator = b"\n".to_vec(), max_length = None, timeout_ms = None, port = None))]
    fn read_until<'py>(&self, py: Python<'py>, terminator: Vec<u8>, max_length: Option<usize>, timeout_ms: Option<f64>, port: Option<String>)
                       -> PyResult<Bound<'py, PyBytes>> {
        if terminator.is_empty() {
            return Err(PyErr::new::<pyo3::exceptions::PyValueError, _>("Terminator must not be empty"));
        }
        let timeout = ms_to_timeout(timeout_ms)?;
        let device = self.device(&port)?;
        let data = UARTManager::read_inner(py, device, max_length, Some(terminator), timeout)?;
        Ok(PyBytes::new(py, &data))
    }

    /// Returns the number of received bytes waiting to be read.
    #[pyo3(signature = (port = None))]
    fn in_waiting(&self, port: Option<String>) -> PyResult<usize> {
        self.device(&port)?.lock().unwrap().input_len().map_err(|e| uart_err("get input queue length", e))
    }

    /// Returns the number of bytes waiting to be transmitted.
    #[pyo3(signature = (port = None))]
    fn out_waiting(&self, port: Option<String>) -> PyResult<usize> {
        self.device(&port)?.lock().unwrap().output_len().map_err(|e| uart_err("get output queue length", e))
    }

    /// Blocks until all queued output has been transmitted.
    #[pyo3(signature = (port = None))]
    fn drain(&self, py: Python, port: Option<String>) -> PyResult<()> {
        let device = self.device(&port)?;
        py.detach(|| device.lock().unwrap().drain()).map_err(|e| uart_err("drain output", e))
    }

    /// Discards data in the input and/or output queue.
    #[pyo3(signature = (queue = UARTQueue::BOTH, port = None))]
    fn flush(&self, queue: UARTQueue, port: Option<String>) -> PyResult<()> {
        self.device(&port)?.lock().unwrap().flush(queue.into()).map_err(|e| uart_err("flush queue", e))
    }

    /// Sets the baud rate.
    #[pyo3(signature = (baud_rate, port = None))]
    fn set_baud_rate(&self, baud_rate: u32, port: Option<String>) -> PyResult<()> {
        self.device(&port)?.lock().unwrap().set_baud_rate(baud_rate).map_err(|e| uart_err("set baud rate", e))
    }

    /// Returns the baud rate.
    #[pyo3(signature = (port = None))]
    fn get_baud_rate(&self, port: Option<String>) -> PyResult<u32> {
        Ok(self.device(&port)?.lock().unwrap().baud_rate())
    }

    /// Sets the parity mode.
    #[pyo3(signature = (parity, port = None))]
    fn set_parity(&self, parity: UARTParity, port: Option<String>) -> PyResult<()> {
        self.device(&port)?.lock().unwrap().set_parity(parity.into()).map_err(|e| uart_err("set parity", e))
    }

    /// Returns the parity mode.
    #[pyo3(signature = (port = None))]
    fn get_parity(&self, port: Option<String>) -> PyResult<UARTParity> {
        Ok(self.device(&port)?.lock().unwrap().parity().into())
    }

    /// Sets the number of data bits (5-8).
    #[pyo3(signature = (data_bits, port = None))]
    fn set_data_bits(&self, data_bits: u8, port: Option<String>) -> PyResult<()> {
        self.device(&port)?.lock().unwrap().set_data_bits(data_bits).map_err(|e| uart_err("set data bits", e))
    }

    /// Returns the number of data bits.
    #[pyo3(signature = (port = None))]
    fn get_data_bits(&self, port: Option<String>) -> PyResult<u8> {
        Ok(self.device(&port)?.lock().unwrap().data_bits())
    }

    /// Sets the number of stop bits (1 or 2).
    #[pyo3(signature = (stop_bits, port = None))]
    fn set_stop_bits(&self, stop_bits: u8, port: Option<String>) -> PyResult<()> {
        self.device(&port)?.lock().unwrap().set_stop_bits(stop_bits).map_err(|e| uart_err("set stop bits", e))
    }

    /// Returns the number of stop bits.
    #[pyo3(signature = (port = None))]
    fn get_stop_bits(&self, port: Option<String>) -> PyResult<u8> {
        Ok(self.device(&port)?.lock().unwrap().stop_bits())
    }

    /// Enables or disables hardware (RTS/CTS) flow control.
    #[pyo3(signature = (enabled, port = None))]
    fn set_hardware_flow_control(&self, enabled: bool, port: Option<String>) -> PyResult<()> {
        self.device(&port)?.lock().unwrap().set_hardware_flow_control(enabled).map_err(|e| uart_err("set hardware flow control", e))
    }

    /// Returns True if hardware (RTS/CTS) flow control is enabled.
    #[pyo3(signature = (port = None))]
    fn get_hardware_flow_control(&self, port: Option<String>) -> PyResult<bool> {
        Ok(self.device(&port)?.lock().unwrap().hardware_flow_control())
    }

    /// Enables or disables software (XON/XOFF) flow control.
    #[pyo3(signature = (enabled, port = None))]
    fn set_software_flow_control(&self, enabled: bool, port: Option<String>) -> PyResult<()> {
        self.device(&port)?.lock().unwrap().set_software_flow_control(enabled).map_err(|e| uart_err("set software flow control", e))
    }

    /// Returns True if software (XON/XOFF) flow control is enabled.
    #[pyo3(signature = (port = None))]
    fn get_software_flow_control(&self, port: Option<String>) -> PyResult<bool> {
        Ok(self.device(&port)?.lock().unwrap().software_flow_control())
    }

    /// Sets how received bytes with parity errors are handled.
    #[pyo3(signature = (parity_check, port = None))]
    fn set_parity_check(&self, parity_check: UARTParityCheck, port: Option<String>) -> PyResult<()> {
        self.device(&port)?.lock().unwrap().set_parity_check(parity_check.into()).map_err(|e| uart_err("set parity check", e))
    }

    /// Returns how received bytes with parity errors are handled.
    #[pyo3(signature = (port = None))]
    fn get_parity_check(&self, port: Option<String>) -> PyResult<UARTParityCheck> {
        Ok(self.device(&port)?.lock().unwrap().parity_check().into())
    }

    /// Returns the state of the modem control signals as a dict with the keys
    /// rts, cts, dtr, dsr, dcd and ri. Not every signal is available on every port.
    #[pyo3(signature = (port = None))]
    fn get_status<'py>(&self, py: Python<'py>, port: Option<String>) -> PyResult<Bound<'py, PyDict>> {
        let status = self.device(&port)?.lock().unwrap().status().map_err(|e| uart_err("get status", e))?;
        let dict = PyDict::new(py);
        dict.set_item("rts", status.rts())?;
        dict.set_item("cts", status.cts())?;
        dict.set_item("dtr", status.dtr())?;
        dict.set_item("dsr", status.dsr())?;
        dict.set_item("dcd", status.dcd())?;
        dict.set_item("ri", status.ri())?;
        Ok(dict)
    }

    /// Sets RTS to active (True) or inactive (False).
    #[pyo3(signature = (rts, port = None))]
    fn set_rts(&self, rts: bool, port: Option<String>) -> PyResult<()> {
        self.device(&port)?.lock().unwrap().set_rts(rts).map_err(|e| uart_err("set RTS", e))
    }

    /// Sets DTR to active (True) or inactive (False). Not supported by the Raspberry Pi's UART
    /// peripherals, but available on many USB serial adapters.
    #[pyo3(signature = (dtr, port = None))]
    fn set_dtr(&self, dtr: bool, port: Option<String>) -> PyResult<()> {
        self.device(&port)?.lock().unwrap().set_dtr(dtr).map_err(|e| uart_err("set DTR", e))
    }

    /// Asks the other device to pause transmitting (sends XOFF with software flow control,
    /// sets RTS inactive with hardware flow control).
    #[pyo3(signature = (port = None))]
    fn send_stop(&self, port: Option<String>) -> PyResult<()> {
        self.device(&port)?.lock().unwrap().send_stop().map_err(|e| uart_err("send stop request", e))
    }

    /// Asks the other device to resume transmitting (sends XON with software flow control,
    /// sets RTS active with hardware flow control).
    #[pyo3(signature = (port = None))]
    fn send_start(&self, port: Option<String>) -> PyResult<()> {
        self.device(&port)?.lock().unwrap().send_start().map_err(|e| uart_err("send start request", e))
    }

    /// Closes all open UART ports.
    #[pyo3(signature = ())]
    fn cleanup(&self) -> PyResult<()> {
        self.ports.lock().unwrap().clear();
        Ok(())
    }
}
