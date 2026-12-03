use once_cell::sync::Lazy;
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict};
use pyo3::{pyclass, pymethods, Py, PyErr, PyResult, Python};
use rppal::i2c::I2c;
use std::sync::{Arc, Mutex};


static I2C_MANAGER: Lazy<Arc<Mutex<I2CManager>>> = Lazy::new(|| {
    Arc::new(Mutex::new(I2CManager::new_singleton().expect("Failed to initialize I2CManager")))
});


#[pyclass]
/// I2CManager provides methods to manage I2C communication.
///
/// Example usage in Python:
///
/// ```python
/// i2c_manager = i2c_manager.I2CManager()
/// i2c_manager.open(bus=1)
/// i2c_manager.write_byte(0x20, 0xFF)
/// data = i2c_manager.read_byte(0x20)
/// i2c_manager.close()
/// ```
pub struct I2CManager {
    i2c: Arc<Mutex<Option<I2c>>>,
}


impl I2CManager {
    /// Internal method to initialize the I2CManager singleton.
    fn new_singleton() -> PyResult<Self> {
        Ok(Self {
            i2c: Arc::new(Mutex::new(None)),
        })
    }

    /// Runs `f` on the open bus, after selecting `addr` as the slave address.
    fn with_device<T>(&self, addr: u16, action: &str, f: impl FnOnce(&mut I2c) -> rppal::i2c::Result<T>) -> PyResult<T> {
        let mut i2c_lock = self.i2c.lock().unwrap();
        let i2c = i2c_lock.as_mut().ok_or_else(|| PyErr::new::<pyo3::exceptions::PyRuntimeError, _>("I2C bus is not opened"))?;
        i2c.set_slave_address(addr)
           .map_err(|e| PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(format!("Failed to set slave address: {}", e)))?;
        f(i2c).map_err(|e| PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(format!("Failed to {}: {}", action, e)))
    }

    /// Runs `f` on the open bus without selecting a slave address.
    fn with_bus<T>(&self, action: &str, f: impl FnOnce(&mut I2c) -> rppal::i2c::Result<T>) -> PyResult<T> {
        let mut i2c_lock = self.i2c.lock().unwrap();
        let i2c = i2c_lock.as_mut().ok_or_else(|| PyErr::new::<pyo3::exceptions::PyRuntimeError, _>("I2C bus is not opened"))?;
        f(i2c).map_err(|e| PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(format!("Failed to {}: {}", action, e)))
    }

    fn shared(py: Python) -> PyResult<Py<I2CManager>> {
        let manager = I2C_MANAGER.lock().unwrap();
        Py::new(py, I2CManager {
            i2c: Arc::clone(&manager.i2c),
        })
    }
}


#[pymethods]
impl I2CManager {
    #[new]
    /// Initializes a new I2CManager instance.
    ///
    /// Example usage:
    /// ```python
    /// i2c_manager = i2c_manager.I2CManager()
    /// ```
    fn new(py: Python) -> PyResult<Py<I2CManager>> {
        I2CManager::shared(py)
    }

    /// Opens the I2C bus.
    ///
    /// Parameters:
    /// - `bus` (int): The I2C bus number to open (default is 1).
    ///
    /// Example usage:
    /// ```python
    /// i2c_manager.open(bus=1)
    /// ```
    #[pyo3(signature = (bus = 1))]
    fn open(&self, bus: u8) -> PyResult<()> {
        let mut i2c_lock = self.i2c.lock().unwrap();
        if i2c_lock.is_some() {
            return Err(PyErr::new::<pyo3::exceptions::PyConnectionRefusedError, _>("I2C bus already opened"));
        }

        let i2c = I2c::with_bus(bus)
            .map_err(|e| PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(format!("Failed to open I2C bus {}: {:?}", bus, e)))?;
        *i2c_lock = Some(i2c);
        Ok(())
    }

