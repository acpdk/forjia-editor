//! Reading a file that another program may be writing, or that may not be what it says.

use std::fs::File;
use std::io::{self, Read as _};
use std::path::Path;

use serde::de::DeserializeOwned;

/// The largest file read whole. A plan of 2,000 tasks takes about 3 MB.
pub const MAX_FILE_BYTES: u64 = 16 * 1024 * 1024;

/// The text of a file, without the byte order mark that some editors of Windows add.
///
/// # Errors
///
/// The file is missing, is not UTF-8 or has more than [`MAX_FILE_BYTES`].
pub fn read_bounded(path: &Path) -> io::Result<String> {
    let mut text = String::new();
    // One byte more than allowed tells a file at the limit from one over it.
    File::open(path)?.take(MAX_FILE_BYTES.saturating_add(1)).read_to_string(&mut text)?;
    if text.len() as u64 > MAX_FILE_BYTES {
        return Err(io::Error::new(io::ErrorKind::FileTooLarge, "the file is over 16 MB"));
    }
    match text.strip_prefix('\u{feff}') {
        Some(rest) => Ok(rest.to_owned()),
        None => Ok(text),
    }
}

/// The JSON object of a file as a value of `T`, or `None` when the file does not exist.
pub(crate) fn read_json<T: DeserializeOwned>(path: &Path) -> Result<Option<T>, String> {
    match read_bounded(path) {
        // serde also takes a list for a struct, so `[]` would pass for an empty plan.
        Ok(text) if !text.trim_start().starts_with('{') => Err("it is not a JSON object".into()),
        Ok(text) => serde_json::from_str(&text).map(Some).map_err(|error| error.to_string()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.to_string()),
    }
}
