mod archive;
mod checksum;
mod downloader;
mod install;
mod manifest;
mod path;

use std::fmt;
use std::io;

pub use archive::{ArchiveExtractor, ZipExtractor};
pub use checksum::{sha256_file, verify_sha256};
pub use downloader::{
    DownloadProgress, Downloader, HttpDownloader, MockDownloader, download_verified,
};
pub use install::{InstallError, install_staged};
pub use manifest::{
    ComponentKind, ManifestError, StackComponent, StackManifest, embed_manifest, embedded_manifest,
};
pub use path::{PathError, safe_join, validate_relative_path};

#[derive(Debug)]
pub enum DownloadError {
    Http(String),
    Io(io::Error),
    InvalidChecksum(String),
    ChecksumMismatch { expected: String, actual: String },
    UnsafePath(PathError),
    Archive(String),
    Install(InstallError),
    NotFound(String),
}

impl fmt::Display for DownloadError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Http(message) => write!(formatter, "http error: {message}"),
            Self::Io(error) => write!(formatter, "io error: {error}"),
            Self::InvalidChecksum(value) => write!(formatter, "invalid sha256 digest: {value}"),
            Self::ChecksumMismatch { expected, actual } => {
                write!(
                    formatter,
                    "sha256 mismatch: expected {expected}, got {actual}"
                )
            }
            Self::UnsafePath(error) => write!(formatter, "unsafe path: {error}"),
            Self::Archive(message) => write!(formatter, "archive error: {message}"),
            Self::Install(error) => write!(formatter, "install error: {error}"),
            Self::NotFound(url) => write!(formatter, "no mock response for {url}"),
        }
    }
}

impl std::error::Error for DownloadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::UnsafePath(error) => Some(error),
            Self::Install(error) => Some(error),
            _ => None,
        }
    }
}

impl From<io::Error> for DownloadError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<PathError> for DownloadError {
    fn from(error: PathError) -> Self {
        Self::UnsafePath(error)
    }
}

impl From<InstallError> for DownloadError {
    fn from(error: InstallError) -> Self {
        Self::Install(error)
    }
}