    /// Closes the I2C bus.
    ///
    /// Example usage:
    /// ```python
    /// i2c_manager.close()
    /// ```
    fn close(&self) -> PyResult<()> {
        let mut i2c_lock = self.i2c.lock().unwrap();
        if i2c_lock.is_none() {
            return Err(PyErr::new::<pyo3::exceptions::PyRuntimeError, _>("I2C bus is not opened"));
        }
        *i2c_lock = None;
        Ok(())
    }

    /// Writes a single byte to the I2C slave device.
    ///
    /// Parameters:
    /// - `addr` (int): The I2C slave address.
    /// - `data` (int): The byte to write.
    ///
    /// Example usage:
    /// ```python
    /// i2c_manager.write_byte(0x20, 0xFF)
    /// ```
    #[pyo3(signature = (addr, data))]
    fn write_byte(&self, addr: u16, data: u8) -> PyResult<()> {
        let mut i2c_lock = self.i2c.lock().unwrap();
        if let Some(ref mut i2c) = *i2c_lock {
            i2c.set_slave_address(addr)
               .map_err(|e| PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(format!("Failed to set slave address: {:?}", e)))?;

            // Send command and data
            i2c.write(&[data])
               .map_err(|e| PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(format!("Failed to write byte: {:?}", e)))?;
            Ok(())
        } else {
            Err(PyErr::new::<pyo3::exceptions::PyRuntimeError, _>("I2C bus is not opened"))
        }
    }

    #[pyo3(signature = (addr, command, data))]
    fn block_write_byte(&self, addr: u16, command: u8, data: u8) -> PyResult<()> {
        let mut i2c_lock = self.i2c.lock().unwrap();
        if let Some(ref mut i2c) = *i2c_lock {
            i2c.set_slave_address(addr)
               .map_err(|e| PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(format!("Failed to set slave address: {:?}", e)))?;

            // Send command and data
            i2c.block_write(command, &[data])
               .map_err(|e| PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(format!("Failed to write byte: {:?}", e)))?;
            Ok(())
        } else {
            Err(PyErr::new::<pyo3::exceptions::PyRuntimeError, _>("I2C bus is not opened"))
        }
    }

    /// Reads a single byte from the I2C slave device.
    ///
    /// Parameters:
    /// - `addr` (int): The I2C slave address.
    ///
    /// Returns:
    /// - `int`: The byte read.
    ///
    /// Example usage:
    /// ```python
    /// data = i2c_manager.read_byte(0x20)
    /// ```
    #[pyo3(signature = (addr, command))]
    fn block_read_byte(&self, addr: u16, command: u8) -> PyResult<u8> {
        let mut i2c_lock = self.i2c.lock().unwrap();
        if let Some(ref mut i2c) = *i2c_lock {
            i2c.set_slave_address(addr)
               .map_err(|e| PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(format!("Failed to set slave address: {:?}", e)))?;
            let mut buf = [0u8; 1];
            i2c.block_read(command, &mut buf)
               .map_err(|e| PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(format!("Failed to read byte: {:?}", e)))?;
            Ok(buf[0])
        } else {
            Err(PyErr::new::<pyo3::exceptions::PyRuntimeError, _>("I2C bus is not opened"))
        }
    }

    #[pyo3(signature = (addr))]
    fn read_byte(&self, addr: u16) -> PyResult<u8> {
        let mut i2c_lock = self.i2c.lock().unwrap();
        if let Some(ref mut i2c) = *i2c_lock {
            i2c.set_slave_address(addr)
               .map_err(|e| PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(format!("Failed to set slave address: {:?}", e)))?;
            let mut buf = [0u8; 1];
            i2c.read(&mut buf)
               .map_err(|e| PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(format!("Failed to read byte: {:?}", e)))?;
            Ok(buf[0])
        } else {
            Err(PyErr::new::<pyo3::exceptions::PyRuntimeError, _>("I2C bus is not opened"))
        }
    }

