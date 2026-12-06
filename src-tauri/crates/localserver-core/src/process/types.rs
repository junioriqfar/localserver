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
}

impl CommandSpec {
    pub fn new(executable: impl Into<String>) -> Self {
        Self {
            executable: executable.into(),
            args: Vec::new(),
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
            graceful_stop: Some(CommandSpec::new("php-cgi.exe")),
            health_check: None,
        };
        let json = serde_json::to_string(&spec).unwrap();
        assert!(json.contains("\"workingDir\":\"stack/php\""));
        assert!(json.contains("\"gracefulStop\":{\"executable\":\"php-cgi.exe\",\"args\":[]}"));
        assert!(!json.contains("healthCheck"));

        assert_eq!(
            serde_json::to_string(&ProcessStatus::Stopping).unwrap(),
            "\"stopping\""
        );
    }
}
