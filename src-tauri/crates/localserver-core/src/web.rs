use std::collections::HashSet;
use std::fmt;
use std::fs;
use std::io;
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::domain::service::ServiceStatus;
use crate::download::ComponentKind;
use crate::process::{CommandSpec, ServiceProcessSpec};
use crate::stack::component_dir;

pub use crate::domain::site::scan_wwwroot;

pub const WEB_STOP_TIMEOUT: Duration = Duration::from_secs(10);
pub const PHP_STOP_TIMEOUT: Duration = Duration::from_secs(2);
pub const TCP_HEALTH_TIMEOUT: Duration = Duration::from_millis(500);
pub const LOG_TAIL_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WebServiceKind {
    Nginx,
    Apache,
    Php,
}

impl WebServiceKind {
    pub fn slug(self) -> &'static str {
        match self {
            Self::Nginx => "nginx",
            Self::Apache => "apache",
            Self::Php => "php",
        }
    }

    pub fn component_kind(self) -> ComponentKind {
        match self {
            Self::Nginx => ComponentKind::Nginx,
            Self::Apache => ComponentKind::Apache,
            Self::Php => ComponentKind::Php,
        }
    }
}

impl fmt::Display for WebServiceKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.slug())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebServiceInfo {
    pub installed: bool,
    pub version: Option<String>,
    pub status: ServiceStatus,
    pub pid: Option<u32>,
    pub port: u16,
    pub https_port: Option<u16>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VhostSite {
    pub domain: String,
    pub root: PathBuf,
    pub php_pool_port: Option<u16>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PhpPoolInfo {
    pub version: String,
    pub installed: bool,
    pub status: ServiceStatus,
    pub pid: Option<u32>,
    pub port: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebStatus {
    pub nginx: WebServiceInfo,
    pub apache: WebServiceInfo,
    pub php: Vec<PhpPoolInfo>,
}

#[derive(Debug)]
pub enum WebError {
    Io {
        action: &'static str,
        source: io::Error,
    },
    MissingComponent {
        kind: WebServiceKind,
        version: String,
        path: PathBuf,
    },
    InvalidConfig {
        message: String,
    },
}

impl fmt::Display for WebError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { action, source } => {
                write!(
                    formatter,
                    "web configuration failed while {action}: {source}"
                )
            }
            Self::MissingComponent {
                kind,
                version,
                path,
            } => write!(
                formatter,
                "{kind} {version} is not installed: missing {}",
                path.display()
            ),
            Self::InvalidConfig { message } => {
                write!(formatter, "web configuration is invalid: {message}")
            }
        }
    }
}

impl std::error::Error for WebError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::MissingComponent { .. } | Self::InvalidConfig { .. } => None,
        }
    }
}

pub fn php_minor(version: &str) -> String {
    let mut parts = version.split('.');
    match (parts.next(), parts.next()) {
        (Some(major), Some(minor)) => format!("{major}.{minor}"),
        _ => version.to_string(),
    }
}

pub fn php_pool_port(version: &str) -> u16 {
    let minor = php_minor(version);
    match minor.as_str() {
        "8.4" => 9001,
        "8.3" => 9002,
        "8.2" => 9003,
        _ => {
            let index = minor
                .split('.')
                .nth(1)
                .and_then(|value| value.parse::<u16>().ok())
                .unwrap_or(0);
            9100 + index
        }
    }
}

pub fn write_php_ini(
    component_root: &Path,
    data_root: &Path,
    version: &str,
) -> Result<PathBuf, WebError> {
    let php_dir = data_root.join("php").join(version);
    fs::create_dir_all(&php_dir).map_err(io_error("creating the PHP configuration directory"))?;
    fs::create_dir_all(data_root.join("logs")).map_err(io_error("creating the log directory"))?;

    let ini_path = php_dir.join("php.ini");
    let extension_dir = quoted_path(&component_root.join("ext"));
    let error_log = quoted_path(&web_log_path(data_root, WebServiceKind::Php, Some(version)));
    let extensions = [
        "curl",
        "fileinfo",
        "mbstring",
        "openssl",
        "pdo_mysql",
        "pdo_pgsql",
        "mysqli",
    ];

    let mut contents = format!(
        "[PHP]\nextension_dir = {extension_dir}\ndate.timezone = UTC\ndisplay_errors = On\ndisplay_startup_errors = On\nlog_errors = On\nerror_log = {error_log}\ncgi.force_redirect = 0\ncgi.fix_pathinfo = 1\n"
    );
    for extension in extensions {
        contents.push_str(&format!("extension={extension}\n"));
    }

    fs::write(&ini_path, contents).map_err(io_error("writing php.ini"))?;
    Ok(ini_path)
}

pub fn write_nginx_config(
    component_root: &Path,
    data_root: &Path,
    http_port: u16,
    php_pool_port: Option<u16>,
    www_dir: &Path,
) -> Result<PathBuf, WebError> {
    write_nginx_config_with_sites(
        component_root,
        data_root,
        http_port,
        php_pool_port,
        www_dir,
        &[],
    )
}

pub fn write_nginx_vhost_config(
    component_root: &Path,
    data_root: &Path,
    http_port: u16,
    sites: &[VhostSite],
) -> Result<PathBuf, WebError> {
    validate_vhost_domains(sites)?;
    let www_dir = default_www_dir(data_root);
    let default_php_pool = stack_root_for_component(component_root)
        .and_then(highest_installed_php)
        .map(|version| php_pool_port(&version));

    write_nginx_config_with_sites(
        component_root,
        data_root,
        http_port,
        default_php_pool,
        &www_dir,
        sites,
    )
}

