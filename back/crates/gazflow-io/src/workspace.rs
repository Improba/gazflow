//! Paths shared by the backend's checked-in fixtures and local datasets.

use std::path::{Path, PathBuf};

fn backend_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Shared GasLib data directory at the root of the Cargo workspace.
pub fn data_dir() -> PathBuf {
    backend_dir().join("dat")
}

/// Repository documentation directory, adjacent to the Cargo workspace.
pub fn docs_dir() -> PathBuf {
    backend_dir().join("../docs")
}
