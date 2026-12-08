use govee_toolkit::installed::{self, LATEST};
use pyo3::prelude::*;
use pyo3_async_runtimes::tokio::future_into_py;

use crate::conv::to_py;
use crate::errors::map;

/// The catalog in use: `version`, `source` (`embedded` or `bundle`),
/// `embedded`, `refused` (why a cached bundle was set aside) and `held` (the
/// files that need a later build). Reads no network.
#[pyfunction]
fn catalog_status(py: Python<'_>) -> PyResult<Py<PyAny>> {
    to_py(py, &map(installed::load())?.report())
}

/// Download the latest signed catalog, check it and install it when it is
/// newer. A `Catalog` or a `Govee` made before keeps its catalog: the next
/// one uses the update. Raises `ConfigError` with the code `catalog_bundle`
/// when the download, the signature or the files fail.
#[pyfunction]
fn update_catalog(py: Python<'_>) -> PyResult<Bound<'_, PyAny>> {
    future_into_py(py, async move {
        let report = map(installed::update(LATEST).await)?.report();
        Python::attach(|py| to_py(py, &report))
    })
}

/// Delete the installed bundle, so that the next start uses the embedded
/// catalog. Returns whether there was one.
#[pyfunction]
fn reset_catalog() -> PyResult<bool> {
    map(installed::reset())
}

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(catalog_status, module)?)?;
    module.add_function(wrap_pyfunction!(update_catalog, module)?)?;
    module.add_function(wrap_pyfunction!(reset_catalog, module)?)
}
