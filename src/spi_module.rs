use once_cell::sync::Lazy;
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyList};
use pyo3::{pyclass, pymethods, Py, PyErr, PyResult, Python};
use rppal::spi::{BitOrder, Bus, Mode, Polarity, Segment, SlaveSelect, Spi};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};


#[pyclass(eq, eq_int, from_py_object)]
#[derive(Clone, Copy, Debug, PartialEq)]
/// SPI clock polarity (CPOL) and phase (CPHA) mode.
pub enum SPIMode {
    /// CPOL 0, CPHA 0
    MODE0,
    /// CPOL 0, CPHA 1
    MODE1,
    /// CPOL 1, CPHA 0
    MODE2,
    /// CPOL 1, CPHA 1
    MODE3,
}


impl From<SPIMode> for Mode {
    fn from(mode: SPIMode) -> Self {
        match mode {
            SPIMode::MODE0 => Mode::Mode0,
            SPIMode::MODE1 => Mode::Mode1,
            SPIMode::MODE2 => Mode::Mode2,
            SPIMode::MODE3 => Mode::Mode3,
        }
    }
}


impl From<Mode> for SPIMode {
    fn from(mode: Mode) -> Self {
        match mode {
            Mode::Mode0 => SPIMode::MODE0,
            Mode::Mode1 => SPIMode::MODE1,
            Mode::Mode2 => SPIMode::MODE2,
            Mode::Mode3 => SPIMode::MODE3,
        }
    }
}


#[pyclass(eq, eq_int, from_py_object)]
#[derive(Clone, Copy, Debug, PartialEq)]
/// Order in which the bits of each word are shifted out.
#[allow(non_camel_case_types)]
pub enum SPIBitOrder {
    MSB_FIRST,
    LSB_FIRST,
}


impl From<SPIBitOrder> for BitOrder {
    fn from(order: SPIBitOrder) -> Self {
        match order {
            SPIBitOrder::MSB_FIRST => BitOrder::MsbFirst,
            SPIBitOrder::LSB_FIRST => BitOrder::LsbFirst,
        }
    }
}


impl From<BitOrder> for SPIBitOrder {
    fn from(order: BitOrder) -> Self {
        match order {
            BitOrder::MsbFirst => SPIBitOrder::MSB_FIRST,
            BitOrder::LsbFirst => SPIBitOrder::LSB_FIRST,
        }
    }
}


#[pyclass(eq, eq_int, from_py_object)]
#[derive(Clone, Copy, Debug, PartialEq)]
/// Active level of the slave select (chip select) line.
#[allow(non_camel_case_types)]
pub enum SPISlaveSelectPolarity {
    ACTIVE_LOW,
    ACTIVE_HIGH,
}


impl From<SPISlaveSelectPolarity> for Polarity {
    fn from(polarity: SPISlaveSelectPolarity) -> Self {
        match polarity {
            SPISlaveSelectPolarity::ACTIVE_LOW => Polarity::ActiveLow,
            SPISlaveSelectPolarity::ACTIVE_HIGH => Polarity::ActiveHigh,
        }
    }
}


impl From<Polarity> for SPISlaveSelectPolarity {
    fn from(polarity: Polarity) -> Self {
        match polarity {
            Polarity::ActiveLow => SPISlaveSelectPolarity::ACTIVE_LOW,
            Polarity::ActiveHigh => SPISlaveSelectPolarity::ACTIVE_HIGH,
        }
    }
}


#[pyclass]
#[derive(Clone, Debug)]
/// One part of a multi-segment SPI transaction (see SPIManager.transfer_segments).
///
/// - write only: set `write_data`.
/// - read only: set `read_length`.
/// - full duplex: set both (`read_length` must equal `len(write_data)`).
///
/// `clock_speed_hz`, `delay_us` and `bits_per_word` override the device settings for this segment only
/// (0 keeps the device setting). `ss_change` toggles slave select after this segment (or keeps it active
/// after the final segment).
pub struct SPISegment {
    write_data: Option<Vec<u8>>,
    #[pyo3(get, set)]
    read_length: Option<usize>,
    #[pyo3(get, set)]
    clock_speed_hz: u32,
    #[pyo3(get, set)]
    delay_us: u16,
    #[pyo3(get, set)]
    bits_per_word: u8,
    #[pyo3(get, set)]
    ss_change: bool,
}