    /// Writes data to the I2C slave device.
    ///
    /// Parameters:
    /// - `addr` (int): The I2C slave address.
    /// - `data` (bytes): The data to write.
    ///
    /// Example usage:
    /// ```python
    /// i2c_manager.write( b'\x01\x02\x03')
    /// ```
    #[pyo3(signature = (addr, data))]
    fn write(&self, addr: u16, data: &Bound<'_, PyBytes>) -> PyResult<()> {
        let mut i2c_lock = self.i2c.lock().unwrap();
        if let Some(ref mut i2c) = *i2c_lock {
            i2c.set_slave_address(addr)
               .map_err(|e| PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(format!("Failed to set slave address: {:?}", e)))?;
            i2c.write(data.as_bytes())
               .map_err(|e| PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(format!("Failed to write data: {:?}", e)))?;
            Ok(())
        } else {
            Err(PyErr::new::<pyo3::exceptions::PyRuntimeError, _>("I2C bus is not opened"))
        }
    }


    #[pyo3(signature = (addr, command, data))]
    fn block_write(&self, addr: u16, command: u8, data: &Bound<'_, PyBytes>) -> PyResult<()> {
        let mut i2c_lock = self.i2c.lock().unwrap();
        if let Some(ref mut i2c) = *i2c_lock {
            i2c.set_slave_address(addr)
               .map_err(|e| PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(format!("Failed to set slave address: {:?}", e)))?;
            i2c.block_write(command, data.as_bytes())
               .map_err(|e| PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(format!("Failed to write data: {:?}", e)))?;
            Ok(())
        } else {
            Err(PyErr::new::<pyo3::exceptions::PyRuntimeError, _>("I2C bus is not opened"))
        }
    }


