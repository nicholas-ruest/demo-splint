//! Anti-corruption boundary for untrusted ZIP archives.
use splint_types::{Bundle, BundlePath};
use std::io::{Cursor, Read};

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub archive_bytes: usize,
    pub files: usize,
    pub total_bytes: u64,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            archive_bytes: 8 << 20,
            files: 800,
            total_bytes: 24 << 20,
        }
    }
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum IntakeError {
    #[error("archive exceeds the size limit")]
    ArchiveTooLarge,
    #[error("not a readable ZIP archive")]
    NotZip,
    #[error("too many files")]
    TooManyFiles,
    #[error("unpacked content exceeds the size limit")]
    TooLarge,
    #[error("unsafe entry name: {0}")]
    UnsafeName(String),
    #[error("duplicate entry: {0}")]
    Duplicate(String),
    #[error("symbolic links are not accepted: {0}")]
    Symlink(String),
    #[error("archive holds no files")]
    Empty,
}

/// Entry count stated by the end-of-central-directory record.
fn declared_entries(bytes: &[u8]) -> Option<usize> {
    let at = bytes.windows(4).rposition(|w| w == b"PK\x05\x06")?;
    let n = bytes.get(at + 10..at + 12)?;
    Some(u16::from_le_bytes([n[0], n[1]]) as usize)
}

/// Read an archive into a bundle, stripping one shared top-level folder.
pub fn read_zip(bytes: &[u8], limits: Limits) -> Result<Bundle, IntakeError> {
    read(bytes, limits, true)
}

/// Read an archive keeping every folder, for comparing a copy against a record of its names.
pub fn read_zip_verbatim(bytes: &[u8], limits: Limits) -> Result<Bundle, IntakeError> {
    read(bytes, limits, false)
}

fn read(bytes: &[u8], limits: Limits, strip: bool) -> Result<Bundle, IntakeError> {
    if bytes.len() > limits.archive_bytes {
        return Err(IntakeError::ArchiveTooLarge);
    }
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| IntakeError::NotZip)?;
    if zip.len() > limits.files {
        return Err(IntakeError::TooManyFiles);
    }
    if declared_entries(bytes).is_some_and(|n| n != zip.len()) {
        return Err(IntakeError::Duplicate("two entries share one name".into()));
    }
    let mut entries = Vec::new();
    let mut total = 0u64;
    for i in 0..zip.len() {
        let file = zip.by_index(i).map_err(|_| IntakeError::NotZip)?;
        let name = file.name().map_err(|_| IntakeError::NotZip)?.into_owned();
        if file.is_dir() || name.starts_with("__MACOSX/") || name.ends_with(".DS_Store") {
            continue;
        }
        if file.unix_mode().is_some_and(|m| m & 0o170000 == 0o120000) {
            return Err(IntakeError::Symlink(name));
        }
        // Declared sizes are untrusted: bound the actual stream instead.
        let mut data = Vec::new();
        file.take(limits.total_bytes - total + 1)
            .read_to_end(&mut data)
            .map_err(|_| IntakeError::NotZip)?;
        total += data.len() as u64;
        if total > limits.total_bytes {
            return Err(IntakeError::TooLarge);
        }
        entries.push((name, data));
    }
    let root = entries
        .first()
        .filter(|_| strip)
        .and_then(|(n, _)| n.split_once('/'))
        .filter(|(r, _)| !matches!(*r, "" | "." | ".."))
        .map(|(r, _)| format!("{r}/"))
        .filter(|r| entries.iter().all(|(n, _)| n.starts_with(r.as_str())));
    let mut bundle = Bundle::default();
    for (name, data) in entries {
        let short = root
            .as_deref()
            .and_then(|r| name.strip_prefix(r))
            .unwrap_or(&name);
        let path = BundlePath::new(short).map_err(|_| IntakeError::UnsafeName(name.clone()))?;
        if bundle.files.insert(path, data).is_some() {
            return Err(IntakeError::Duplicate(name));
        }
    }
    if bundle.files.is_empty() {
        return Err(IntakeError::Empty);
    }
    Ok(bundle)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    fn zip_of(entries: &[(&str, &str)]) -> Vec<u8> {
        let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (n, b) in entries {
            w.start_file(*n, zip::write::SimpleFileOptions::default())
                .unwrap();
            w.write_all(b.as_bytes()).unwrap();
        }
        w.finish().unwrap().into_inner()
    }
    #[test]
    fn strips_shared_root() {
        let b = read_zip(
            &zip_of(&[("demo/index.html", "x"), ("demo/a.js", "y")]),
            Limits::default(),
        )
        .unwrap();
        assert!(b
            .files
            .contains_key(&BundlePath::new("index.html").unwrap()));
    }
    #[test]
    fn rejects_hostile_archives() {
        let d = Limits::default();
        assert_eq!(read_zip(b"nope", d), Err(IntakeError::NotZip));
        assert!(matches!(
            read_zip(&zip_of(&[("../evil", "x")]), d),
            Err(IntakeError::UnsafeName(_))
        ));
        let small = Limits {
            total_bytes: 3,
            ..d
        };
        assert_eq!(
            read_zip(&zip_of(&[("a", "xxxxxxxx")]), small),
            Err(IntakeError::TooLarge)
        );
        assert_eq!(read_zip(&zip_of(&[]), d), Err(IntakeError::Empty));
    }
}