#[pymethods]
impl SPISegment {
    #[new]
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (write_data = None, read_length = None, clock_speed_hz = 0, delay_us = 0, bits_per_word = 0, ss_change = false))]
    fn new(write_data: Option<Vec<u8>>, read_length: Option<usize>, clock_speed_hz: u32, delay_us: u16, bits_per_word: u8, ss_change: bool)
           -> PyResult<Self> {
        let segment = SPISegment { write_data, read_length, clock_speed_hz, delay_us, bits_per_word, ss_change };
        segment.validate()?;
        Ok(segment)
    }

    #[getter]
    fn write_data<'py>(&self, py: Python<'py>) -> Option<Bound<'py, PyBytes>> {
        self.write_data.as_ref().map(|data| PyBytes::new(py, data))
    }

    #[setter]
    fn set_write_data(&mut self, write_data: Option<Vec<u8>>) {
        self.write_data = write_data;
    }

    fn __repr__(&self, py: Python) -> PyResult<String> {
        let write_data = match self.write_data(py) {
            Some(data) => data.repr()?.to_string(),
            None => "None".to_string(),
        };
        let read_length = self.read_length.map_or("None".to_string(), |length| length.to_string());
        let ss_change = if self.ss_change { "True" } else { "False" };
        Ok(format!(
            "SPISegment(write_data={}, read_length={}, clock_speed_hz={}, delay_us={}, bits_per_word={}, ss_change={})",
            write_data, read_length, self.clock_speed_hz, self.delay_us, self.bits_per_word, ss_change
        ))
    }
}


impl SPISegment {
    fn validate(&self) -> PyResult<()> {
        match (&self.write_data, self.read_length) {
            (None, None) => Err(PyErr::new::<pyo3::exceptions::PyValueError, _>("SPISegment needs write_data, read_length, or both")),
            (Some(data), Some(length)) if data.len() != length => Err(PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
                "Full duplex SPISegment needs read_length ({}) equal to len(write_data) ({})", length, data.len()
            ))),
            _ => Ok(()),
        }
    }
}


fn to_bus(bus: u8) -> PyResult<Bus> {
    Ok(match bus {
        0 => Bus::Spi0,
        1 => Bus::Spi1,
        2 => Bus::Spi2,
        3 => Bus::Spi3,
        4 => Bus::Spi4,
        5 => Bus::Spi5,
        6 => Bus::Spi6,
        _ => return Err(PyErr::new::<pyo3::exceptions::PyValueError, _>(format!("Invalid SPI bus {}, must be between 0 and 6", bus))),
    })
}


fn to_slave_select(slave_select: u8) -> PyResult<SlaveSelect> {
    Ok(match slave_select {
        0 => SlaveSelect::Ss0,
        1 => SlaveSelect::Ss1,
        2 => SlaveSelect::Ss2,
        3 => SlaveSelect::Ss3,
        4 => SlaveSelect::Ss4,
        5 => SlaveSelect::Ss5,
        6 => SlaveSelect::Ss6,
        7 => SlaveSelect::Ss7,
        8 => SlaveSelect::Ss8,
        9 => SlaveSelect::Ss9,
        10 => SlaveSelect::Ss10,
        11 => SlaveSelect::Ss11,
        12 => SlaveSelect::Ss12,
        13 => SlaveSelect::Ss13,
        14 => SlaveSelect::Ss14,
        15 => SlaveSelect::Ss15,
        _ => return Err(PyErr::new::<pyo3::exceptions::PyValueError, _>(format!("Invalid slave select {}, must be between 0 and 15", slave_select))),
    })
}


fn spi_err(action: &str, e: rppal::spi::Error) -> PyErr {
    PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(format!("Failed to {}: {}", action, e))
}


type SpiKey = (u8, u8);


// Singleton instance of SPIManager
static SPI_MANAGER: Lazy<Arc<Mutex<SPIManager>>> = Lazy::new(|| {
    Arc::new(Mutex::new(SPIManager::new_singleton()))
});


