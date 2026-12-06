use std::collections::HashMap;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicU64, Ordering};

use super::{DownloadError, verify_sha256};

static NEXT_PARTIAL: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DownloadProgress {
    pub downloaded: u64,
    pub total: Option<u64>,
}

pub trait Downloader {
    fn download(
        &self,
        url: &str,
        destination: &Path,
        on_progress: &mut dyn FnMut(DownloadProgress),
    ) -> Result<(), DownloadError>;
}

#[derive(Debug, Clone)]
pub struct HttpDownloader {
    agent: ureq::Agent,
}

impl HttpDownloader {
    pub fn new() -> Self {
        Self {
            agent: ureq::Agent::new_with_defaults(),
        }
    }
}

impl Default for HttpDownloader {
    fn default() -> Self {
        Self::new()
    }
}

impl Downloader for HttpDownloader {
    fn download(
        &self,
        url: &str,
        destination: &Path,
        on_progress: &mut dyn FnMut(DownloadProgress),
    ) -> Result<(), DownloadError> {
        let mut response = self
            .agent
            .get(url)
            .call()
            .map_err(|error| DownloadError::Http(error.to_string()))?;
        let total = response.body().content_length();
        let partial = partial_path(destination);
        let result = write_stream(
            response.body_mut().as_reader(),
            &partial,
            total,
            on_progress,
        );
        finish_partial(result, &partial, destination)
    }
}

#[derive(Debug, Clone)]
pub struct MockDownloader {
    responses: HashMap<String, Vec<u8>>,
    chunk_size: usize,
}

impl MockDownloader {
    pub fn new() -> Self {
        Self {
            responses: HashMap::new(),
            chunk_size: 16 * 1024,
        }
    }

    pub fn with_response(mut self, url: impl Into<String>, body: impl Into<Vec<u8>>) -> Self {
        self.responses.insert(url.into(), body.into());
        self
    }

    pub fn with_chunk_size(mut self, chunk_size: usize) -> Self {
        self.chunk_size = chunk_size.max(1);
        self
    }
}

impl Default for MockDownloader {
    fn default() -> Self {
        Self::new()
    }
}

impl Downloader for MockDownloader {
    fn download(
        &self,
        url: &str,
        destination: &Path,
        on_progress: &mut dyn FnMut(DownloadProgress),
    ) -> Result<(), DownloadError> {
        let body = self
            .responses
            .get(url)
            .ok_or_else(|| DownloadError::NotFound(url.to_string()))?;
        let partial = partial_path(destination);
        let result = write_chunks(body, self.chunk_size, &partial, on_progress);
        finish_partial(result, &partial, destination)
    }
}

pub fn download_verified(
    downloader: &dyn Downloader,
    url: &str,
    expected_sha256: &str,
    destination: &Path,
    on_progress: &mut dyn FnMut(DownloadProgress),
) -> Result<(), DownloadError> {
    let partial = partial_path(destination);
    let result = (|| {
        downloader.download(url, &partial, on_progress)?;
        verify_sha256(&partial, expected_sha256)?;
        Ok(())
    })();
    finish_partial(result, &partial, destination)
}

fn write_chunks(
    body: &[u8],
    chunk_size: usize,
    path: &Path,
    on_progress: &mut dyn FnMut(DownloadProgress),
) -> Result<(), DownloadError> {
    ensure_parent(path)?;
    let mut file = BufWriter::new(File::create(path)?);
    let total = body.len() as u64;
    let mut downloaded = 0u64;

    for chunk in body.chunks(chunk_size) {
        file.write_all(chunk)?;
        downloaded += chunk.len() as u64;
        on_progress(DownloadProgress {
            downloaded,
            total: Some(total),
        });
    }

    file.flush()?;
    file.get_ref().sync_all()?;
    Ok(())
}