    /// Reads data from the I2C slave device.
    ///
    /// Parameters:
    /// - `addr` (int): The I2C slave address.
    /// - `length` (int): The number of bytes to read.
    ///
    /// Returns:
    /// - `bytes`: The data read.
    ///
    /// Example usage:
    /// ```python
    /// data = i2c_manager.read(0x20, 3)
    /// ```
    #[pyo3(signature = (addr, command, length))]
    fn block_read<'py>(&self, py: Python<'py>, addr: u16, command: u8, length: usize) -> PyResult<Bound<'py, PyBytes>> {
        let mut i2c_lock = self.i2c.lock().unwrap();
        if let Some(ref mut i2c) = *i2c_lock {
            i2c.set_slave_address(addr)
               .map_err(|e| PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(format!("Failed to set slave address: {:?}", e)))?;

            let mut buf = vec![0u8; length];
            i2c.block_read(command, &mut buf)
               .map_err(|e| PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(format!("Failed to read data: {:?}", e)))?;

            Ok(PyBytes::new(py, &buf))
        } else {
            Err(PyErr::new::<pyo3::exceptions::PyRuntimeError, _>("I2C bus is not opened"))
        }
    }


    #[pyo3(signature = (addr, length))]
    fn read<'py>(&self, py: Python<'py>, addr: u16, length: usize) -> PyResult<Bound<'py, PyBytes>> {
        let mut i2c_lock = self.i2c.lock().unwrap();
        if let Some(ref mut i2c) = *i2c_lock {
            i2c.set_slave_address(addr)
               .map_err(|e| PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(format!("Failed to set slave address: {:?}", e)))?;

            let mut buf = vec![0u8; length];
            i2c.read(&mut buf)
               .map_err(|e| PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(format!("Failed to read data: {:?}", e)))?;

            Ok(PyBytes::new(py, &buf))
        } else {
            Err(PyErr::new::<pyo3::exceptions::PyRuntimeError, _>("I2C bus is not opened"))
        }
    }

    /// Performs a write followed by a read operation.
    ///
    /// Parameters:
    /// - `addr` (int): The I2C slave address.
    /// - `write_data` (bytes): The data to write.
    /// - `read_length` (int): The number of bytes to read.
    ///
    /// Returns:
    /// - `bytes`: The data read.
    ///
    /// Example usage:
    /// ```python
    /// data = i2c_manager.write_read(0x20, b'\x01\x02', 3)
    /// ```
    #[pyo3(signature = (addr, write_data, read_length))]
    fn write_read<'py>(&self, py: Python<'py>, addr: u16, write_data: &Bound<'py, PyBytes>, read_length: usize) -> PyResult<Bound<'py, PyBytes>> {
        let mut i2c_lock = self.i2c.lock().unwrap();
        if let Some(ref mut i2c) = *i2c_lock {
            i2c.set_slave_address(addr)
               .map_err(|e| PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(format!("Failed to set slave address: {:?}", e)))?;
            let mut buf = vec![0u8; read_length];
            i2c.write_read(write_data.as_bytes(), &mut buf)
               .map_err(|e| PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(format!("Failed to write data: {:?}", e)))?;
            Ok(PyBytes::new(py, &buf))
        } else {
            Err(PyErr::new::<pyo3::exceptions::PyRuntimeError, _>("I2C bus is not opened"))
        }
    }

    #[pyo3(signature = (addr, command, write_data, read_length))]
    fn block_write_read<'py>(&self, py: Python<'py>, addr: u16, command: u8, write_data: &Bound<'py, PyBytes>, read_length: usize) -> PyResult<Bound<'py,
        PyBytes>> {
        self.block_write(addr, command, write_data)?;
        self.block_read(py, addr, command, read_length)
    }

    /// Returns True if the I2C bus is open.
    fn is_open(&self) -> bool {
        self.i2c.lock().unwrap().is_some()
    }

    /// Returns the number of the open I2C bus.
    fn get_bus(&self) -> PyResult<u8> {
        self.with_bus("get bus", |i2c| Ok(i2c.bus()))
    }

    /// Returns the bus clock speed in Hz.
    fn get_clock_speed(&self) -> PyResult<u32> {
        self.with_bus("get clock speed", |i2c| i2c.clock_speed())
    }

    /// Sets the maximum duration of a transaction in milliseconds (10 ms resolution).
    #[pyo3(signature = (timeout_ms))]
    fn set_timeout(&self, timeout_ms: u32) -> PyResult<()> {
        self.with_bus("set timeout", |i2c| i2c.set_timeout(timeout_ms))
    }

    /// Enables or disables 10-bit addressing (only if the driver supports it).
    #[pyo3(signature = (addr_10bit))]
    fn set_addr_10bit(&self, addr_10bit: bool) -> PyResult<()> {
        self.with_bus("set 10-bit addressing", |i2c| i2c.set_addr_10bit(addr_10bit))
    }

    /// Returns a dict describing which I2C/SMBus features the driver supports.
    fn get_capabilities<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let caps = self.with_bus("get capabilities", |i2c| Ok(i2c.capabilities()))?;
        let dict = PyDict::new(py);
        dict.set_item("addr_10bit", caps.addr_10bit())?;
        dict.set_item("i2c_block_read", caps.i2c_block_read())?;
        dict.set_item("i2c_block_write", caps.i2c_block_write())?;
        dict.set_item("smbus_quick_command", caps.smbus_quick_command())?;
        dict.set_item("smbus_receive_byte", caps.smbus_receive_byte())?;
        dict.set_item("smbus_send_byte", caps.smbus_send_byte())?;
        dict.set_item("smbus_read_byte", caps.smbus_read_byte())?;
        dict.set_item("smbus_write_byte", caps.smbus_write_byte())?;
        dict.set_item("smbus_read_word", caps.smbus_read_word())?;
        dict.set_item("smbus_write_word", caps.smbus_write_word())?;
        dict.set_item("smbus_process_call", caps.smbus_process_call())?;
        dict.set_item("smbus_block_read", caps.smbus_block_read())?;
        dict.set_item("smbus_block_write", caps.smbus_block_write())?;
        dict.set_item("smbus_block_process_call", caps.smbus_block_process_call())?;
        dict.set_item("smbus_pec", caps.smbus_pec())?;
        dict.set_item("smbus_host_notify", caps.smbus_host_notify())?;
        Ok(dict)
    }

    /// SMBus Quick Command: sends the R/W bit as the only data.
    #[pyo3(signature = (addr, command))]
    fn smbus_quick_command(&self, addr: u16, command: bool) -> PyResult<()> {
        self.with_device(addr, "send SMBus quick command", |i2c| i2c.smbus_quick_command(command))
    }

    /// SMBus Receive Byte: reads one byte without a command.
    #[pyo3(signature = (addr))]
    fn smbus_receive_byte(&self, addr: u16) -> PyResult<u8> {
        self.with_device(addr, "receive SMBus byte", |i2c| i2c.smbus_receive_byte())
    }

    /// SMBus Send Byte: writes one byte without a command.
    #[pyo3(signature = (addr, value))]
    fn smbus_send_byte(&self, addr: u16, value: u8) -> PyResult<()> {
        self.with_device(addr, "send SMBus byte", |i2c| i2c.smbus_send_byte(value))
    }

    /// SMBus Read Byte: reads one byte from register `command`.
    #[pyo3(signature = (addr, command))]
    fn smbus_read_byte(&self, addr: u16, command: u8) -> PyResult<u8> {
        self.with_device(addr, "read SMBus byte", |i2c| i2c.smbus_read_byte(command))
    }

    /// SMBus Write Byte: writes one byte to register `command`.
    #[pyo3(signature = (addr, command, value))]
    fn smbus_write_byte(&self, addr: u16, command: u8, value: u8) -> PyResult<()> {
        self.with_device(addr, "write SMBus byte", |i2c| i2c.smbus_write_byte(command, value))
    }

    /// SMBus Read Word: reads a 16-bit little-endian word from register `command`.
    /// Set `swapped=True` for devices that send the word big-endian.
    #[pyo3(signature = (addr, command, swapped = false))]
    fn smbus_read_word(&self, addr: u16, command: u8, swapped: bool) -> PyResult<u16> {
        self.with_device(addr, "read SMBus word", |i2c| if swapped { i2c.smbus_read_word_swapped(command) } else { i2c.smbus_read_word(command) })
    }

    /// SMBus Write Word: writes a 16-bit little-endian word to register `command`.
    /// Set `swapped=True` for devices that expect the word big-endian.
    #[pyo3(signature = (addr, command, value, swapped = false))]
    fn smbus_write_word(&self, addr: u16, command: u8, value: u16, swapped: bool) -> PyResult<()> {
        self.with_device(addr, "write SMBus word", |i2c| if swapped { i2c.smbus_write_word_swapped(command, value) } else { i2c.smbus_write_word(command, value) })
    }

    /// SMBus Process Call: writes a 16-bit word to register `command` and reads a 16-bit word back.
    #[pyo3(signature = (addr, command, value, swapped = false))]
    fn smbus_process_call(&self, addr: u16, command: u8, value: u16, swapped: bool) -> PyResult<u16> {
        self.with_device(addr, "perform SMBus process call", |i2c| if swapped { i2c.smbus_process_call_swapped(command, value) } else { i2c.smbus_process_call(command, value) })
    }

    /// SMBus Block Read: reads up to 32 bytes from register `command`. The device sends the length.
    #[pyo3(signature = (addr, command))]
    fn smbus_block_read<'py>(&self, py: Python<'py>, addr: u16, command: u8) -> PyResult<Bound<'py, PyBytes>> {
        let data = self.with_device(addr, "read SMBus block", |i2c| {
            let mut buf = [0u8; 32];
            let len = i2c.smbus_block_read(command, &mut buf)?;
            Ok(buf[..len].to_vec())
        })?;
        Ok(PyBytes::new(py, &data))
    }

    /// SMBus Block Write: writes up to 32 bytes to register `command`, prefixed with the length.
    #[pyo3(signature = (addr, command, data))]
    fn smbus_block_write(&self, addr: u16, command: u8, data: &[u8]) -> PyResult<()> {
        self.with_device(addr, "write SMBus block", |i2c| i2c.smbus_block_write(command, data))
    }

    /// Enables or disables SMBus Packet Error Checking.
    #[pyo3(signature = (pec))]
    fn set_smbus_pec(&self, pec: bool) -> PyResult<()> {
        self.with_bus("set SMBus PEC", |i2c| i2c.set_smbus_pec(pec))
    }
}
