use std::fmt;
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathError {
    Empty,
    Absolute,
    ParentTraversal,
    UnsupportedComponent,
}

impl fmt::Display for PathError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(formatter, "path is empty"),
            Self::Absolute => write!(formatter, "absolute paths are not allowed"),
            Self::ParentTraversal => write!(formatter, "parent directory traversal is not allowed"),
            Self::UnsupportedComponent => write!(formatter, "unsupported path component"),
        }
    }
}

impl std::error::Error for PathError {}

pub fn validate_relative_path(path: &Path) -> Result<(), PathError> {
    if path.as_os_str().is_empty() {
        return Err(PathError::Empty);
    }

    if path.is_absolute() {
        return Err(PathError::Absolute);
    }

    let mut has_normal = false;
    for component in path.components() {
        match component {
            Component::Normal(_) => has_normal = true,
            Component::ParentDir => return Err(PathError::ParentTraversal),
            Component::RootDir => return Err(PathError::Absolute),
            Component::Prefix(_) | Component::CurDir => {
                return Err(PathError::UnsupportedComponent);
            }
        }
    }

    if has_normal {
        Ok(())
    } else {
        Err(PathError::Empty)
    }
}

pub fn safe_join(root: &Path, relative: &Path) -> Result<PathBuf, PathError> {
    validate_relative_path(relative)?;
    Ok(root.join(relative))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joins_safe_relative_paths() {
        let root = Path::new("stack");
        assert_eq!(
            safe_join(root, Path::new("php/bin/php.exe")).unwrap(),
            PathBuf::from("stack").join("php/bin/php.exe")
        );
    }

    #[test]
    fn rejects_parent_traversal() {
        assert_eq!(
            safe_join(Path::new("stack"), Path::new("../escape")).unwrap_err(),
            PathError::ParentTraversal
        );
        assert_eq!(
            safe_join(Path::new("stack"), Path::new("php/../../escape")).unwrap_err(),
            PathError::ParentTraversal
        );
    }

    #[test]
    fn rejects_empty_paths() {
        assert_eq!(
            safe_join(Path::new("stack"), Path::new("")).unwrap_err(),
            PathError::Empty
        );
    }

    #[cfg(windows)]
    #[test]
    fn rejects_absolute_and_prefixed_paths() {
        assert_eq!(
            safe_join(Path::new("stack"), Path::new(r"C:\Windows")).unwrap_err(),
            PathError::Absolute
        );
        assert_eq!(
            safe_join(Path::new("stack"), Path::new(r"\server\share")).unwrap_err(),
            PathError::Absolute
        );
        assert_eq!(
            safe_join(Path::new("stack"), Path::new(r"C:relative")).unwrap_err(),
            PathError::UnsupportedComponent
        );
    }

    #[cfg(not(windows))]
    #[test]
    fn rejects_absolute_paths() {
        assert_eq!(
            safe_join(Path::new("stack"), Path::new("/etc/passwd")).unwrap_err(),
            PathError::Absolute
        );
    }
}
