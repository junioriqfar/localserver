use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub enum InstallError {
    Io(io::Error),
    StagingMissing(PathBuf),
    DestinationExists(PathBuf),
}

impl fmt::Display for InstallError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "io error: {error}"),
            Self::StagingMissing(path) => {
                write!(
                    formatter,
                    "staging directory does not exist: {}",
                    path.display()
                )
            }
            Self::DestinationExists(path) => {
                write!(formatter, "destination already exists: {}", path.display())
            }
        }
    }
}

impl std::error::Error for InstallError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            _ => None,
        }
    }
}

impl From<io::Error> for InstallError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

pub fn install_staged(staging: &Path, destination: &Path) -> Result<(), InstallError> {
    if !staging.is_dir() {
        return Err(InstallError::StagingMissing(staging.to_path_buf()));
    }

    if destination.exists() {
        return Err(InstallError::DestinationExists(destination.to_path_buf()));
    }

    if let Some(parent) = destination
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        fs::create_dir_all(parent)?;
    }

    fs::rename(staging, destination)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installs_staged_directory_with_rename() {
        let root = tempfile::tempdir().unwrap();
        let staging = root.path().join("staging").join("php-8.4.28");
        let destination = root.path().join("stack").join("php").join("8.4.28");
        fs::create_dir_all(staging.join("bin")).unwrap();
        fs::write(staging.join("bin").join("php.exe"), b"binary").unwrap();

        install_staged(&staging, &destination).unwrap();

        assert!(!staging.exists());
        assert_eq!(
            fs::read(destination.join("bin").join("php.exe")).unwrap(),
            b"binary"
        );
    }

    #[test]
    fn refuses_to_replace_existing_destination() {
        let root = tempfile::tempdir().unwrap();
        let staging = root.path().join("staging");
        let destination = root.path().join("final");
        fs::create_dir_all(&staging).unwrap();
        fs::create_dir_all(&destination).unwrap();

        assert!(matches!(
            install_staged(&staging, &destination),
            Err(InstallError::DestinationExists(_))
        ));
        assert!(staging.exists());
    }

    #[test]
    fn refuses_missing_staging_directory() {
        let root = tempfile::tempdir().unwrap();
        let staging = root.path().join("missing");
        let destination = root.path().join("final");

        assert!(matches!(
            install_staged(&staging, &destination),
            Err(InstallError::StagingMissing(_))
        ));
        assert!(!destination.exists());
    }
}
