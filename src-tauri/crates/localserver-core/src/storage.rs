use std::fs;
use std::path::{Path, PathBuf};

pub fn portable_root() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(|parent| parent.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn data_dir() -> PathBuf {
    portable_root().join("data")
}

pub fn www_dir() -> PathBuf {
    portable_root().join("www")
}

pub fn stack_dir() -> PathBuf {
    portable_root().join("stack")
}

pub fn ensure_layout() -> Result<(), String> {
    let root = portable_root();
    let directories = [
        data_dir(),
        www_dir(),
        stack_dir(),
        root.join("logs"),
        root.join("certs"),
    ];

    for directory in directories {
        fs::create_dir_all(directory).map_err(|error| error.to_string())?;
    }

    Ok(())
}

pub fn load_json<T: serde::de::DeserializeOwned>(path: &Path) -> Option<T> {
    let contents = fs::read_to_string(path).ok()?;
    serde_json::from_str(&contents).ok()
}

pub fn save_json<T: serde::Serialize>(path: &Path, value: &T) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let contents = serde_json::to_string_pretty(value).map_err(|error| error.to_string())?;
    fs::write(path, contents).map_err(|error| error.to_string())
}