fn write_nginx_config_with_sites(
    component_root: &Path,
    data_root: &Path,
    http_port: u16,
    default_php_pool: Option<u16>,
    www_dir: &Path,
    sites: &[VhostSite],
) -> Result<PathBuf, WebError> {
    let nginx_dir = data_root.join("nginx");
    fs::create_dir_all(&nginx_dir).map_err(io_error("creating the Nginx directory"))?;
    fs::create_dir_all(data_root.join("logs")).map_err(io_error("creating the log directory"))?;
    for temp in [
        "client_body_temp",
        "proxy_temp",
        "fastcgi_temp",
        "uwsgi_temp",
        "scgi_temp",
    ] {
        fs::create_dir_all(nginx_dir.join(temp))
            .map_err(io_error("creating the Nginx temporary directory"))?;
    }

    let config_path = nginx_dir.join("nginx.conf");
    let mime_types = quoted_path(&component_root.join("conf").join("mime.types"));
    let fastcgi_params = quoted_path(&component_root.join("conf").join("fastcgi_params"));
    let error_log = quoted_path(&web_log_path(data_root, WebServiceKind::Nginx, None));
    let access_log = quoted_path(&data_root.join("logs").join("nginx-access.log"));
    let pid = quoted_path(&nginx_dir.join("nginx.pid"));
    let root = quoted_path(www_dir);
    let client_body = quoted_path(&nginx_dir.join("client_body_temp"));
    let proxy = quoted_path(&nginx_dir.join("proxy_temp"));
    let fastcgi = quoted_path(&nginx_dir.join("fastcgi_temp"));
    let uwsgi = quoted_path(&nginx_dir.join("uwsgi_temp"));
    let scgi = quoted_path(&nginx_dir.join("scgi_temp"));

    let mut contents = format!(
        "worker_processes 1;\nerror_log {error_log} notice;\npid {pid};\n\nevents {{\n    worker_connections 1024;\n}}\n\nhttp {{\n    include {mime_types};\n    default_type application/octet-stream;\n    access_log {access_log};\n    sendfile on;\n    keepalive_timeout 65;\n    client_body_temp_path {client_body};\n    proxy_temp_path {proxy};\n    fastcgi_temp_path {fastcgi};\n    uwsgi_temp_path {uwsgi};\n    scgi_temp_path {scgi};\n"
    );

    contents.push_str(&nginx_server_block(
        http_port,
        "localhost",
        &root,
        default_php_pool.map(|port| nginx_php_location(&fastcgi_params, port)),
    ));

    for site in sites {
        contents.push_str(&nginx_server_block(
            http_port,
            &site.domain,
            &quoted_path(&site.root),
            site.php_pool_port
                .map(|port| nginx_php_location(&fastcgi_params, port)),
        ));
    }

    contents.push_str("}\n");

    fs::write(&config_path, contents).map_err(io_error("writing nginx.conf"))?;
    Ok(config_path)
}

fn nginx_server_block(
    http_port: u16,
    server_name: &str,
    root: &str,
    php_location: Option<String>,
) -> String {
    let php_location = php_location.unwrap_or_default();
    format!(
        "\n    server {{\n        listen 127.0.0.1:{http_port};\n        server_name {server_name};\n        root {root};\n        index index.php index.html index.htm;\n\n        location / {{\n            try_files $uri $uri/ =404;\n        }}\n{php_location}    }}\n"
    )
}

fn nginx_php_location(fastcgi_params: &str, port: u16) -> String {
    format!(
        "\n        location ~ \\.php$ {{\n            include {fastcgi_params};\n            fastcgi_pass 127.0.0.1:{port};\n            fastcgi_index index.php;\n            fastcgi_param SCRIPT_FILENAME $document_root$fastcgi_script_name;\n        }}\n"
    )
}

fn validate_vhost_domains(sites: &[VhostSite]) -> Result<(), WebError> {
    let mut seen = HashSet::new();

    for site in sites {
        let domain = site.domain.trim();
        let valid = !domain.is_empty()
            && domain.len() <= 253
            && domain.bytes().all(|byte| {
                byte.is_ascii_alphanumeric() || byte == b'.' || byte == b'-' || byte == b'_'
            });

        if !valid {
            return Err(WebError::InvalidConfig {
                message: format!("invalid vhost domain: {}", site.domain),
            });
        }

        if !seen.insert(domain.to_ascii_lowercase()) {
            return Err(WebError::InvalidConfig {
                message: format!("duplicate vhost domain: {domain}"),
            });
        }
    }

    Ok(())
}

fn default_www_dir(data_root: &Path) -> PathBuf {
    data_root
        .parent()
        .map(|parent| parent.join("www"))
        .unwrap_or_else(|| data_root.join("www"))
}

fn stack_root_for_component(component_root: &Path) -> Option<&Path> {
    component_root.parent()?.parent()
}

