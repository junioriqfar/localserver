use std::fs::{self, File};
use std::io;
use std::path::Path;

use super::{DownloadError, safe_join};

pub trait ArchiveExtractor {
    fn extract(&self, archive: &Path, destination: &Path) -> Result<(), DownloadError>;
}

#[derive(Debug, Clone, Copy, Default)]
pub struct ZipExtractor;

impl ArchiveExtractor for ZipExtractor {
    fn extract(&self, archive: &Path, destination: &Path) -> Result<(), DownloadError> {
        let file = File::open(archive)?;
        let mut zip = zip::ZipArchive::new(file)
            .map_err(|error| DownloadError::Archive(error.to_string()))?;
        fs::create_dir_all(destination)?;

        for index in 0..zip.len() {
            let mut entry = zip
                .by_index(index)
                .map_err(|error| DownloadError::Archive(error.to_string()))?;
            let entry_name = entry
                .name()
                .map_err(|error| DownloadError::Archive(error.to_string()))?
                .into_owned();
            let relative = entry.enclosed_name().ok_or_else(|| {
                DownloadError::Archive(format!("unsafe path in archive: {entry_name}"))
            })?;
            let target = safe_join(destination, &relative)?;

            if entry.is_dir() {
                fs::create_dir_all(&target)?;
            } else {
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent)?;
                }
                let mut output = File::create(&target)?;
                io::copy(&mut entry, &mut output)?;
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use zip::write::SimpleFileOptions;

    use super::*;

    fn write_archive(path: &Path, entries: &[(&str, &[u8])]) {
        let file = File::create(path).unwrap();
        let mut writer = zip::ZipWriter::new(file);
        for (name, contents) in entries {
            writer
                .start_file(*name, SimpleFileOptions::default())
                .unwrap();
            writer.write_all(contents).unwrap();
        }
        writer.finish().unwrap();
    }

    #[test]
    fn extracts_zip_entries() {
        let directory = tempfile::tempdir().unwrap();
        let archive = directory.path().join("php.zip");
        let destination = directory.path().join("staging");
        write_archive(&archive, &[("bin/php.exe", b"binary")]);

        ZipExtractor.extract(&archive, &destination).unwrap();

        assert_eq!(
            std::fs::read(destination.join("bin").join("php.exe")).unwrap(),
            b"binary"
        );
    }

    #[test]
    fn rejects_zip_slip_entries() {
        let directory = tempfile::tempdir().unwrap();
        let archive = directory.path().join("evil.zip");
        let destination = directory.path().join("staging");
        write_archive(&archive, &[("../escape.txt", b"evil")]);

        assert!(matches!(
            ZipExtractor.extract(&archive, &destination),
            Err(DownloadError::Archive(_))
        ));
        assert!(!directory.path().join("escape.txt").exists());
    }
}