#[pyclass]
/// SPIManager provides methods to communicate with SPI devices.
///
/// Each device is identified by its bus and slave select (chip select) line, so multiple
/// devices can be open at the same time. Every method defaults to bus 0, slave select 0.
///
/// Example usage in Python:
///
/// ```python
/// spi = gpio_manager.SPIManager()
/// spi.open(bus=0, slave_select=0, clock_speed_hz=1_000_000)
/// response = spi.transfer(b'\x01\x80\x00')
/// spi.close()
/// ```
pub struct SPIManager {
    devices: Arc<Mutex<HashMap<SpiKey, Arc<Mutex<Spi>>>>>,
}


impl SPIManager {
    fn new_singleton() -> Self {
        Self {
            devices: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    fn shared(py: Python) -> PyResult<Py<SPIManager>> {
        let manager = SPI_MANAGER.lock().unwrap();
        Py::new(py, SPIManager {
            devices: Arc::clone(&manager.devices),
        })
    }

    /// Returns the device for the given bus/slave select without holding the device map lock,
    /// so a transfer on one device never blocks another.
    fn device(&self, bus: u8, slave_select: u8) -> PyResult<Arc<Mutex<Spi>>> {
        self.devices
            .lock()
            .unwrap()
            .get(&(bus, slave_select))
            .cloned()
            .ok_or_else(|| PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(format!(
                "SPI device on bus {} slave select {} is not opened", bus, slave_select
            )))
    }
}


#[pymethods]
impl SPIManager {
    #[new]
    /// Initializes a new SPIManager instance. All instances share the same open devices.
    fn new(py: Python) -> PyResult<Py<SPIManager>> {
        SPIManager::shared(py)
    }

    /// Opens an SPI device.
    ///
    /// Parameters:
    /// - `bus` (int): The SPI bus (0-6, default 0).
    /// - `slave_select` (int): The slave select / chip select line (0-15, default 0).
    /// - `clock_speed_hz` (int): The clock speed in Hz (default 1 MHz).
    /// - `mode` (SPIMode): The SPI mode (default MODE0).
    #[pyo3(signature = (bus = 0, slave_select = 0, clock_speed_hz = 1_000_000, mode = SPIMode::MODE0))]
    fn open(&self, bus: u8, slave_select: u8, clock_speed_hz: u32, mode: SPIMode) -> PyResult<()> {
        let mut devices = self.devices.lock().unwrap();
        if devices.contains_key(&(bus, slave_select)) {
            return Err(PyErr::new::<pyo3::exceptions::PyConnectionRefusedError, _>(format!(
                "SPI device on bus {} slave select {} is already opened", bus, slave_select
            )));
        }
        let spi = Spi::new(to_bus(bus)?, to_slave_select(slave_select)?, clock_speed_hz, mode.into())
            .map_err(|e| spi_err(&format!("open SPI bus {} slave select {}", bus, slave_select), e))?;
        devices.insert((bus, slave_select), Arc::new(Mutex::new(spi)));
        Ok(())
    }

    /// Closes an SPI device.
    #[pyo3(signature = (bus = 0, slave_select = 0))]
    fn close(&self, bus: u8, slave_select: u8) -> PyResult<()> {
        let mut devices = self.devices.lock().unwrap();
        if devices.remove(&(bus, slave_select)).is_none() {
            return Err(PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(format!(
                "SPI device on bus {} slave select {} is not opened", bus, slave_select
            )));
        }
        Ok(())
    }

    /// Returns True if the given SPI device is open.
    #[pyo3(signature = (bus = 0, slave_select = 0))]
    fn is_open(&self, bus: u8, slave_select: u8) -> bool {
        self.devices.lock().unwrap().contains_key(&(bus, slave_select))
    }

    /// Writes data to the device, ignoring any data received. Returns the number of bytes written.
    #[pyo3(signature = (data, bus = 0, slave_select = 0))]
    fn write(&self, py: Python, data: &[u8], bus: u8, slave_select: u8) -> PyResult<usize> {
        let device = self.device(bus, slave_select)?;
        let data = data.to_vec();
        py.detach(|| device.lock().unwrap().write(&data))
          .map_err(|e| spi_err("write data", e))
    }

    /// Reads `length` bytes from the device (zero bytes are shifted out while reading).
    #[pyo3(signature = (length, bus = 0, slave_select = 0))]
    fn read<'py>(&self, py: Python<'py>, length: usize, bus: u8, slave_select: u8) -> PyResult<Bound<'py, PyBytes>> {
        let device = self.device(bus, slave_select)?;
        let buf = py.detach(|| {
            let mut buf = vec![0u8; length];
            let read = device.lock().unwrap().read(&mut buf)?;
            buf.truncate(read);
            Ok(buf)
        }).map_err(|e| spi_err("read data", e))?;
        Ok(PyBytes::new(py, &buf))
    }