pub fn write_apache_config(
    component_root: &Path,
    data_root: &Path,
    apache_port: u16,
    www_dir: &Path,
) -> Result<PathBuf, WebError> {
    let apache_dir = data_root.join("apache");
    fs::create_dir_all(&apache_dir).map_err(io_error("creating the Apache directory"))?;
    fs::create_dir_all(data_root.join("logs")).map_err(io_error("creating the log directory"))?;

    let source = component_root.join("conf").join("httpd.conf");
    let source_text =
        fs::read_to_string(&source).map_err(io_error("reading the Apache configuration"))?;
    let config_path = apache_dir.join("httpd.conf");
    let contents = rewrite_apache_config(
        &source_text,
        component_root,
        data_root,
        apache_port,
        www_dir,
    );

    fs::write(&config_path, contents).map_err(io_error("writing httpd.conf"))?;
    Ok(config_path)
}

fn rewrite_apache_config(
    source: &str,
    component_root: &Path,
    data_root: &Path,
    apache_port: u16,
    www_dir: &Path,
) -> String {
    let srvroot = quoted_path(component_root);
    let www = path_string(www_dir);
    let error_log = quoted_path(&data_root.join("logs").join("apache.log"));
    let access_log = quoted_path(&data_root.join("logs").join("apache-access.log"));
    let pid_file = quoted_path(&data_root.join("apache").join("httpd.pid"));
    let listen = format!("Listen 127.0.0.1:{apache_port}");
    let server_name = format!("ServerName 127.0.0.1:{apache_port}");

    let lines: Vec<&str> = source.lines().collect();
    let has_server_name = lines.iter().any(|line| {
        let trimmed = line.trim_start();
        trimmed.starts_with("ServerName ") || trimmed.starts_with("#ServerName ")
    });

    let mut output: Vec<String> = Vec::with_capacity(lines.len() + 4);
    let mut saw_srvroot = false;
    let mut inserted_server_name = false;
    let mut has_error_log = false;
    let mut has_custom_log = false;
    let mut has_pid_file = false;

    for line in lines {
        let trimmed = line.trim_start();

        if trimmed.starts_with("Define SRVROOT") {
            output.push(format!("Define SRVROOT {srvroot}"));
            saw_srvroot = true;
            if !has_server_name && !inserted_server_name {
                output.push(server_name.clone());
                inserted_server_name = true;
            }
            continue;
        }

        if trimmed.starts_with("Listen ") {
            output.push(listen.clone());
            continue;
        }

        if trimmed.starts_with("ServerName ") || trimmed.starts_with("#ServerName ") {
            output.push(server_name.clone());
            inserted_server_name = true;
            continue;
        }

        if trimmed.starts_with("ErrorLog ") {
            output.push(format!("ErrorLog {error_log}"));
            has_error_log = true;
            continue;
        }

        if trimmed.starts_with("CustomLog ") {
            output.push(format!("CustomLog {access_log} common"));
            has_custom_log = true;
            continue;
        }

        if trimmed.starts_with("PidFile ") {
            output.push(format!("PidFile {pid_file}"));
            has_pid_file = true;
            continue;
        }

        if trimmed.starts_with("LogLevel ") {
            output.push("LogLevel notice".to_string());
            continue;
        }

        output.push(line.replace("${SRVROOT}/htdocs", &www));
    }

    if !saw_srvroot {
        output.insert(0, format!("Define SRVROOT {srvroot}"));
        if !inserted_server_name {
            output.insert(1, server_name.clone());
            inserted_server_name = true;
        }
    }

    if !inserted_server_name {
        output.push(server_name);
    }
    if !has_error_log {
        output.push(format!("ErrorLog {error_log}"));
    }
    if !has_custom_log {
        output.push(format!("CustomLog {access_log} common"));
    }
    if !has_pid_file {
        output.push(format!("PidFile {pid_file}"));
    }

    let mut contents = output.join("\n");
    contents.push('\n');
    contents
}

pub fn tcp_health(port: u16) -> bool {
    let address = SocketAddr::from(([127, 0, 0, 1], port));
    TcpStream::connect_timeout(&address, TCP_HEALTH_TIMEOUT).is_ok()
}

pub fn port_available(port: u16) -> bool {
    TcpListener::bind(("127.0.0.1", port)).is_ok()
}

pub fn web_log_path(data_root: &Path, kind: WebServiceKind, version: Option<&str>) -> PathBuf {
    let name = match kind {
        WebServiceKind::Nginx => "nginx.log".to_string(),
        WebServiceKind::Apache => "apache.log".to_string(),
        WebServiceKind::Php => format!("php-{}.log", version.unwrap_or("unknown")),
    };
    data_root.join("logs").join(name)
}

pub fn tail_log(
    data_root: &Path,
    kind: WebServiceKind,
    version: Option<&str>,
    max_bytes: Option<usize>,
) -> String {
    let max_bytes = max_bytes.unwrap_or(LOG_TAIL_BYTES);
    let Ok(bytes) = fs::read(web_log_path(data_root, kind, version)) else {
        return String::new();
    };
    let start = bytes.len().saturating_sub(max_bytes);
    String::from_utf8_lossy(&bytes[start..]).to_string()
}

