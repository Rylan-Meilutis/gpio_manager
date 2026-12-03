use pyo3::{pyclass, pymethods, PyErr, PyResult};
use rppal::system;


#[pyclass(frozen)]
/// Information about the Raspberry Pi the program is running on.
///
/// Example usage in Python:
///
/// ```python
/// info = gpio_manager.DeviceInfo()
/// print(info.model, info.soc)
/// ```
pub struct DeviceInfo {
    #[pyo3(get)]
    /// The Raspberry Pi model, e.g. "Raspberry Pi 5".
    model: String,
    #[pyo3(get)]
    /// The system on chip, e.g. "BCM2712".
    soc: String,
}


#[pymethods]
impl DeviceInfo {
    #[new]
    /// Detects the Raspberry Pi model and SoC. Raises RuntimeError on unsupported hardware.
    fn new() -> PyResult<Self> {
        let info = system::DeviceInfo::new()
            .map_err(|e| PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(format!("Failed to identify device: {}", e)))?;
        Ok(DeviceInfo {
            model: info.model().to_string(),
            soc: info.soc().to_string(),
        })
    }

    fn __repr__(&self) -> String {
        format!("DeviceInfo(model='{}', soc='{}')", self.model, self.soc)
    }
}
