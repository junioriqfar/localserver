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

impl ComponentKind {
    pub fn slug(self) -> &'static str {
        match self {
            Self::Php => "php",
            Self::Nginx => "nginx",
            Self::Apache => "apache",
            Self::Mysql => "mysql",
            Self::Postgres => "postgres",
            Self::Adminer => "adminer",
        }
    }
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_file: Option<String>,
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

            if let Some(target_file) = &component.target_file {
                validate_relative_path(Path::new(target_file)).map_err(|error| {
                    ManifestError::InvalidTargetFile {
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

pub fn embed_manifest() -> &'static str {
    include_str!("../../assets/stack-manifest.json")
}

pub fn embedded_manifest() -> Result<StackManifest, ManifestError> {
    StackManifest::from_json(embed_manifest())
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
    InvalidTargetFile {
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
            Self::InvalidTargetFile { component, reason } => {
                write!(
                    formatter,
                    "component {component} has an invalid target file: {reason}"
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
                        "size": 500,
                        "targetFile": "adminer.php"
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
        assert_eq!(
            manifest.components[1].target_file.as_deref(),
            Some("adminer.php")
        );
    }

    #[test]
    fn serializes_with_camel_case_keys() {
        let manifest = StackManifest::from_json(&valid_json()).unwrap();
        let json = serde_json::to_string(&manifest).unwrap();
        assert!(json.contains("\"schemaVersion\":1"));
        assert!(json.contains("\"archiveRoot\":\"php-8.4.28\""));
        assert!(json.contains("\"targetFile\":\"adminer.php\""));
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
    fn rejects_target_file_traversal() {
        let json = valid_json().replace("\"adminer.php\"", "\"../escape.php\"");
        assert!(matches!(
            StackManifest::from_json(&json),
            Err(ManifestError::InvalidTargetFile { .. })
        ));
    }

    #[test]
    fn embedded_manifest_contains_releases() {
        let manifest = embedded_manifest().unwrap();
        let adminer = manifest
            .components
            .iter()
            .find(|component| component.kind == ComponentKind::Adminer)
            .expect("adminer component is embedded");

        assert_eq!(adminer.version, "6.3.2");
        assert_eq!(
            adminer.url,
            "https://github.com/vrana/adminer/releases/download/v6.3.2/adminer-6.3.2.php"
        );
        assert_eq!(
            adminer.sha256,
            "ce483970a327d069b1e07e979b1e5fe201f5ba831a6f133b16edb8e404fc8ee3"
        );
        assert_eq!(adminer.size, 588974);
        assert_eq!(adminer.target_file.as_deref(), Some("adminer.php"));

        let nginx = manifest
            .components
            .iter()
            .find(|component| component.kind == ComponentKind::Nginx)
            .expect("nginx component is embedded");
        assert_eq!(nginx.version, "1.30.8");
        assert_eq!(nginx.url, "https://nginx.org/download/nginx-1.30.8.zip");
        assert_eq!(
            nginx.sha256,
            "ccd0c03ff665d4534e6595e455624ededc9eeb11a81a6a128920fcc928be1151"
        );
        assert_eq!(nginx.size, 2775867);
        assert_eq!(nginx.archive_root.as_deref(), Some("nginx-1.30.8"));

        let apache = manifest
            .components
            .iter()
            .find(|component| component.kind == ComponentKind::Apache)
            .expect("apache component is embedded");
        assert_eq!(apache.version, "2.4.71");
        assert_eq!(
            apache.url,
            "https://www.apachelounge.com/download/VS18/binaries/httpd-2.4.71-261112-Win64-VS18.zip"
        );
        assert_eq!(
            apache.sha256,
            "44961a929dff16b767b3adbcea55760a942a00239b2891dc55806be34029e1fc"
        );
        assert_eq!(apache.size, 14518924);
        assert_eq!(apache.archive_root.as_deref(), Some("Apache24"));

        let mysql = manifest
            .components
            .iter()
            .find(|component| component.kind == ComponentKind::Mysql)
            .expect("mysql component is embedded");
        assert_eq!(mysql.version, "8.4.13.1");
        assert_eq!(
            mysql.url,
            "https://cdn.mysql.com/Downloads/MySQL-8.4/mysql-8.4.13.1-winx64.zip"
        );
        assert_eq!(
            mysql.sha256,
            "b96b13299bd0e74deaf543ae77d7aea5dac57bfae24ae30902d8899912a43382"
        );
        assert_eq!(mysql.size, 281355352);
        assert_eq!(mysql.archive_root.as_deref(), Some("mysql-8.4.13.1-winx64"));

        let postgres = manifest
            .components
            .iter()
            .find(|component| component.kind == ComponentKind::Postgres)
            .expect("postgres component is embedded");
        assert_eq!(postgres.version, "18.7");
        assert_eq!(
            postgres.url,
            "https://get.enterprisedb.com/postgresql/postgresql-18.7-3-windows-x64-binaries.zip"
        );
        assert_eq!(
            postgres.sha256,
            "94467cc84fef454fd38706fe22596065bf3deab6e45e3514e8aeae5111db6523"
        );
        assert_eq!(postgres.size, 389502595);
        assert_eq!(postgres.archive_root.as_deref(), Some("pgsql"));

        let expected_php = [
            (
                "8.4.28",
                35384096,
                "c1f9280588b7b6ad7b518969022f0b0175f106fab9d0639ad0e4ce7cd47ac1ed",
                "vs17",
            ),
            (
                "8.3.37",
                34185054,
                "38808a798485e1c0938dfcce7e942131415fc6c7834f83a5a85a4c4edb5539d6",
                "vs16",
            ),
            (
                "8.2.36",
                33785611,
                "0b541b7e9db3c55b9324f3f1f30f084a340657d1b57ca4f7a3acaca6b2e8a799",
                "vs16",
            ),
        ];

        for (version, size, sha256, toolset) in expected_php {
            let component = manifest
                .components
                .iter()
                .find(|component| {
                    component.kind == ComponentKind::Php && component.version == version
                })
                .unwrap_or_else(|| panic!("PHP {version} is embedded"));

            assert_eq!(component.size, size);
            assert_eq!(component.sha256, sha256);
            assert!(
                component
                    .url
                    .ends_with(&format!("php-{version}-nts-Win32-{toolset}-x64.zip"))
            );
            assert!(component.archive_root.is_none());
            assert!(component.target_file.is_none());
        }

        assert_eq!(
            manifest
                .components
                .iter()
                .filter(|component| component.kind == ComponentKind::Php)
                .count(),
            3
        );
        assert_eq!(manifest.components.len(), 8);
        assert!(embed_manifest().contains("\"schemaVersion\": 1"));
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
