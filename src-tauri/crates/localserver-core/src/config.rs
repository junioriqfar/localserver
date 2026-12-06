use serde::{Deserialize, Serialize};

pub const PHP_VERSIONS: [&str; 3] = ["8.2", "8.3", "8.4"];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    pub tld: String,
    pub http_port: u16,
    pub https_port: u16,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            tld: "test".to_string(),
            http_port: 80,
            https_port: 443,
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
    }

    #[test]
    fn config_serializes_with_camel_case_keys() {
        let json = serde_json::to_string(&AppConfig::default()).unwrap();
        assert!(json.contains("\"httpPort\":80"));
        assert!(json.contains("\"httpsPort\":443"));
    }

    #[test]
    fn supported_php_versions_are_stable_minors() {
        assert_eq!(PHP_VERSIONS, ["8.2", "8.3", "8.4"]);
    }
}
