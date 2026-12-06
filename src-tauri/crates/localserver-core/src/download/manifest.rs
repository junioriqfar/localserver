use std::collections::HashSet;
use std::fmt;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::validate_relative_path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ComponentKind {
    Php,
    Nginx,
    Apache,
    Mysql,
    Postgres,
    Adminer,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StackComponent {
    pub kind: ComponentKind,
    pub version: String,
    pub url: String,
    pub sha256: String,
    pub size: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub archive_root: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StackManifest {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    pub components: Vec<StackComponent>,
}

impl StackManifest {
    pub fn from_json(input: &str) -> Result<Self, ManifestError> {
        let manifest: Self = serde_json::from_str(input)?;
        manifest.validate()?;
        Ok(manifest)
    }

    pub fn validate(&self) -> Result<(), ManifestError> {
        if self.schema_version != 1 {
            return Err(ManifestError::UnsupportedSchemaVersion(self.schema_version));
        }

        if self.components.is_empty() {
            return Err(ManifestError::Empty);
        }

        let mut seen = HashSet::new();
        for (index, component) in self.components.iter().enumerate() {
            if component.version.trim().is_empty() {
                return Err(ManifestError::EmptyField {
                    component: index,
                    field: "version",
                });
            }

            if !component.url.starts_with("http://") && !component.url.starts_with("https://") {
                return Err(ManifestError::InvalidUrl {
                    component: index,
                    url: component.url.clone(),
                });
            }

            if !is_sha256_hex(&component.sha256) {
                return Err(ManifestError::InvalidSha256 { component: index });
            }

            if component.size == 0 {
                return Err(ManifestError::InvalidSize { component: index });
            }

            if let Some(root) = &component.archive_root {
                validate_relative_path(Path::new(root)).map_err(|error| {
                    ManifestError::InvalidArchiveRoot {
                        component: index,
                        reason: error.to_string(),
                    }
                })?;
            }

            if !seen.insert((component.kind, component.version.clone())) {
                return Err(ManifestError::DuplicateComponent {
                    kind: component.kind,
                    version: component.version.clone(),
                });
            }
        }

        Ok(())
    }
}

fn default_schema_version() -> u32 {
    1
}

fn is_sha256_hex(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

#[derive(Debug)]
pub enum ManifestError {
    Json(serde_json::Error),
    UnsupportedSchemaVersion(u32),
    Empty,
    EmptyField {
        component: usize,
        field: &'static str,
    },
    InvalidUrl {
        component: usize,
        url: String,
    },
    InvalidSha256 {
        component: usize,
    },
    InvalidSize {
        component: usize,
    },
    InvalidArchiveRoot {
        component: usize,
        reason: String,
    },
    DuplicateComponent {
        kind: ComponentKind,
        version: String,
    },
}

impl fmt::Display for ManifestError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(error) => write!(formatter, "invalid manifest json: {error}"),
            Self::UnsupportedSchemaVersion(version) => {
                write!(formatter, "unsupported manifest schema version: {version}")
            }
            Self::Empty => write!(formatter, "manifest has no components"),
            Self::EmptyField { component, field } => {
                write!(formatter, "component {component} has an empty {field}")
            }
            Self::InvalidUrl { component, url } => {
                write!(formatter, "component {component} has an invalid url: {url}")
            }
            Self::InvalidSha256 { component } => {
                write!(
                    formatter,
                    "component {component} has an invalid sha256 digest"
                )
            }
            Self::InvalidSize { component } => {
                write!(formatter, "component {component} has an invalid size")
            }
            Self::InvalidArchiveRoot { component, reason } => {
                write!(
                    formatter,
                    "component {component} has an invalid archive root: {reason}"
                )
            }
            Self::DuplicateComponent { kind, version } => {
                write!(formatter, "duplicate component {kind:?} {version}")
            }
        }
    }
}

impl std::error::Error for ManifestError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Json(error) => Some(error),
            _ => None,
        }
    }
}

impl From<serde_json::Error> for ManifestError {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PHP_SHA256: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    const ADMINER_SHA256: &str = "cb8379ac2098aa165029e3938a51da0bcecfc008fd6795f401178647f96c5b34";

    fn valid_json() -> String {
        format!(
            r#"{{
                "schemaVersion": 1,
                "components": [
                    {{
                        "kind": "php",
                        "version": "8.4.28",
                        "url": "https://example.test/php-8.4.28.zip",
                        "sha256": "{PHP_SHA256}",
                        "size": 1234,
                        "archiveRoot": "php-8.4.28"
                    }},
                    {{
                        "kind": "adminer",
                        "version": "5.4.1",
                        "url": "https://example.test/adminer-5.4.1.php",
                        "sha256": "{ADMINER_SHA256}",
                        "size": 500
                    }}
                ]
            }}"#
        )
    }

    #[test]
    fn parses_and_validates_manifest() {
        let manifest = StackManifest::from_json(&valid_json()).unwrap();
        assert_eq!(manifest.schema_version, 1);
        assert_eq!(manifest.components.len(), 2);
        assert_eq!(manifest.components[0].kind, ComponentKind::Php);
        assert_eq!(
            manifest.components[0].archive_root.as_deref(),
            Some("php-8.4.28")
        );
        assert_eq!(manifest.components[1].kind, ComponentKind::Adminer);
        assert!(manifest.components[1].archive_root.is_none());
    }

    #[test]
    fn serializes_with_camel_case_keys() {
        let manifest = StackManifest::from_json(&valid_json()).unwrap();
        let json = serde_json::to_string(&manifest).unwrap();
        assert!(json.contains("\"schemaVersion\":1"));
        assert!(json.contains("\"archiveRoot\":\"php-8.4.28\""));
    }

    #[test]
    fn rejects_archive_root_traversal() {
        let json = valid_json().replace("php-8.4.28", "../escape");
        assert!(matches!(
            StackManifest::from_json(&json),
            Err(ManifestError::InvalidArchiveRoot { .. })
        ));
    }

    #[test]
    fn rejects_invalid_digest() {
        let json = valid_json().replace(PHP_SHA256, "not-a-digest");
        assert!(matches!(
            StackManifest::from_json(&json),
            Err(ManifestError::InvalidSha256 { .. })
        ));
    }

    #[test]
    fn rejects_duplicate_components() {
        let json = valid_json()
            .replace("\"adminer\"", "\"php\"")
            .replace("5.4.1", "8.4.28");
        assert!(matches!(
            StackManifest::from_json(&json),
            Err(ManifestError::DuplicateComponent { .. })
        ));
    }
}