fn write_stream(
    mut reader: impl Read,
    path: &Path,
    total: Option<u64>,
    on_progress: &mut dyn FnMut(DownloadProgress),
) -> Result<(), DownloadError> {
    ensure_parent(path)?;
    let mut file = BufWriter::new(File::create(path)?);
    let mut buffer = [0u8; 64 * 1024];
    let mut downloaded = 0u64;

    loop {
        let read = reader.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        file.write_all(&buffer[..read])?;
        downloaded += read as u64;
        on_progress(DownloadProgress { downloaded, total });
    }

    file.flush()?;
    file.get_ref().sync_all()?;
    Ok(())
}

fn ensure_parent(path: &Path) -> Result<(), DownloadError> {
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        fs::create_dir_all(parent)?;
    }
    Ok(())
}

fn finish_partial(
    result: Result<(), DownloadError>,
    partial: &Path,
    destination: &Path,
) -> Result<(), DownloadError> {
    if let Err(error) = result {
        let _ = fs::remove_file(partial);
        return Err(error);
    }

    if destination.exists()
        && let Err(error) = fs::remove_file(destination)
    {
        let _ = fs::remove_file(partial);
        return Err(error.into());
    }

    if let Err(error) = fs::rename(partial, destination) {
        let _ = fs::remove_file(partial);
        return Err(error.into());
    }

    Ok(())
}

fn partial_path(destination: &Path) -> PathBuf {
    let sequence = NEXT_PARTIAL.fetch_add(1, Ordering::Relaxed);
    let mut name = destination
        .file_name()
        .map(|value| value.to_os_string())
        .unwrap_or_else(|| OsString::from("download"));
    name.push(format!(".{}.{}.part", process::id(), sequence));
    destination.with_file_name(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ABC_SHA256: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    #[test]
    fn mock_downloader_reports_progress_and_writes_file() {
        let directory = tempfile::tempdir().unwrap();
        let destination = directory.path().join("payload.bin");
        let downloader = MockDownloader::new()
            .with_response("https://example.test/payload.bin", vec![7u8; 100])
            .with_chunk_size(10);
        let mut events = Vec::new();

        downloader
            .download(
                "https://example.test/payload.bin",
                &destination,
                &mut |progress| events.push(progress),
            )
            .unwrap();

        assert_eq!(std::fs::read(&destination).unwrap(), vec![7u8; 100]);
        assert_eq!(events.len(), 10);
        assert_eq!(events.last().unwrap().downloaded, 100);
        assert_eq!(events.last().unwrap().total, Some(100));
    }

    #[test]
    fn download_verified_accepts_matching_checksum() {
        let directory = tempfile::tempdir().unwrap();
        let destination = directory.path().join("payload.txt");
        let downloader = MockDownloader::new()
            .with_response("https://example.test/payload.txt", b"abc".to_vec());

        download_verified(
            &downloader,
            "https://example.test/payload.txt",
            ABC_SHA256,
            &destination,
            &mut |_| {},
        )
        .unwrap();

        assert_eq!(std::fs::read(&destination).unwrap(), b"abc");
    }

    #[test]
    fn download_verified_rejects_checksum_mismatch() {
        let directory = tempfile::tempdir().unwrap();
        let destination = directory.path().join("payload.txt");
        let downloader = MockDownloader::new()
            .with_response("https://example.test/payload.txt", b"abc".to_vec());

        let result = download_verified(
            &downloader,
            "https://example.test/payload.txt",
            &"0".repeat(64),
            &destination,
            &mut |_| {},
        );

        assert!(matches!(
            result,
            Err(DownloadError::ChecksumMismatch { .. })
        ));
        assert!(!destination.exists());
        assert_eq!(std::fs::read_dir(directory.path()).unwrap().count(), 0);
    }

    #[test]
    fn mock_downloader_rejects_unknown_url() {
        let directory = tempfile::tempdir().unwrap();
        let destination = directory.path().join("payload.bin");
        let downloader = MockDownloader::new();

        assert!(matches!(
            downloader.download("https://example.test/missing", &destination, &mut |_| {}),
            Err(DownloadError::NotFound(_))
        ));
        assert!(!destination.exists());
    }
}