    /// Full-duplex transfer: sends `data` while simultaneously receiving the same number of bytes.
    #[pyo3(signature = (data, bus = 0, slave_select = 0))]
    fn transfer<'py>(&self, py: Python<'py>, data: &[u8], bus: u8, slave_select: u8) -> PyResult<Bound<'py, PyBytes>> {
        let device = self.device(bus, slave_select)?;
        let data = data.to_vec();
        let buf = py.detach(|| {
            let mut buf = vec![0u8; data.len()];
            let read = device.lock().unwrap().transfer(&mut buf, &data)?;
            buf.truncate(read);
            Ok(buf)
        }).map_err(|e| spi_err("transfer data", e))?;
        Ok(PyBytes::new(py, &buf))
    }

    /// Half-duplex transaction: writes `write_data`, then reads `read_length` bytes, keeping
    /// slave select active for the whole transaction.
    #[pyo3(signature = (write_data, read_length, bus = 0, slave_select = 0))]
    fn write_read<'py>(&self, py: Python<'py>, write_data: &[u8], read_length: usize, bus: u8, slave_select: u8) -> PyResult<Bound<'py, PyBytes>> {
        let device = self.device(bus, slave_select)?;
        let write_data = write_data.to_vec();
        let buf = py.detach(|| {
            let mut buf = vec![0u8; read_length];
            device.lock().unwrap().transfer_segments(&[
                Segment::with_write(&write_data),
                Segment::with_read(&mut buf),
            ])?;
            Ok(buf)
        }).map_err(|e| spi_err("write/read data", e))?;
        Ok(PyBytes::new(py, &buf))
    }

    /// Sets the clock speed in Hz.
    #[pyo3(signature = (clock_speed_hz, bus = 0, slave_select = 0))]
    fn set_clock_speed(&self, clock_speed_hz: u32, bus: u8, slave_select: u8) -> PyResult<()> {
        self.device(bus, slave_select)?.lock().unwrap().set_clock_speed(clock_speed_hz)
            .map_err(|e| spi_err("set clock speed", e))
    }

    /// Returns the clock speed in Hz.
    #[pyo3(signature = (bus = 0, slave_select = 0))]
    fn get_clock_speed(&self, bus: u8, slave_select: u8) -> PyResult<u32> {
        self.device(bus, slave_select)?.lock().unwrap().clock_speed()
            .map_err(|e| spi_err("get clock speed", e))
    }

    /// Sets the SPI mode.
    #[pyo3(signature = (mode, bus = 0, slave_select = 0))]
    fn set_mode(&self, mode: SPIMode, bus: u8, slave_select: u8) -> PyResult<()> {
        self.device(bus, slave_select)?.lock().unwrap().set_mode(mode.into())
            .map_err(|e| spi_err("set mode", e))
    }

    /// Returns the SPI mode.
    #[pyo3(signature = (bus = 0, slave_select = 0))]
    fn get_mode(&self, bus: u8, slave_select: u8) -> PyResult<SPIMode> {
        self.device(bus, slave_select)?.lock().unwrap().mode()
            .map(SPIMode::from)
            .map_err(|e| spi_err("get mode", e))
    }

    /// Sets the bit order. Note: the Raspberry Pi SPI driver only supports MSB_FIRST.
    #[pyo3(signature = (bit_order, bus = 0, slave_select = 0))]
    fn set_bit_order(&self, bit_order: SPIBitOrder, bus: u8, slave_select: u8) -> PyResult<()> {
        self.device(bus, slave_select)?.lock().unwrap().set_bit_order(bit_order.into())
            .map_err(|e| spi_err("set bit order", e))
    }

    /// Returns the bit order.
    #[pyo3(signature = (bus = 0, slave_select = 0))]
    fn get_bit_order(&self, bus: u8, slave_select: u8) -> PyResult<SPIBitOrder> {
        self.device(bus, slave_select)?.lock().unwrap().bit_order()
            .map(SPIBitOrder::from)
            .map_err(|e| spi_err("get bit order", e))
    }

    /// Sets the number of bits per word.
    #[pyo3(signature = (bits_per_word, bus = 0, slave_select = 0))]
    fn set_bits_per_word(&self, bits_per_word: u8, bus: u8, slave_select: u8) -> PyResult<()> {
        self.device(bus, slave_select)?.lock().unwrap().set_bits_per_word(bits_per_word)
            .map_err(|e| spi_err("set bits per word", e))
    }

    /// Returns the number of bits per word.
    #[pyo3(signature = (bus = 0, slave_select = 0))]
    fn get_bits_per_word(&self, bus: u8, slave_select: u8) -> PyResult<u8> {
        self.device(bus, slave_select)?.lock().unwrap().bits_per_word()
            .map_err(|e| spi_err("get bits per word", e))
    }

    /// Sets the slave select polarity.
    #[pyo3(signature = (polarity, bus = 0, slave_select = 0))]
    fn set_ss_polarity(&self, polarity: SPISlaveSelectPolarity, bus: u8, slave_select: u8) -> PyResult<()> {
        self.device(bus, slave_select)?.lock().unwrap().set_ss_polarity(polarity.into())
            .map_err(|e| spi_err("set slave select polarity", e))
    }

    /// Returns the slave select polarity.
    #[pyo3(signature = (bus = 0, slave_select = 0))]
    fn get_ss_polarity(&self, bus: u8, slave_select: u8) -> PyResult<SPISlaveSelectPolarity> {
        self.device(bus, slave_select)?.lock().unwrap().ss_polarity()
            .map(SPISlaveSelectPolarity::from)
            .map_err(|e| spi_err("get slave select polarity", e))
    }

    /// Performs several segments in a single transaction. Slave select stays active between
    /// segments unless a segment sets `ss_change`.
    ///
    /// Returns a list with the bytes read for each segment (empty bytes for write-only segments).
    #[pyo3(signature = (segments, bus = 0, slave_select = 0))]
    fn transfer_segments<'py>(&self, py: Python<'py>, segments: Vec<PyRef<'py, SPISegment>>, bus: u8, slave_select: u8) -> PyResult<Bound<'py, PyList>> {
        let segments: Vec<SPISegment> = segments.iter().map(|segment| (**segment).clone()).collect();
        for segment in &segments {
            segment.validate()?;
        }
        let device = self.device(bus, slave_select)?;
        let reads = py.detach(|| {
            let mut read_buffers: Vec<Vec<u8>> = segments.iter().map(|segment| vec![0u8; segment.read_length.unwrap_or(0)]).collect();
            let rppal_segments: Vec<Segment> = segments
                .iter()
                .zip(read_buffers.iter_mut())
                .map(|(segment, read_buffer)| Segment::with_settings(
                    segment.read_length.map(|_| read_buffer.as_mut_slice()),
                    segment.write_data.as_deref(),
                    segment.clock_speed_hz,
                    segment.delay_us,
                    segment.bits_per_word,
                    segment.ss_change,
                ))
                .collect();
            device.lock().unwrap().transfer_segments(&rppal_segments)?;
            drop(rppal_segments);
            Ok(read_buffers)
        }).map_err(|e| spi_err("transfer segments", e))?;
        PyList::new(py, reads.iter().map(|data| PyBytes::new(py, data)))
    }

    /// Returns a copy of `data` with the bit order of every byte reversed. Useful for talking to
    /// LSB-first devices, since the Raspberry Pi SPI driver only supports MSB_FIRST.
    #[staticmethod]
    fn reverse_bits<'py>(py: Python<'py>, data: &[u8]) -> Bound<'py, PyBytes> {
        let mut data = data.to_vec();
        rppal::spi::reverse_bits(&mut data);
        PyBytes::new(py, &data)
    }

    /// Closes all open SPI devices.
    #[pyo3(signature = ())]
    fn cleanup(&self) -> PyResult<()> {
        self.devices.lock().unwrap().clear();
        Ok(())
    }
}
