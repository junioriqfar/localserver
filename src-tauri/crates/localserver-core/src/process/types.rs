use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProcessStatus {
    #[default]
    Stopped,
    Starting,
    Running,
    Stopping,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandSpec {
    pub executable: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub env: Vec<(String, String)>,
}

impl CommandSpec {
    pub fn new(executable: impl Into<String>) -> Self {
        Self {
            executable: executable.into(),
            args: Vec::new(),
            env: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceProcessSpec {
    pub executable: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub working_dir: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub log_path: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub graceful_stop: Option<CommandSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub health_check: Option<CommandSpec>,
}

impl ServiceProcessSpec {
    pub fn new(executable: impl Into<String>) -> Self {
        Self {
            executable: executable.into(),
            args: Vec::new(),
            working_dir: None,
            log_path: None,
            graceful_stop: None,
            health_check: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessState {
    pub status: ProcessStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pid: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_error: Option<String>,
}

impl Default for ProcessState {
    fn default() -> Self {
        Self {
            status: ProcessStatus::Stopped,
            pid: None,
            last_error: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProcessExit {
    pub success: bool,
    pub code: Option<i32>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_status_and_process_spec() {
        let spec = ServiceProcessSpec {
            executable: "php-cgi.exe".to_string(),
            args: vec!["-b".to_string(), "127.0.0.1:9001".to_string()],
            working_dir: Some(PathBuf::from("stack/php")),
            log_path: Some(PathBuf::from("data/logs/php.log")),
            graceful_stop: Some(CommandSpec::new("php-cgi.exe")),
            health_check: None,
        };
        let json = serde_json::to_string(&spec).unwrap();
        assert!(json.contains("\"workingDir\":\"stack/php\""));
        assert!(json.contains("\"logPath\":\"data/logs/php.log\""));
        assert!(json.contains("\"gracefulStop\":{\"executable\":\"php-cgi.exe\",\"args\":[]}"));
        assert!(!json.contains("healthCheck"));

        assert_eq!(
            serde_json::to_string(&ProcessStatus::Stopping).unwrap(),
            "\"stopping\""
        );
    }

    #[test]
    fn command_spec_env_serializes_only_when_set() {
        let empty = CommandSpec::new("mysqladmin.exe");
        let json = serde_json::to_string(&empty).unwrap();
        assert!(!json.contains("env"));

        let mut command = CommandSpec::new("mysqladmin.exe");
        command.env = vec![("MYSQL_PWD".to_string(), "secret".to_string())];
        let json = serde_json::to_string(&command).unwrap();
        assert!(json.contains("\"env\":[[\"MYSQL_PWD\",\"secret\"]]"));
    }
}
