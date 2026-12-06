use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::storage;

pub const PHP_VERSIONS: [&str; 3] = ["8.2", "8.3", "8.4"];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    pub tld: String,
    pub http_port: u16,
    pub https_port: u16,
    #[serde(default = "default_apache_port")]
    pub apache_port: u16,
    #[serde(default = "default_mysql_port")]
    pub mysql_port: u16,
    #[serde(default = "default_postgres_port")]
    pub postgres_port: u16,
}

pub fn default_apache_port() -> u16 {
    8081
}

pub fn default_mysql_port() -> u16 {
    3306
}

pub fn default_postgres_port() -> u16 {
    5432
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            tld: "test".to_string(),
            http_port: 8080,
            https_port: 8443,
            apache_port: default_apache_port(),
            mysql_port: default_mysql_port(),
            postgres_port: default_postgres_port(),
        }
    }
}

impl AppConfig {
    pub fn migrate_legacy_ports(&mut self) -> bool {
        if self.http_port == 80 && self.https_port == 443 {
            self.http_port = 8080;
            self.https_port = 8443;
            self.apache_port = default_apache_port();
            true
        } else {
            false
        }
    }
}

pub fn load_config(data_root: &Path) -> AppConfig {
    let path = data_root.join("config.json");
    let mut config: AppConfig = storage::load_json(&path).unwrap_or_default();

    if config.migrate_legacy_ports() {
        let _ = storage::save_json(&path, &config);
    }

    config
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_matches_expected_ports() {
        let config = AppConfig::default();
        assert_eq!(config.tld, "test");
        assert_eq!(config.http_port, 8080);
        assert_eq!(config.https_port, 8443);
        assert_eq!(config.apache_port, 8081);
        assert_eq!(config.mysql_port, 3306);
        assert_eq!(config.postgres_port, 5432);
    }

    #[test]
    fn config_serializes_with_camel_case_keys() {
        let json = serde_json::to_string(&AppConfig::default()).unwrap();
        assert!(json.contains("\"httpPort\":8080"));
        assert!(json.contains("\"httpsPort\":8443"));
        assert!(json.contains("\"apachePort\":8081"));
        assert!(json.contains("\"mysqlPort\":3306"));
        assert!(json.contains("\"postgresPort\":5432"));
    }

    #[test]
    fn legacy_config_without_database_ports_keeps_defaults() {
        let json = r#"{"tld":"localhost","httpPort":8080,"httpsPort":8443}"#;
        let config: AppConfig = serde_json::from_str(json).unwrap();
        assert_eq!(config.tld, "localhost");
        assert_eq!(config.http_port, 8080);
        assert_eq!(config.https_port, 8443);
        assert_eq!(config.apache_port, 8081);
        assert_eq!(config.mysql_port, 3306);
        assert_eq!(config.postgres_port, 5432);
    }

    #[test]
    fn database_ports_round_trip() {
        let config = AppConfig {
            mysql_port: 3307,
            postgres_port: 5433,
            ..AppConfig::default()
        };
        let json = serde_json::to_string(&config).unwrap();
        let loaded: AppConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(loaded, config);
    }

    #[test]
    fn legacy_low_ports_migrate_to_high_ports() {
        let mut config = AppConfig {
            http_port: 80,
            https_port: 443,
            ..AppConfig::default()
        };

        assert!(config.migrate_legacy_ports());
        assert_eq!(config.http_port, 8080);
        assert_eq!(config.https_port, 8443);
        assert_eq!(config.apache_port, 8081);
    }

    #[test]
    fn modern_ports_are_not_migrated() {
        let mut config = AppConfig::default();
        assert!(!config.migrate_legacy_ports());
        assert_eq!(config.http_port, 8080);
        assert_eq!(config.https_port, 8443);
        assert_eq!(config.apache_port, 8081);
    }

    #[test]
    fn load_config_migrates_and_saves_legacy_ports() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("config.json");
        std::fs::write(
            &path,
            r#"{"tld":"test","httpPort":80,"httpsPort":443,"mysqlPort":3306,"postgresPort":5432}"#,
        )
        .unwrap();

        let config = load_config(root.path());
        assert_eq!(config.http_port, 8080);
        assert_eq!(config.https_port, 8443);
        assert_eq!(config.apache_port, 8081);

        let saved: AppConfig = storage::load_json(&path).unwrap();
        assert_eq!(saved, config);
        let raw = std::fs::read_to_string(&path).unwrap();
        assert!(raw.contains("\"httpPort\": 8080"));
        assert!(raw.contains("\"httpsPort\": 8443"));
        assert!(raw.contains("\"apachePort\": 8081"));
    }

    #[test]
    fn load_config_without_file_uses_high_port_defaults() {
        let root = tempfile::tempdir().unwrap();
        let config = load_config(root.path());
        assert_eq!(config, AppConfig::default());
        assert!(!root.path().join("config.json").exists());
    }

    #[test]
    fn supported_php_versions_are_stable_minors() {
        assert_eq!(PHP_VERSIONS, ["8.2", "8.3", "8.4"]);
    }
}
