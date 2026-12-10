//! Reading files from the disk.

use crate::Error;

/// Reads a whole file.
pub async fn load_file(path: &str) -> Result<Vec<u8>, Error> {
    std::fs::read(path).map_err(|e| Error::File(format!("{path}: {e}")))
}