pub fn nginx_service_spec(
    stack_root: &Path,
    data_root: &Path,
    version: &str,
    config_path: &Path,
) -> Result<ServiceProcessSpec, WebError> {
    let root = component_dir(stack_root, ComponentKind::Nginx, version);
    let executable = root.join("nginx.exe");
    ensure_binary(&executable, WebServiceKind::Nginx, version)?;

    let executable_arg = executable.to_string_lossy().into_owned();
    let root_arg = root.to_string_lossy().into_owned();
    let config_arg = config_path.to_string_lossy().into_owned();

    Ok(ServiceProcessSpec {
        executable: executable_arg.clone(),
        args: vec![
            "-p".to_string(),
            root_arg.clone(),
            "-c".to_string(),
            config_arg.clone(),
        ],
        working_dir: Some(root),
        log_path: Some(web_log_path(data_root, WebServiceKind::Nginx, None)),
        graceful_stop: Some(CommandSpec {
            executable: executable_arg,
            args: vec![
                "-s".to_string(),
                "quit".to_string(),
                "-p".to_string(),
                root_arg,
                "-c".to_string(),
                config_arg,
            ],
            env: Vec::new(),
        }),
        health_check: None,
    })
}

pub fn apache_service_spec(
    stack_root: &Path,
    data_root: &Path,
    version: &str,
    config_path: &Path,
) -> Result<ServiceProcessSpec, WebError> {
    let root = component_dir(stack_root, ComponentKind::Apache, version);
    let bin_dir = root.join("bin");
    let executable = bin_dir.join("httpd.exe");
    ensure_binary(&executable, WebServiceKind::Apache, version)?;

    let executable_arg = executable.to_string_lossy().into_owned();
    let root_arg = root.to_string_lossy().into_owned();
    let config_arg = config_path.to_string_lossy().into_owned();

    Ok(ServiceProcessSpec {
        executable: executable_arg.clone(),
        args: vec![
            "-d".to_string(),
            root_arg.clone(),
            "-f".to_string(),
            config_arg.clone(),
        ],
        working_dir: Some(bin_dir),
        log_path: Some(web_log_path(data_root, WebServiceKind::Apache, None)),
        graceful_stop: Some(CommandSpec {
            executable: executable_arg,
            args: vec![
                "-k".to_string(),
                "shutdown".to_string(),
                "-d".to_string(),
                root_arg,
                "-f".to_string(),
                config_arg,
            ],
            env: Vec::new(),
        }),
        health_check: None,
    })
}

pub fn php_service_spec(
    stack_root: &Path,
    data_root: &Path,
    version: &str,
    ini_path: &Path,
    pool_port: u16,
) -> Result<ServiceProcessSpec, WebError> {
    let root = component_dir(stack_root, ComponentKind::Php, version);
    let executable = root.join("php-cgi.exe");
    ensure_binary(&executable, WebServiceKind::Php, version)?;

    Ok(ServiceProcessSpec {
        executable: executable.to_string_lossy().into_owned(),
        args: vec![
            "-b".to_string(),
            format!("127.0.0.1:{pool_port}"),
            "-c".to_string(),
            ini_path.to_string_lossy().into_owned(),
        ],
        working_dir: Some(root),
        log_path: Some(web_log_path(data_root, WebServiceKind::Php, Some(version))),
        graceful_stop: None,
        health_check: None,
    })
}

fn ensure_binary(path: &Path, kind: WebServiceKind, version: &str) -> Result<(), WebError> {
    if path.is_file() {
        Ok(())
    } else {
        Err(WebError::MissingComponent {
            kind,
            version: version.to_string(),
            path: path.to_path_buf(),
        })
    }
}

