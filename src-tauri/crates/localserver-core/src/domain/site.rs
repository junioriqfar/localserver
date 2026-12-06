use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Site {
    pub id: String,
    pub name: String,
    pub domain: String,
    pub path: String,
    pub php_version: String,
    pub web_server: WebServer,
    pub ssl: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum WebServer {
    Nginx,
    Apache,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewSiteInput {
    pub name: String,
    pub php_version: String,
    pub web_server: WebServer,
}

pub fn normalize_site_name(input: &str) -> Result<String, String> {
    let trimmed = input.trim().to_ascii_lowercase();
    if trimmed.is_empty() {
        return Err("site name is required".to_string());
    }

    let name = trimmed.strip_suffix(".test").unwrap_or(trimmed.as_str());
    if is_valid_site_name(name) {
        Ok(name.to_string())
    } else {
        Err("site name is invalid".to_string())
    }
}

pub fn is_valid_site_name(name: &str) -> bool {
    if name.is_empty() || name.len() > 63 {
        return false;
    }

    let mut last = '\0';
    for (index, character) in name.chars().enumerate() {
        let allowed = character.is_ascii_lowercase()
            || character.is_ascii_digit()
            || character == '-'
            || character == '_';

        if !allowed {
            return false;
        }

        if index == 0 && !(character.is_ascii_lowercase() || character.is_ascii_digit()) {
            return false;
        }

        last = character;
    }

    last != '-' && last != '_'
}

pub fn site_domain(name: &str, tld: &str) -> String {
    format!("{name}.{tld}")
}

pub fn scan_wwwroot(www_dir: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(www_dir) else {
        return Vec::new();
    };

    let mut names: Vec<String> = entries
        .filter_map(|entry| entry.ok())
        .filter(|entry| {
            entry
                .file_type()
                .map(|file_type| file_type.is_dir())
                .unwrap_or(false)
        })
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| is_valid_site_name(name))
        .collect();

    names.sort();
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_case_and_suffix() {
        assert_eq!(
            normalize_site_name("  MyProject.Test ").unwrap(),
            "myproject"
        );
    }

    #[test]
    fn keeps_inner_dashes_and_underscores() {
        assert_eq!(normalize_site_name("my_project-2").unwrap(), "my_project-2");
    }

    #[test]
    fn rejects_invalid_characters() {
        assert!(normalize_site_name("bad name!").is_err());
        assert!(normalize_site_name("nm").is_ok());
    }

    #[test]
    fn rejects_invalid_edges() {
        assert!(normalize_site_name("-leading").is_err());
        assert!(normalize_site_name("trailing-").is_err());
        assert!(normalize_site_name("trailing_").is_err());
        assert!(normalize_site_name("").is_err());
    }

    #[test]
    fn enforces_maximum_length() {
        assert!(is_valid_site_name(&"a".repeat(63)));
        assert!(!is_valid_site_name(&"a".repeat(64)));
    }

    #[test]
    fn builds_site_domain() {
        assert_eq!(site_domain("my-app", "test"), "my-app.test");
        assert_eq!(site_domain("my-app", "localhost"), "my-app.localhost");
    }

    #[test]
    fn scans_valid_top_level_www_folders_sorted() {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(root.path().join("beta")).unwrap();
        std::fs::create_dir_all(root.path().join("alpha")).unwrap();
        std::fs::create_dir_all(root.path().join("Bad Name")).unwrap();
        std::fs::create_dir_all(root.path().join("-invalid")).unwrap();
        std::fs::write(root.path().join("file.txt"), b"x").unwrap();

        assert_eq!(scan_wwwroot(root.path()), vec!["alpha", "beta"]);
        assert!(scan_wwwroot(&root.path().join("missing")).is_empty());
    }
}
