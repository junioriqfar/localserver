use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::{Deserialize, Serialize};

pub const BEGIN_MARKER: &str = "# Localserver begin";
pub const END_MARKER: &str = "# Localserver end";
pub const REQUEST_FILE: &str = "hosts-sync-request.json";
pub const RESULT_FILE: &str = "hosts-sync-result.json";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostsSyncRequest {
    pub domains: Vec<String>,
    #[serde(default)]
    pub token: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostsSyncResult {
    pub ok: bool,
    pub count: usize,
    pub message: String,
}

pub fn hosts_path() -> PathBuf {
    PathBuf::from(r"C:\Windows\System32\drivers\etc\hosts")
}

pub fn request_path(data_root: &Path) -> PathBuf {
    data_root.join(REQUEST_FILE)
}

pub fn result_path(data_root: &Path) -> PathBuf {
    data_root.join(RESULT_FILE)
}

pub fn validate_test_domain(domain: &str) -> Result<(), String> {
    if domain.is_empty() {
        return Err("domain is required".to_string());
    }

    if domain.len() > 253 {
        return Err(format!("domain {domain} is too long"));
    }

    if domain.strip_suffix(".test").is_none() {
        return Err(format!("domain {domain} must end with .test"));
    }

    for label in domain.split('.') {
        if label.is_empty() || label.len() > 63 {
            return Err(format!("domain {domain} has an invalid label"));
        }

        let bytes = label.as_bytes();
        let allowed = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_';
        if !bytes.iter().all(|byte| allowed(*byte)) {
            return Err(format!("domain {domain} has an invalid label"));
        }

        let first = bytes[0];
        let last = bytes[bytes.len() - 1];
        if !first.is_ascii_alphanumeric() || !last.is_ascii_alphanumeric() {
            return Err(format!("domain {domain} has an invalid label"));
        }
    }

    Ok(())
}

pub fn normalize_domains(domains: &[String]) -> Result<Vec<String>, String> {
    let mut normalized = Vec::with_capacity(domains.len());

    for domain in domains {
        let domain = domain.trim().to_ascii_lowercase();
        validate_test_domain(&domain)?;
        normalized.push(domain);
    }

    normalized.sort();
    normalized.dedup();
    Ok(normalized)
}

pub fn hosts_block(domains: &[String]) -> String {
    let mut normalized: Vec<String> = domains
        .iter()
        .map(|domain| domain.trim().to_ascii_lowercase())
        .filter(|domain| !domain.is_empty())
        .collect();
    normalized.sort();
    normalized.dedup();

    let mut block = format!("{BEGIN_MARKER}\n");
    for domain in normalized {
        block.push_str(&format!("127.0.0.1 {domain}\n"));
    }
    block.push_str(END_MARKER);
    block.push('\n');
    block
}

pub fn hosts_is_synced(hosts_path: &Path, domains: &[String]) -> bool {
    let Ok(domains) = normalize_domains(domains) else {
        return false;
    };
    let Ok(contents) = fs::read_to_string(hosts_path) else {
        return false;
    };

    let Some(block) = extract_block(&contents) else {
        return false;
    };

    block.trim() == hosts_block(&domains).trim()
}

pub fn sync_hosts(hosts_path: &Path, domains: &[String]) -> Result<HostsSyncResult, String> {
    let domains = normalize_domains(domains)?;
    let existing = fs::read_to_string(hosts_path).unwrap_or_default();

    let backup = hosts_path.with_file_name("hosts.localserver.bak");
    let _ = fs::copy(hosts_path, &backup);

    let mut contents = remove_block(&existing);
    if !contents.is_empty() && !contents.ends_with('\n') {
        contents.push('\n');
    }
    contents.push_str(&hosts_block(&domains));

    fs::write(hosts_path, &contents)
        .map_err(|error| format!("failed to write {}: {error}", hosts_path.display()))?;

    flush_dns();

    Ok(HostsSyncResult {
        ok: true,
        count: domains.len(),
        message: format!(
            "Updated the hosts file with {} Localserver domain(s).",
            domains.len()
        ),
    })
}

fn remove_block(contents: &str) -> String {
    let mut output = String::new();
    let mut in_block = false;

    for segment in contents.split_inclusive('\n') {
        let trimmed = segment.trim_end_matches(['\r', '\n']).trim();

        if !in_block {
            if trimmed == BEGIN_MARKER {
                in_block = true;
                continue;
            }
            output.push_str(segment);
        } else if trimmed == END_MARKER {
            in_block = false;
        }
    }

    output
}

fn extract_block(contents: &str) -> Option<String> {
    let mut block = String::new();
    let mut in_block = false;

    for segment in contents.split_inclusive('\n') {
        let trimmed = segment.trim_end_matches(['\r', '\n']).trim();

        if !in_block {
            if trimmed == BEGIN_MARKER {
                in_block = true;
                block.push_str(segment);
            }
            continue;
        }

        block.push_str(segment);
        if trimmed == END_MARKER {
            return Some(block);
        }
    }

    None
}

fn flush_dns() {
    let _ = Command::new("ipconfig")
        .arg("/flushdns")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn domains(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    #[test]
    fn block_lists_domains_sorted_and_deduped() {
        let block = hosts_block(&domains(&["b.test", "a.test", "b.test"]));
        assert!(block.starts_with("# Localserver begin\n"));
        assert!(block.contains("127.0.0.1 a.test\n127.0.0.1 b.test\n"));
        assert!(block.trim_end().ends_with("# Localserver end"));
    }

    #[test]
    fn validates_test_domains() {
        for domain in ["app.test", "my-app.test", "sub.app.test", "a_b.test"] {
            assert!(validate_test_domain(domain).is_ok(), "{domain}");
        }

        for domain in [
            "",
            "app.local",
            "app",
            ".test",
            "app..test",
            "-app.test",
            "app-.test",
            "app test.test",
            "app.test\n127.0.0.1 evil.test",
        ] {
            assert!(validate_test_domain(domain).is_err(), "{domain}");
        }
    }

    #[test]
    fn syncs_temp_hosts_preserves_unrelated_content_and_replaces_block() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("hosts");
        fs::write(
            &path,
            "127.0.0.1 localhost\n# Localserver begin\n127.0.0.1 old.test\n# Localserver end\n10.0.0.1 example.test\n",
        )
        .unwrap();

        let result = sync_hosts(&path, &domains(&["b.test", "a.test", "a.test"])).unwrap();
        assert!(result.ok);
        assert_eq!(result.count, 2);

        let contents = fs::read_to_string(&path).unwrap();
        assert!(contents.contains("127.0.0.1 localhost"));
        assert!(contents.contains("10.0.0.1 example.test"));
        assert!(!contents.contains("old.test"));
        assert!(contents.contains("127.0.0.1 a.test\n127.0.0.1 b.test"));
        assert_eq!(contents.matches(BEGIN_MARKER).count(), 1);
        assert_eq!(contents.matches(END_MARKER).count(), 1);

        let backup = fs::read_to_string(root.path().join("hosts.localserver.bak")).unwrap();
        assert!(backup.contains("old.test"));

        assert!(hosts_is_synced(&path, &domains(&["a.test", "b.test"])));
        assert!(!hosts_is_synced(&path, &domains(&["a.test"])));
    }

    #[test]
    fn detects_missing_and_stale_blocks() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("hosts");

        fs::write(&path, "127.0.0.1 localhost\n").unwrap();
        assert!(!hosts_is_synced(&path, &domains(&["app.test"])));

        fs::write(
            &path,
            "# Localserver begin\n127.0.0.1 other.test\n# Localserver end\n",
        )
        .unwrap();
        assert!(!hosts_is_synced(&path, &domains(&["app.test"])));

        sync_hosts(&path, &domains(&["app.test"])).unwrap();
        assert!(hosts_is_synced(&path, &domains(&["app.test"])));
    }

    #[test]
    fn rejects_invalid_domains_without_touching_the_file() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("hosts");
        fs::write(&path, "127.0.0.1 localhost\n").unwrap();

        assert!(sync_hosts(&path, &domains(&["evil.example.com"])).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "127.0.0.1 localhost\n");
    }
}