fn path_string(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn quoted_path(path: &Path) -> String {
    format!("\"{}\"", path_string(path))
}

fn io_error(action: &'static str) -> impl FnOnce(io::Error) -> WebError {
    move |source| WebError::Io { action, source }
}

pub fn installed_version(
    stack_root: &Path,
    kind: WebServiceKind,
    version: Option<&str>,
) -> Result<Option<String>, String> {
    let manifest = crate::download::embedded_manifest().map_err(|error| error.to_string())?;
    let component_kind = kind.component_kind();

    if let Some(version) = version {
        let component = manifest
            .components
            .iter()
            .find(|component| component.kind == component_kind && component.version == version)
            .ok_or_else(|| format!("unknown {kind} version {version}"))?;
        if !crate::stack::is_installed(stack_root, component) {
            return Err(format!("{kind} {version} is not installed"));
        }
        return Ok(Some(version.to_string()));
    }

    if kind == WebServiceKind::Php {
        return Err("choose a PHP version".to_string());
    }

    Ok(manifest
        .components
        .iter()
        .find(|component| {
            component.kind == component_kind && crate::stack::is_installed(stack_root, component)
        })
        .map(|component| component.version.clone()))
}

pub fn php_pool_for_minor(stack_root: &Path, minor: &str) -> Option<u16> {
    let manifest = crate::download::embedded_manifest().ok()?;

    manifest
        .components
        .iter()
        .filter(|component| {
            component.kind == ComponentKind::Php
                && crate::stack::is_installed(stack_root, component)
                && php_minor(&component.version) == minor
        })
        .max_by(|left, right| version_key(&left.version).cmp(&version_key(&right.version)))
        .map(|component| php_pool_port(&component.version))
}

pub fn highest_installed_php(stack_root: &Path) -> Option<String> {
    let manifest = crate::download::embedded_manifest().ok()?;

    manifest
        .components
        .iter()
        .filter(|component| {
            component.kind == ComponentKind::Php
                && crate::stack::is_installed(stack_root, component)
        })
        .map(|component| component.version.clone())
        .max_by(|left, right| version_key(left).cmp(&version_key(right)))
}

fn version_key(version: &str) -> Vec<u64> {
    version
        .split('.')
        .map(|part| part.parse::<u64>().unwrap_or(0))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn forward(path: &Path) -> String {
        path.to_string_lossy().replace('\\', "/")
    }

    #[test]
    fn php_minor_keeps_major_and_minor_only() {
        assert_eq!(php_minor("8.4.28"), "8.4");
        assert_eq!(php_minor("8.3.37"), "8.3");
        assert_eq!(php_minor("8.2.36"), "8.2");
        assert_eq!(php_minor("8"), "8");
    }

    #[test]
    fn pool_ports_match_supported_minors() {
        assert_eq!(php_pool_port("8.4.28"), 9001);
        assert_eq!(php_pool_port("8.3.37"), 9002);
        assert_eq!(php_pool_port("8.2.36"), 9003);
        assert_eq!(php_pool_port("8.5.1"), 9105);
    }

    #[test]
    fn writes_php_ini_with_forward_slash_paths() {
        let stack = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let root = stack.path().join("php").join("8.4.28");
        fs::create_dir_all(&root).unwrap();

        let path = write_php_ini(&root, data.path(), "8.4.28").unwrap();
        assert_eq!(path, data.path().join("php").join("8.4.28").join("php.ini"));

        let contents = fs::read_to_string(&path).unwrap();
        assert!(contents.contains(&format!("extension_dir = \"{}/ext\"", forward(&root))));
        assert!(contents.contains("date.timezone = UTC"));
        assert!(contents.contains("display_errors = On"));
        assert!(contents.contains("log_errors = On"));
        assert!(contents.contains("cgi.force_redirect = 0"));
        for extension in [
            "curl",
            "fileinfo",
            "mbstring",
            "openssl",
            "pdo_mysql",
            "pdo_pgsql",
            "mysqli",
        ] {
            assert!(contents.contains(&format!("extension={extension}")));
        }
        assert!(contents.contains(&format!(
            "error_log = \"{}/logs/php-8.4.28.log\"",
            forward(data.path())
        )));
        assert!(!contents.contains('\\'));
    }

    #[test]
    fn writes_nginx_config_with_php_pool() {
        let stack = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let www = tempfile::tempdir().unwrap();
        let root = stack.path().join("nginx").join("1.30.8");
        fs::create_dir_all(root.join("conf")).unwrap();
        fs::write(root.join("conf").join("mime.types"), b"").unwrap();

        let path = write_nginx_config(&root, data.path(), 8080, Some(9001), www.path()).unwrap();
        assert_eq!(path, data.path().join("nginx").join("nginx.conf"));

        let contents = fs::read_to_string(&path).unwrap();
        assert!(contents.contains("worker_processes 1;"));
        assert!(contents.contains("listen 127.0.0.1:8080;"));
        assert!(contents.contains(&format!("include \"{}/conf/mime.types\";", forward(&root))));
        assert!(contents.contains(&format!("root \"{}\";", forward(www.path()))));
        assert!(contents.contains(&format!(
            "include \"{}/conf/fastcgi_params\";",
            forward(&root)
        )));
        assert!(contents.contains("fastcgi_pass 127.0.0.1:9001;"));
        assert!(contents.contains("SCRIPT_FILENAME $document_root$fastcgi_script_name;"));
        assert!(data.path().join("nginx").join("client_body_temp").is_dir());
    }

    #[test]
    fn writes_nginx_config_without_php_pool() {
        let stack = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let www = tempfile::tempdir().unwrap();
        let root = stack.path().join("nginx").join("1.30.8");
        fs::create_dir_all(root.join("conf")).unwrap();

        let path = write_nginx_config(&root, data.path(), 8180, None, www.path()).unwrap();
        let contents = fs::read_to_string(&path).unwrap();
        assert!(contents.contains("listen 127.0.0.1:8180;"));
        assert!(!contents.contains("fastcgi_pass"));
        assert!(!contents.contains("location ~ \\.php"));
    }

    #[test]
    fn writes_nginx_vhost_config_with_site_server_blocks() {
        let stack = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let app_root = tempfile::tempdir().unwrap();
        let static_root = tempfile::tempdir().unwrap();
        let root = stack.path().join("nginx").join("1.30.8");
        fs::create_dir_all(root.join("conf")).unwrap();
        fs::write(root.join("conf").join("mime.types"), b"").unwrap();
        fs::write(root.join("conf").join("fastcgi_params"), b"").unwrap();

        let sites = [
            VhostSite {
                domain: "app.test".to_string(),
                root: app_root.path().to_path_buf(),
                php_pool_port: Some(9001),
            },
            VhostSite {
                domain: "static.test".to_string(),
                root: static_root.path().to_path_buf(),
                php_pool_port: None,
            },
        ];

        let path = write_nginx_vhost_config(&root, data.path(), 8080, &sites).unwrap();
        assert_eq!(path, data.path().join("nginx").join("nginx.conf"));

        let contents = fs::read_to_string(&path).unwrap();
        assert!(contents.contains("server_name localhost;"));
        assert!(contents.contains("server_name app.test;"));
        assert!(contents.contains("server_name static.test;"));
        assert!(contents.contains(&format!(
            "root \"{}\";",
            forward(&data.path().parent().unwrap().join("www"))
        )));
        assert!(contents.contains(&format!("root \"{}\";", forward(app_root.path()))));
        assert!(contents.contains(&format!("root \"{}\";", forward(static_root.path()))));
        assert!(contents.contains("fastcgi_pass 127.0.0.1:9001;"));
        assert_eq!(contents.matches("fastcgi_pass").count(), 1);
        assert_eq!(contents.matches("try_files $uri $uri/ =404;").count(), 3);
        assert_eq!(contents.matches("server_name ").count(), 3);

        let duplicate = [&sites[0], &sites[0]];
        let duplicate: Vec<VhostSite> = duplicate.iter().map(|site| (*site).clone()).collect();
        let error = write_nginx_vhost_config(&root, data.path(), 8080, &duplicate).unwrap_err();
        assert!(matches!(error, WebError::InvalidConfig { .. }));
    }

    #[test]
    fn maps_installed_php_minors_to_pool_ports() {
        let stack = tempfile::tempdir().unwrap();
        let php84 = stack.path().join("php").join("8.4.28");
        fs::create_dir_all(&php84).unwrap();
        fs::write(php84.join("php-cgi.exe"), b"").unwrap();

        assert_eq!(php_pool_for_minor(stack.path(), "8.4"), Some(9001));
        assert_eq!(php_pool_for_minor(stack.path(), "8.3"), None);

        let php83 = stack.path().join("php").join("8.3.37");
        fs::create_dir_all(&php83).unwrap();
        fs::write(php83.join("php-cgi.exe"), b"").unwrap();
        assert_eq!(php_pool_for_minor(stack.path(), "8.3"), Some(9002));
    }

    #[test]
    fn rewrites_apache_config_ports_and_paths() {
        let stack = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let www = tempfile::tempdir().unwrap();
        let root = stack.path().join("apache").join("2.4.71");
        fs::create_dir_all(root.join("conf")).unwrap();
        fs::write(
            root.join("conf").join("httpd.conf"),
            "Define SRVROOT \"C:/Apache24\"\nServerRoot \"${SRVROOT}\"\nListen 80\nServerName www.example.com:80\nDocumentRoot \"${SRVROOT}/htdocs\"\n<Directory \"${SRVROOT}/htdocs\">\n    Options Indexes FollowSymLinks\n</Directory>\nErrorLog \"logs/error.log\"\nCustomLog \"logs/access.log\" common\nLogLevel warn\n#PidFile \"logs/httpd.pid\"\nInclude conf/extra/httpd-mpm.conf\n",
        )
        .unwrap();

        let path = write_apache_config(&root, data.path(), 8181, www.path()).unwrap();
        assert_eq!(path, data.path().join("apache").join("httpd.conf"));

        let contents = fs::read_to_string(&path).unwrap();
        assert!(contents.contains(&format!("Define SRVROOT \"{}\"", forward(&root))));
        assert!(contents.contains("Listen 127.0.0.1:8181"));
        assert!(contents.contains("ServerName 127.0.0.1:8181"));
        assert!(contents.contains(&format!("DocumentRoot \"{}\"", forward(www.path()))));
        assert!(contents.contains(&format!("<Directory \"{}\">", forward(www.path()))));
        assert!(contents.contains(&format!(
            "ErrorLog \"{}/logs/apache.log\"",
            forward(data.path())
        )));
        assert!(contents.contains(&format!(
            "CustomLog \"{}/logs/apache-access.log\" common",
            forward(data.path())
        )));
        assert!(contents.contains(&format!(
            "PidFile \"{}/apache/httpd.pid\"",
            forward(data.path())
        )));
        assert!(contents.contains("LogLevel notice"));
        assert!(!contents.contains("logs/error.log"));
        assert!(!contents.contains("${SRVROOT}/htdocs"));
    }

    #[test]
    fn apache_config_adds_critical_directives_when_missing() {
        let stack = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let www = tempfile::tempdir().unwrap();
        let root = stack.path().join("apache").join("2.4.71");
        fs::create_dir_all(root.join("conf")).unwrap();
        fs::write(
            root.join("conf").join("httpd.conf"),
            "Listen 80\nDocumentRoot \"${SRVROOT}/htdocs\"\n",
        )
        .unwrap();

        let path = write_apache_config(&root, data.path(), 8281, www.path()).unwrap();
        let contents = fs::read_to_string(&path).unwrap();
        assert!(contents.contains("Define SRVROOT"));
        assert!(contents.contains("ServerName 127.0.0.1:8281"));
        assert!(contents.contains("ErrorLog"));
        assert!(contents.contains("CustomLog"));
        assert!(contents.contains("PidFile"));
        assert_eq!(contents.matches("ServerName ").count(), 1);
    }

    #[test]
    fn tcp_health_detects_listening_socket() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();

        assert!(tcp_health(port));
        drop(listener);
        assert!(!tcp_health(port));
    }

    #[test]
    fn web_log_paths_follow_the_contract() {
        let data = Path::new("data");
        assert_eq!(
            web_log_path(data, WebServiceKind::Nginx, None),
            data.join("logs").join("nginx.log")
        );
        assert_eq!(
            web_log_path(data, WebServiceKind::Apache, None),
            data.join("logs").join("apache.log")
        );
        assert_eq!(
            web_log_path(data, WebServiceKind::Php, Some("8.4.28")),
            data.join("logs").join("php-8.4.28.log")
        );
    }

    #[test]
    fn status_serializes_with_the_camel_case_contract_shape() {
        let status = WebStatus {
            nginx: WebServiceInfo {
                installed: true,
                version: Some("1.30.8".to_string()),
                status: ServiceStatus::Running,
                pid: Some(42),
                port: 8080,
                https_port: Some(8443),
            },
            apache: WebServiceInfo {
                installed: false,
                version: None,
                status: ServiceStatus::Stopped,
                pid: None,
                port: 8081,
                https_port: None,
            },
            php: vec![PhpPoolInfo {
                version: "8.4.28".to_string(),
                installed: true,
                status: ServiceStatus::Stopped,
                pid: None,
                port: 9001,
            }],
        };

        let json = serde_json::to_string(&status).unwrap();
        assert!(json.contains("\"httpsPort\":8443"));
        assert!(json.contains("\"pid\":42"));
        assert!(json.contains("\"version\":\"8.4.28\""));
        assert!(json.contains("\"status\":\"running\""));
        assert_eq!(
            serde_json::to_string(&WebServiceKind::Nginx).unwrap(),
            "\"nginx\""
        );
        assert_eq!(
            serde_json::to_string(&WebServiceKind::Apache).unwrap(),
            "\"apache\""
        );
        assert_eq!(
            serde_json::to_string(&WebServiceKind::Php).unwrap(),
            "\"php\""
        );
    }

    #[test]
    fn service_specs_target_component_binaries() {
        let stack = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();

        let nginx_root = stack.path().join("nginx").join("1.30.8");
        fs::create_dir_all(&nginx_root).unwrap();
        fs::write(nginx_root.join("nginx.exe"), b"").unwrap();
        let nginx_config = data.path().join("nginx").join("nginx.conf");
        let spec = nginx_service_spec(stack.path(), data.path(), "1.30.8", &nginx_config).unwrap();
        assert_eq!(
            spec.executable,
            nginx_root.join("nginx.exe").to_string_lossy()
        );
        assert_eq!(spec.working_dir.as_deref(), Some(nginx_root.as_path()));
        assert_eq!(spec.args[0], "-p");
        assert!(spec.graceful_stop.is_some());
        assert!(spec.health_check.is_none());

        let apache_root = stack.path().join("apache").join("2.4.71");
        fs::create_dir_all(apache_root.join("bin")).unwrap();
        fs::write(apache_root.join("bin").join("httpd.exe"), b"").unwrap();
        let apache_config = data.path().join("apache").join("httpd.conf");
        let spec =
            apache_service_spec(stack.path(), data.path(), "2.4.71", &apache_config).unwrap();
        assert_eq!(
            spec.executable,
            apache_root.join("bin").join("httpd.exe").to_string_lossy()
        );
        assert_eq!(
            spec.working_dir.as_deref(),
            Some(apache_root.join("bin").as_path())
        );
        assert_eq!(spec.args[0], "-d");
        assert!(spec.graceful_stop.is_some());

        let php_root = stack.path().join("php").join("8.4.28");
        fs::create_dir_all(&php_root).unwrap();
        fs::write(php_root.join("php-cgi.exe"), b"").unwrap();
        let ini = data.path().join("php").join("8.4.28").join("php.ini");
        let spec = php_service_spec(stack.path(), data.path(), "8.4.28", &ini, 9001).unwrap();
        assert_eq!(
            spec.executable,
            php_root.join("php-cgi.exe").to_string_lossy()
        );
        assert_eq!(
            spec.args,
            ["-b", "127.0.0.1:9001", "-c", ini.to_string_lossy().as_ref()]
        );
        assert!(spec.graceful_stop.is_none());

        let error =
            nginx_service_spec(stack.path(), data.path(), "9.9.9", &nginx_config).unwrap_err();
        assert!(matches!(
            error,
            WebError::MissingComponent {
                kind: WebServiceKind::Nginx,
                ..
            }
        ));
    }

    fn free_port(excluded: &[u16]) -> u16 {
        loop {
            let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
            let port = listener.local_addr().unwrap().port();
            drop(listener);
            if !excluded.contains(&port) {
                return port;
            }
        }
    }

    fn wait_for_port(port: u16) {
        let deadline = std::time::Instant::now() + Duration::from_secs(30);
        loop {
            assert!(
                std::time::Instant::now() < deadline,
                "port {port} did not start listening"
            );
            if tcp_health(port) {
                return;
            }
            std::thread::sleep(Duration::from_millis(250));
        }
    }

    fn http_get(port: u16, path: &str, host: Option<&str>) -> String {
        use std::io::{Read, Write};
        use std::net::TcpStream;

        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        stream
            .set_write_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        let host = host.unwrap_or("127.0.0.1");
        write!(
            stream,
            "GET {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n"
        )
        .unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        response
    }

    struct LocalFileDownloader {
        directory: PathBuf,
    }

    impl crate::download::Downloader for LocalFileDownloader {
        fn download(
            &self,
            url: &str,
            destination: &Path,
            on_progress: &mut dyn FnMut(crate::download::DownloadProgress),
        ) -> Result<(), crate::download::DownloadError> {
            let file_name = url.rsplit('/').next().unwrap_or_default();
            let source = self.directory.join(file_name);
            let bytes = fs::read(&source).map_err(crate::download::DownloadError::Io)?;
            on_progress(crate::download::DownloadProgress {
                downloaded: bytes.len() as u64,
                total: Some(bytes.len() as u64),
            });
            fs::write(destination, bytes).map_err(crate::download::DownloadError::Io)
        }
    }

    #[test]
    #[ignore = "downloads PHP, Nginx, and Apache from upstream; run manually with --ignored"]
    fn starts_web_stack_from_upstream() {
        use crate::download::{HttpDownloader, embedded_manifest};
        use crate::process::{ProcessStatus, ProcessSupervisor};
        use crate::stack::install_component;

        let stack = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let www = tempfile::tempdir().unwrap();
        let manifest = embedded_manifest().unwrap();
        let downloader: Box<dyn crate::download::Downloader> =
            match std::env::var_os("LOCALSERVER_TEST_ARCHIVE_DIR") {
                Some(directory) => Box::new(LocalFileDownloader {
                    directory: PathBuf::from(directory),
                }),
                None => Box::new(HttpDownloader::new()),
            };

        for (kind, version) in [
            (ComponentKind::Php, "8.4.28"),
            (ComponentKind::Nginx, "1.30.8"),
            (ComponentKind::Apache, "2.4.71"),
        ] {
            let catalog = install_component(
                &manifest,
                kind,
                version,
                stack.path(),
                downloader.as_ref(),
                &mut |_| {},
            )
            .unwrap();
            assert!(catalog.is_installed(kind, version));
        }

        fs::write(www.path().join("index.php"), "<?php echo \"nginx-php-ok\";").unwrap();
        fs::write(www.path().join("index.html"), "apache-ok").unwrap();
        let site_root = www.path().join("app");
        fs::create_dir_all(&site_root).unwrap();
        fs::write(site_root.join("index.php"), "<?php echo \"vhost-ok\";").unwrap();

        let reserved = [80, 443, 3306, 5432];
        let nginx_port = free_port(&reserved);
        let apache_port = free_port(&[reserved.as_slice(), &[nginx_port]].concat());
        let php_port = free_port(&[reserved.as_slice(), &[nginx_port, apache_port]].concat());

        let php_root = stack.path().join("php").join("8.4.28");
        let php_ini = write_php_ini(&php_root, data.path(), "8.4.28").unwrap();
        let php_spec =
            php_service_spec(stack.path(), data.path(), "8.4.28", &php_ini, php_port).unwrap();
        let php = ProcessSupervisor::new(php_spec).with_stop_timeout(PHP_STOP_TIMEOUT);
        php.start().unwrap();
        wait_for_port(php_port);

        let nginx_root = stack.path().join("nginx").join("1.30.8");
        let vhosts = [VhostSite {
            domain: "site.test".to_string(),
            root: site_root,
            php_pool_port: Some(php_port),
        }];
        let nginx_config =
            write_nginx_vhost_config(&nginx_root, data.path(), nginx_port, &vhosts).unwrap();
        let nginx_spec =
            nginx_service_spec(stack.path(), data.path(), "1.30.8", &nginx_config).unwrap();
        let nginx = ProcessSupervisor::new(nginx_spec).with_stop_timeout(WEB_STOP_TIMEOUT);
        nginx.start().unwrap();
        wait_for_port(nginx_port);

        let apache_root = stack.path().join("apache").join("2.4.71");
        let apache_config =
            write_apache_config(&apache_root, data.path(), apache_port, www.path()).unwrap();
        let apache_spec =
            apache_service_spec(stack.path(), data.path(), "2.4.71", &apache_config).unwrap();
        let apache = ProcessSupervisor::new(apache_spec).with_stop_timeout(WEB_STOP_TIMEOUT);
        apache.start().unwrap();
        wait_for_port(apache_port);

        let nginx_response = http_get(nginx_port, "/", Some("site.test"));
        let nginx_log = fs::read_to_string(web_log_path(data.path(), WebServiceKind::Nginx, None))
            .unwrap_or_default();
        let php_log = fs::read_to_string(web_log_path(
            data.path(),
            WebServiceKind::Php,
            Some("8.4.28"),
        ))
        .unwrap_or_default();
        assert!(
            nginx_response.contains("vhost-ok"),
            "unexpected nginx response: {nginx_response}\nnginx log:\n{nginx_log}\nphp log:\n{php_log}"
        );

        let apache_response = http_get(apache_port, "/index.html", None);
        let apache_log =
            fs::read_to_string(web_log_path(data.path(), WebServiceKind::Apache, None))
                .unwrap_or_default();
        assert!(
            apache_response.contains("apache-ok"),
            "unexpected apache response: {apache_response}\napache log:\n{apache_log}"
        );

        for path in [
            web_log_path(data.path(), WebServiceKind::Nginx, None),
            web_log_path(data.path(), WebServiceKind::Apache, None),
            data.path().join("logs").join("nginx-access.log"),
            data.path().join("logs").join("apache-access.log"),
        ] {
            let metadata = fs::metadata(&path).unwrap();
            assert_ne!(metadata.len(), 0, "{} is empty", path.display());
        }

        nginx.stop().unwrap();
        apache.stop().unwrap();
        php.stop().unwrap();
        assert_eq!(nginx.state().status, ProcessStatus::Stopped);
        assert_eq!(apache.state().status, ProcessStatus::Stopped);
        assert_eq!(php.state().status, ProcessStatus::Stopped);
    }
}
