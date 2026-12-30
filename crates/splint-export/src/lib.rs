//! Deterministic ZIP: same bundle, same bytes.
use splint_types::Bundle;
use std::io::{Cursor, Write};
use zip::write::SimpleFileOptions;

#[derive(Debug, thiserror::Error)]
pub enum ExportError {
    #[error("could not write archive: {0}")]
    Write(String),
}

pub fn write_zip(bundle: &Bundle) -> Result<Vec<u8>, ExportError> {
    let fail = |e: String| ExportError::Write(e);
    let options = SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .last_modified_time(zip::DateTime::default());
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (path, bytes) in &bundle.files {
        w.start_file(path.as_str(), options)
            .map_err(|e| fail(e.to_string()))?;
        w.write_all(bytes).map_err(|e| fail(e.to_string()))?;
    }
    Ok(w.finish().map_err(|e| fail(e.to_string()))?.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use splint_types::BundlePath;
    #[test]
    fn is_byte_stable() {
        let mut b = Bundle::default();
        b.files
            .insert(BundlePath::new("a/b.txt").unwrap(), b"hi".to_vec());
        assert_eq!(write_zip(&b).unwrap(), write_zip(&b).unwrap());
    }
}
