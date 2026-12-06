use std::fmt::Write as _;
use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

use sha2::{Digest, Sha256};

use super::DownloadError;

pub fn sha256_file(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];

    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }

    let digest = hasher.finalize();
    Ok(to_hex(digest.as_ref()))
}

pub fn verify_sha256(path: &Path, expected: &str) -> Result<(), DownloadError> {
    let expected = normalize_sha256(expected)
        .ok_or_else(|| DownloadError::InvalidChecksum(expected.to_string()))?;
    let actual = sha256_file(path)?;
    if actual == expected {
        Ok(())
    } else {
        Err(DownloadError::ChecksumMismatch { expected, actual })
    }
}

pub fn normalize_sha256(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.len() == 64 && trimmed.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        Some(trimmed.to_ascii_lowercase())
    } else {
        None
    }
}

fn to_hex(bytes: &[u8]) -> String {
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(output, "{byte:02x}");
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    const ABC_SHA256: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    #[test]
    fn hashes_file_contents() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("payload.txt");
        std::fs::write(&path, b"abc").unwrap();
        assert_eq!(sha256_file(&path).unwrap(), ABC_SHA256);
    }

    #[test]
    fn accepts_matching_checksum_case_insensitively() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("payload.txt");
        std::fs::write(&path, b"abc").unwrap();
        assert!(verify_sha256(&path, &ABC_SHA256.to_ascii_uppercase()).is_ok());
    }

    #[test]
    fn rejects_mismatching_checksum() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("payload.txt");
        std::fs::write(&path, b"abc").unwrap();
        let wrong = "0".repeat(64);
        assert!(matches!(
            verify_sha256(&path, &wrong),
            Err(DownloadError::ChecksumMismatch { .. })
        ));
    }

    #[test]
    fn rejects_malformed_checksum() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("payload.txt");
        std::fs::write(&path, b"abc").unwrap();
        assert!(matches!(
            verify_sha256(&path, "abc"),
            Err(DownloadError::InvalidChecksum(_))
        ));
    }
}
