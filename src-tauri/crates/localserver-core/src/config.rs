use serde::{Deserialize, Serialize};

pub const PHP_VERSIONS: [&str; 3] = ["8.2", "8.3", "8.4"];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    pub tld: String,
    pub http_port: u16,
    pub https_port: u16,
    #[serde(default = "default_mysql_port")]
    pub mysql_port: u16,
    #[serde(default = "default_postgres_port")]
    pub postgres_port: u16,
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
            http_port: 80,
            https_port: 443,
            mysql_port: default_mysql_port(),
            postgres_port: default_postgres_port(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_matches_expected_ports() {
        let config = AppConfig::default();
        assert_eq!(config.tld, "test");
        assert_eq!(config.http_port, 80);
        assert_eq!(config.https_port, 443);
        assert_eq!(config.mysql_port, 3306);
        assert_eq!(config.postgres_port, 5432);
    }

    #[test]
    fn config_serializes_with_camel_case_keys() {
        let json = serde_json::to_string(&AppConfig::default()).unwrap();
        assert!(json.contains("\"httpPort\":80"));
        assert!(json.contains("\"httpsPort\":443"));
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
    fn supported_php_versions_are_stable_minors() {
        assert_eq!(PHP_VERSIONS, ["8.2", "8.3", "8.4"]);
    }
}
