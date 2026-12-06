use std::fmt;
use std::fs;
use std::io::{self, Read};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{self, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::domain::service::ServiceStatus;
use crate::download::ComponentKind;
use crate::process::{CommandSpec, ServiceProcessSpec};
use crate::stack::component_dir;
use crate::storage;

const INIT_TIMEOUT: Duration = Duration::from_secs(120);
const PROBE_TIMEOUT: Duration = Duration::from_secs(10);
const SERVER_START_TIMEOUT: Duration = Duration::from_secs(60);
const SERVER_STOP_TIMEOUT: Duration = Duration::from_secs(30);
const ERROR_TAIL_BYTES: usize = 2_000;
pub const LOG_TAIL_BYTES: usize = 64 * 1024;
pub const SERVICE_STOP_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DatabaseKind {
    Mysql,
    Postgres,
}

impl DatabaseKind {
    pub fn slug(self) -> &'static str {
        match self {
            Self::Mysql => "mysql",
            Self::Postgres => "postgres",
        }
    }
}

impl fmt::Display for DatabaseKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.slug())
    }
}

impl From<DatabaseKind> for ComponentKind {
    fn from(kind: DatabaseKind) -> Self {
        match kind {
            DatabaseKind::Mysql => Self::Mysql,
            DatabaseKind::Postgres => Self::Postgres,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DatabaseCredential {
    pub username: String,
    pub password: String,
    pub port: u16,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DatabaseCredentials {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mysql: Option<DatabaseCredential>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub postgres: Option<DatabaseCredential>,
}

impl DatabaseCredentials {
    pub fn get(&self, kind: DatabaseKind) -> Option<&DatabaseCredential> {
        match kind {
            DatabaseKind::Mysql => self.mysql.as_ref(),
            DatabaseKind::Postgres => self.postgres.as_ref(),
        }
    }

    pub fn set(&mut self, kind: DatabaseKind, credential: DatabaseCredential) {
        match kind {
            DatabaseKind::Mysql => self.mysql = Some(credential),
            DatabaseKind::Postgres => self.postgres = Some(credential),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DatabaseStatusEntry {
    pub kind: DatabaseKind,
    pub installed: bool,
    pub version: Option<String>,
    pub initialized: bool,
    pub credential: Option<DatabaseCredential>,
    pub port: u16,
    pub status: ServiceStatus,
    pub pid: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DatabaseStatus {
    pub databases: Vec<DatabaseStatusEntry>,
}

#[derive(Debug)]
pub enum DatabaseError {
    Io {
        kind: DatabaseKind,
        action: &'static str,
        source: io::Error,
    },
    MissingComponent {
        kind: DatabaseKind,
        version: String,
        path: PathBuf,
    },
    MissingCredential {
        kind: DatabaseKind,
        data_root: PathBuf,
    },
    UninitializedDatadir {
        kind: DatabaseKind,
        path: PathBuf,
    },
    CommandFailed {
        kind: DatabaseKind,
        step: &'static str,
        details: String,
    },
    Timeout {
        kind: DatabaseKind,
        step: &'static str,
        seconds: u64,
        details: String,
    },
    CredentialsStore(String),
}

impl fmt::Display for DatabaseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io {
                kind,
                action,
                source,
            } => write!(
                formatter,
                "{kind} initialization failed while {action}: {source}"
            ),
            Self::MissingComponent {
                kind,
                version,
                path,
            } => write!(
                formatter,
                "{kind} {version} is not installed: missing {}",
                path.display()
            ),
            Self::MissingCredential { kind, data_root } => write!(
                formatter,
                "{kind} is initialized but credentials are missing from {}; remove the data directory to initialize again",
                credentials_path(data_root).display()
            ),
            Self::UninitializedDatadir { kind, path } => write!(
                formatter,
                "{kind} data directory already exists but is not initialized: {}; remove it and try again",
                path.display()
            ),
            Self::CommandFailed {
                kind,
                step,
                details,
            } => write!(
                formatter,
                "{kind} initialization failed during {step}: {details}"
            ),
            Self::Timeout {
                kind,
                step,
                seconds,
                details,
            } => write!(
                formatter,
                "{kind} initialization timed out during {step} after {seconds}s: {details}"
            ),
            Self::CredentialsStore(message) => {
                write!(formatter, "failed to store database credentials: {message}")
            }
        }
    }
}

impl std::error::Error for DatabaseError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}

pub fn datadir(data_root: &Path, kind: DatabaseKind) -> PathBuf {
    data_root.join(kind.slug())
}

pub fn mysql_config_path(data_root: &Path) -> PathBuf {
    data_root.join("mysql.ini")
}

pub fn credentials_path(data_root: &Path) -> PathBuf {
    data_root.join("credentials.json")
}

pub fn is_initialized(data_root: &Path, kind: DatabaseKind) -> bool {
    match kind {
        DatabaseKind::Mysql => data_root.join("mysql").join("mysql").is_dir(),
        DatabaseKind::Postgres => data_root.join("postgres").join("PG_VERSION").is_file(),
    }
}

pub fn load_credentials(data_root: &Path) -> DatabaseCredentials {
    storage::load_json(&credentials_path(data_root)).unwrap_or_default()
}

pub fn save_credentials(
    data_root: &Path,
    credentials: &DatabaseCredentials,
) -> Result<(), DatabaseError> {
    storage::save_json(&credentials_path(data_root), credentials)
        .map_err(DatabaseError::CredentialsStore)
}

pub fn log_path(data_root: &Path, kind: DatabaseKind) -> PathBuf {
    data_root.join("logs").join(format!("{}.log", kind.slug()))
}

pub fn tail_log(data_root: &Path, kind: DatabaseKind, max_bytes: Option<usize>) -> String {
    let max_bytes = max_bytes.unwrap_or(LOG_TAIL_BYTES);
    let Ok(bytes) = fs::read(log_path(data_root, kind)) else {
        return String::new();
    };
    let start = bytes.len().saturating_sub(max_bytes);
    String::from_utf8_lossy(&bytes[start..]).to_string()
}

pub fn port_available(port: u16) -> bool {
    TcpListener::bind(("127.0.0.1", port)).is_ok()
}

fn mysql_config_contents(basedir: &Path, datadir: &Path, port: u16) -> String {
    format!(
        "[mysqld]
basedir={}
datadir={}
port={port}
mysqlx=OFF
bind-address=127.0.0.1
",
        path_argument(basedir),
        path_argument(datadir)
    )
}

pub fn rewrite_mysql_config(
    data_root: &Path,
    basedir: &Path,
    datadir: &Path,
    port: u16,
) -> Result<(), DatabaseError> {
    fs::write(
        mysql_config_path(data_root),
        mysql_config_contents(basedir, datadir, port),
    )
    .map_err(io_error(DatabaseKind::Mysql, "writing mysql.ini"))
}

pub fn service_spec(
    kind: DatabaseKind,
    version: &str,
    stack_root: &Path,
    data_root: &Path,
    port: u16,
    credential: &DatabaseCredential,
) -> Result<ServiceProcessSpec, DatabaseError> {
    let component_root = component_dir(stack_root, ComponentKind::from(kind), version);
    let bin_dir = component_root.join("bin");
    let logs_dir = data_root.join("logs");
    fs::create_dir_all(&logs_dir).map_err(io_error(kind, "creating the database log directory"))?;
    let log = log_path(data_root, kind);

    match kind {
        DatabaseKind::Mysql => {
            ensure_binary(&bin_dir.join("mysqld.exe"), kind, version)?;
            ensure_binary(&bin_dir.join("mysqladmin.exe"), kind, version)?;

            let mysqld = bin_dir.join("mysqld.exe");
            let mysqladmin = bin_dir.join("mysqladmin.exe");
            let env = vec![("MYSQL_PWD".to_string(), credential.password.clone())];
            let mysqladmin_args = |verb: &str| {
                vec![
                    "--protocol=tcp".to_string(),
                    "-h127.0.0.1".to_string(),
                    format!("-P{port}"),
                    "-uroot".to_string(),
                    "--connect-timeout=2".to_string(),
                    verb.to_string(),
                ]
            };

            Ok(ServiceProcessSpec {
                executable: mysqld.to_string_lossy().into_owned(),
                args: vec![
                    format!("--defaults-file={}", mysql_config_path(data_root).display()),
                    format!("--port={port}"),
                    "--console".to_string(),
                ],
                working_dir: Some(bin_dir),
                log_path: Some(log),
                graceful_stop: Some(CommandSpec {
                    executable: mysqladmin.to_string_lossy().into_owned(),
                    args: mysqladmin_args("shutdown"),
                    env: env.clone(),
                }),
                health_check: Some(CommandSpec {
                    executable: mysqladmin.to_string_lossy().into_owned(),
                    args: mysqladmin_args("ping"),
                    env,
                }),
            })
        }
        DatabaseKind::Postgres => {
            ensure_binary(&bin_dir.join("postgres.exe"), kind, version)?;
            ensure_binary(&bin_dir.join("pg_ctl.exe"), kind, version)?;
            ensure_binary(&bin_dir.join("pg_isready.exe"), kind, version)?;

            let postgres = bin_dir.join("postgres.exe");
            let pg_ctl = bin_dir.join("pg_ctl.exe");
            let pg_isready = bin_dir.join("pg_isready.exe");
            let data_path = datadir(data_root, kind);

            Ok(ServiceProcessSpec {
                executable: postgres.to_string_lossy().into_owned(),
                args: vec![
                    "-D".to_string(),
                    data_path.to_string_lossy().into_owned(),
                    "-p".to_string(),
                    port.to_string(),
                    "-h".to_string(),
                    "127.0.0.1".to_string(),
                ],
                working_dir: Some(bin_dir),
                log_path: Some(log),
                graceful_stop: Some(CommandSpec {
                    executable: pg_ctl.to_string_lossy().into_owned(),
                    args: vec![
                        "-D".to_string(),
                        data_path.to_string_lossy().into_owned(),
                        "stop".to_string(),
                        "-m".to_string(),
                        "fast".to_string(),
                    ],
                    env: Vec::new(),
                }),
                health_check: Some(CommandSpec {
                    executable: pg_isready.to_string_lossy().into_owned(),
                    args: vec![
                        "-h".to_string(),
                        "127.0.0.1".to_string(),
                        "-p".to_string(),
                        port.to_string(),
                    ],
                    env: Vec::new(),
                }),
            })
        }
    }
}

pub fn generate_password() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}

pub fn initialize_database(
    kind: DatabaseKind,
    stack_root: &Path,
    version: &str,
    data_root: &Path,
    port: u16,
) -> Result<DatabaseCredential, DatabaseError> {
    if is_initialized(data_root, kind) {
        return load_credentials(data_root)
            .get(kind)
            .cloned()
            .ok_or_else(|| DatabaseError::MissingCredential {
                kind,
                data_root: data_root.to_path_buf(),
            });
    }

    let component_root = component_dir(stack_root, ComponentKind::from(kind), version);
    let bin_dir = component_root.join("bin");
    match kind {
        DatabaseKind::Mysql => {
            ensure_binary(&bin_dir.join("mysqld.exe"), kind, version)?;
            ensure_binary(&bin_dir.join("mysqladmin.exe"), kind, version)?;
        }
        DatabaseKind::Postgres => {
            ensure_binary(&bin_dir.join("initdb.exe"), kind, version)?;
        }
    }

    fs::create_dir_all(data_root).map_err(io_error(kind, "creating the data directory"))?;

    let data_path = datadir(data_root, kind);
    if data_path.exists() {
        return Err(DatabaseError::UninitializedDatadir {
            kind,
            path: data_path,
        });
    }
    fs::create_dir_all(&data_path).map_err(io_error(kind, "creating the datadir"))?;

    let _datadir_guard = DatadirGuard {
        path: data_path.clone(),
        data_root: data_root.to_path_buf(),
        kind,
        created: true,
    };

    match kind {
        DatabaseKind::Mysql => {
            initialize_mysql(&bin_dir, &component_root, data_root, &data_path, port)
        }
        DatabaseKind::Postgres => initialize_postgres(&bin_dir, data_root, &data_path, port),
    }
}

fn ensure_binary(path: &Path, kind: DatabaseKind, version: &str) -> Result<(), DatabaseError> {
    if path.is_file() {
        Ok(())
    } else {
        Err(DatabaseError::MissingComponent {
            kind,
            version: version.to_string(),
            path: path.to_path_buf(),
        })
    }
}

fn initialize_mysql(
    bin_dir: &Path,
    basedir: &Path,
    data_root: &Path,
    data_path: &Path,
    port: u16,
) -> Result<DatabaseCredential, DatabaseError> {
    let kind = DatabaseKind::Mysql;
    let mysqld = bin_dir.join("mysqld.exe");
    let mysqladmin = bin_dir.join("mysqladmin.exe");
    let config_path = mysql_config_path(data_root);

    let config = mysql_config_contents(basedir, data_path, port);
    fs::write(&config_path, config).map_err(io_error(kind, "writing mysql.ini"))?;

    let mut initialize = Command::new(&mysqld);
    initialize
        .arg(format!("--defaults-file={}", path_argument(&config_path)))
        .arg("--initialize-insecure")
        .arg("--console");
    let output = run_with_timeout(&mut initialize, INIT_TIMEOUT).map_err(|error| match error {
        ProcessError::Io(source) => DatabaseError::Io {
            kind,
            action: "running mysqld --initialize-insecure",
            source,
        },
        ProcessError::Timeout { stdout, stderr } => DatabaseError::Timeout {
            kind,
            step: "mysqld --initialize-insecure",
            seconds: INIT_TIMEOUT.as_secs(),
            details: failure_details("process did not exit", &stdout, &stderr),
        },
    })?;

    if !output.status.success() {
        return Err(DatabaseError::CommandFailed {
            kind,
            step: "mysqld --initialize-insecure",
            details: failure_details(
                &format!("process exited with {}", output.status),
                &output.stdout,
                &output.stderr,
            ),
        });
    }

    let server_port = reserve_tcp_port().map_err(io_error(kind, "reserving a TCP port"))?;
    let password = generate_password();

    let sql_path = data_root.join("mysql-init.sql");
    let _sql_guard = TempFileGuard {
        path: sql_path.clone(),
    };
    let sql = format!(
        "ALTER USER 'root'@'localhost' IDENTIFIED BY '{password}';\nCREATE USER IF NOT EXISTS 'root'@'127.0.0.1' IDENTIFIED BY '{password}';\nGRANT ALL PRIVILEGES ON *.* TO 'root'@'127.0.0.1' WITH GRANT OPTION;\nFLUSH PRIVILEGES;\n"
    );
    fs::write(&sql_path, sql).map_err(io_error(kind, "writing mysql-init.sql"))?;

    let log_path = data_root.join("mysql-init.log");
    let log = fs::File::create(&log_path).map_err(io_error(kind, "creating mysql-init.log"))?;
    let log_err = log
        .try_clone()
        .map_err(io_error(kind, "preparing mysql-init.log"))?;

    let mut server = Command::new(&mysqld)
        .arg(format!("--defaults-file={}", path_argument(&config_path)))
        .arg(format!("--init-file={}", path_argument(&sql_path)))
        .arg(format!("--port={server_port}"))
        .arg("--console")
        .stdin(Stdio::null())
        .stdout(Stdio::from(log))
        .stderr(Stdio::from(log_err))
        .spawn()
        .map_err(io_error(kind, "starting mysqld"))?;

    let deadline = Instant::now() + SERVER_START_TIMEOUT;
    let mut ready = false;
    loop {
        if let Ok(Some(status)) = server.try_wait() {
            return Err(DatabaseError::CommandFailed {
                kind,
                step: "starting mysqld",
                details: format!(
                    "mysqld exited early with {status}\n{}",
                    read_log_tail(&log_path)
                ),
            });
        }

        let mut ping = Command::new(&mysqladmin);
        ping.arg("--protocol=tcp")
            .arg("-h127.0.0.1")
            .arg(format!("-P{server_port}"))
            .arg("-uroot")
            .arg("--connect-timeout=2")
            .arg("ping")
            .env("MYSQL_PWD", &password);
        if let Ok(output) = run_with_timeout(&mut ping, PROBE_TIMEOUT)
            && output.status.success()
        {
            ready = true;
            break;
        }

        if Instant::now() >= deadline {
            break;
        }
        thread::sleep(Duration::from_millis(500));
    }

    if !ready {
        terminate_child(&mut server);
        return Err(DatabaseError::Timeout {
            kind,
            step: "waiting for mysqld to accept connections",
            seconds: SERVER_START_TIMEOUT.as_secs(),
            details: read_log_tail(&log_path),
        });
    }

    let mut shutdown = Command::new(&mysqladmin);
    shutdown
        .arg("--protocol=tcp")
        .arg("-h127.0.0.1")
        .arg(format!("-P{server_port}"))
        .arg("-uroot")
        .arg("--connect-timeout=2")
        .arg("shutdown")
        .env("MYSQL_PWD", &password);
    let _ = run_with_timeout(&mut shutdown, PROBE_TIMEOUT);

    if !wait_for_child_exit(&mut server, SERVER_STOP_TIMEOUT) {
        terminate_child(&mut server);
    }

    if !is_initialized(data_root, kind) {
        return Err(DatabaseError::CommandFailed {
            kind,
            step: "verifying the data directory",
            details: format!("{} was not created", data_path.join("mysql").display()),
        });
    }

    let credential = DatabaseCredential {
        username: "root".to_string(),
        password,
        port,
    };
    store_credential(data_root, kind, &credential)?;
    Ok(credential)
}

fn initialize_postgres(
    bin_dir: &Path,
    data_root: &Path,
    data_path: &Path,
    port: u16,
) -> Result<DatabaseCredential, DatabaseError> {
    let kind = DatabaseKind::Postgres;
    let initdb = bin_dir.join("initdb.exe");
    let password = generate_password();

    let password_path = data_root.join(format!(
        ".pg-password-{}.tmp",
        uuid::Uuid::new_v4().simple()
    ));
    let _password_guard = TempFileGuard {
        path: password_path.clone(),
    };
    fs::write(&password_path, password.as_bytes())
        .map_err(io_error(kind, "writing the temporary password file"))?;

    let mut command = Command::new(&initdb);
    command
        .arg("-D")
        .arg(data_path)
        .arg("-U")
        .arg("postgres")
        .arg("-A")
        .arg("scram-sha-256")
        .arg(format!("--pwfile={}", password_path.display()))
        .arg("--encoding=UTF8")
        .arg("--no-locale");
    let output = run_with_timeout(&mut command, INIT_TIMEOUT).map_err(|error| match error {
        ProcessError::Io(source) => DatabaseError::Io {
            kind,
            action: "running initdb",
            source,
        },
        ProcessError::Timeout { stdout, stderr } => DatabaseError::Timeout {
            kind,
            step: "initdb",
            seconds: INIT_TIMEOUT.as_secs(),
            details: failure_details("process did not exit", &stdout, &stderr),
        },
    })?;

    if !output.status.success() {
        return Err(DatabaseError::CommandFailed {
            kind,
            step: "initdb",
            details: failure_details(
                &format!("process exited with {}", output.status),
                &output.stdout,
                &output.stderr,
            ),
        });
    }

    if !is_initialized(data_root, kind) {
        return Err(DatabaseError::CommandFailed {
            kind,
            step: "verifying the data directory",
            details: format!("{} was not created", data_path.join("PG_VERSION").display()),
        });
    }

    let credential = DatabaseCredential {
        username: "postgres".to_string(),
        password,
        port,
    };
    store_credential(data_root, kind, &credential)?;
    Ok(credential)
}

fn store_credential(
    data_root: &Path,
    kind: DatabaseKind,
    credential: &DatabaseCredential,
) -> Result<(), DatabaseError> {
    let mut credentials = load_credentials(data_root);
    credentials.set(kind, credential.clone());
    save_credentials(data_root, &credentials)
}

fn path_argument(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn io_error(kind: DatabaseKind, action: &'static str) -> impl FnOnce(io::Error) -> DatabaseError {
    move |source| DatabaseError::Io {
        kind,
        action,
        source,
    }
}

fn reserve_tcp_port() -> io::Result<u16> {
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    let port = listener.local_addr()?.port();
    drop(listener);
    Ok(port)
}

fn wait_for_child_exit(child: &mut process::Child, timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => return true,
            Ok(None) => {
                if Instant::now() >= deadline {
                    return false;
                }
                thread::sleep(Duration::from_millis(200));
            }
            Err(_) => return false,
        }
    }
}

fn terminate_child(child: &mut process::Child) {
    let _ = child.kill();
    let _ = child.wait();
}

struct CommandOutput {
    status: process::ExitStatus,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

enum ProcessError {
    Io(io::Error),
    Timeout { stdout: Vec<u8>, stderr: Vec<u8> },
}

fn run_with_timeout(
    command: &mut Command,
    timeout: Duration,
) -> Result<CommandOutput, ProcessError> {
    command.stdin(Stdio::null());
    command.stdout(Stdio::piped());
    command.stderr(Stdio::piped());

    let mut child = command.spawn().map_err(ProcessError::Io)?;
    let stdout = child.stdout.take().map(read_pipe);
    let stderr = child.stderr.take().map(read_pipe);

    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    break None;
                }
                thread::sleep(Duration::from_millis(50));
            }
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(ProcessError::Io(error));
            }
        }
    };

    let stdout = join_pipe(stdout);
    let stderr = join_pipe(stderr);

    match status {
        Some(status) => Ok(CommandOutput {
            status,
            stdout,
            stderr,
        }),
        None => Err(ProcessError::Timeout { stdout, stderr }),
    }
}

fn read_pipe(mut pipe: impl Read + Send + 'static) -> thread::JoinHandle<Vec<u8>> {
    thread::spawn(move || {
        let mut buffer = Vec::new();
        let _ = pipe.read_to_end(&mut buffer);
        buffer
    })
}

fn join_pipe(handle: Option<thread::JoinHandle<Vec<u8>>>) -> Vec<u8> {
    handle
        .map(|handle| handle.join().unwrap_or_default())
        .unwrap_or_default()
}

fn failure_details(summary: &str, stdout: &[u8], stderr: &[u8]) -> String {
    let mut details = summary.to_string();
    let stdout = output_tail(stdout);
    let stderr = output_tail(stderr);
    if !stdout.is_empty() {
        details.push_str("\nstdout: ");
        details.push_str(&stdout);
    }
    if !stderr.is_empty() {
        details.push_str("\nstderr: ");
        details.push_str(&stderr);
    }
    details
}

fn output_tail(bytes: &[u8]) -> String {
    let start = bytes.len().saturating_sub(ERROR_TAIL_BYTES);
    String::from_utf8_lossy(&bytes[start..]).trim().to_string()
}

fn read_log_tail(path: &Path) -> String {
    fs::read(path)
        .map(|bytes| output_tail(&bytes))
        .unwrap_or_default()
}

struct TempFileGuard {
    path: PathBuf,
}

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

struct DatadirGuard {
    path: PathBuf,
    data_root: PathBuf,
    kind: DatabaseKind,
    created: bool,
}

impl Drop for DatadirGuard {
    fn drop(&mut self) {
        if self.created && !is_initialized(&self.data_root, self.kind) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn credential(username: &str, password: &str, port: u16) -> DatabaseCredential {
        DatabaseCredential {
            username: username.to_string(),
            password: password.to_string(),
            port,
        }
    }

    #[test]
    fn detects_initialized_datadirs_for_both_kinds() {
        let root = tempfile::tempdir().unwrap();

        assert!(!is_initialized(root.path(), DatabaseKind::Mysql));
        assert!(!is_initialized(root.path(), DatabaseKind::Postgres));

        fs::create_dir_all(root.path().join("mysql")).unwrap();
        assert!(!is_initialized(root.path(), DatabaseKind::Mysql));

        fs::create_dir_all(root.path().join("mysql").join("mysql")).unwrap();
        assert!(is_initialized(root.path(), DatabaseKind::Mysql));
        assert!(!is_initialized(root.path(), DatabaseKind::Postgres));

        fs::create_dir_all(root.path().join("postgres")).unwrap();
        fs::write(root.path().join("postgres").join("PG_VERSION"), "18").unwrap();
        assert!(is_initialized(root.path(), DatabaseKind::Postgres));
    }

    #[test]
    fn credentials_round_trip_and_isolate_kinds() {
        let root = tempfile::tempdir().unwrap();
        let mysql = credential("root", "mysql-secret", 3306);

        let mut credentials = load_credentials(root.path());
        assert!(credentials.mysql.is_none());
        assert!(credentials.postgres.is_none());

        credentials.set(DatabaseKind::Mysql, mysql.clone());
        save_credentials(root.path(), &credentials).unwrap();

        let loaded = load_credentials(root.path());
        assert_eq!(loaded.get(DatabaseKind::Mysql), Some(&mysql));
        assert!(loaded.get(DatabaseKind::Postgres).is_none());

        let postgres = credential("postgres", "postgres-secret", 5432);
        let mut loaded = loaded;
        loaded.set(DatabaseKind::Postgres, postgres.clone());
        save_credentials(root.path(), &loaded).unwrap();

        let loaded = load_credentials(root.path());
        assert_eq!(loaded.get(DatabaseKind::Mysql), Some(&mysql));
        assert_eq!(loaded.get(DatabaseKind::Postgres), Some(&postgres));

        let raw = fs::read_to_string(credentials_path(root.path())).unwrap();
        let json: serde_json::Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(json["mysql"]["username"], "root");
        assert_eq!(json["postgres"]["username"], "postgres");
        assert!(raw.contains("\n  \"mysql\""));
    }

    #[test]
    fn generated_password_is_32_hex_characters() {
        let password = generate_password();
        assert_eq!(password.len(), 32);
        assert!(password.bytes().all(|byte| byte.is_ascii_hexdigit()));
        assert_ne!(password, generate_password());
    }

    #[test]
    fn initialized_without_credentials_reports_missing_credentials() {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir_all(root.path().join("mysql").join("mysql")).unwrap();

        let error = initialize_database(
            DatabaseKind::Mysql,
            root.path(),
            "8.4.13.1",
            root.path(),
            3306,
        )
        .unwrap_err();
        assert!(matches!(
            error,
            DatabaseError::MissingCredential {
                kind: DatabaseKind::Mysql,
                ..
            }
        ));
    }

    #[test]
    fn missing_binaries_are_rejected_before_creating_datadirs() {
        let stack = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();

        let error = initialize_database(
            DatabaseKind::Mysql,
            stack.path(),
            "8.4.13.1",
            data.path(),
            3306,
        )
        .unwrap_err();
        assert!(matches!(
            error,
            DatabaseError::MissingComponent {
                kind: DatabaseKind::Mysql,
                ..
            }
        ));
        assert!(!datadir(data.path(), DatabaseKind::Mysql).exists());

        let error = initialize_database(
            DatabaseKind::Postgres,
            stack.path(),
            "18.7",
            data.path(),
            5432,
        )
        .unwrap_err();
        assert!(matches!(
            error,
            DatabaseError::MissingComponent {
                kind: DatabaseKind::Postgres,
                ..
            }
        ));
        assert!(!datadir(data.path(), DatabaseKind::Postgres).exists());
    }

    #[test]
    fn preexisting_uninitialized_datadirs_are_preserved() {
        let stack = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();

        let mysql_bin = stack.path().join("mysql").join("8.4.13.1").join("bin");
        fs::create_dir_all(&mysql_bin).unwrap();
        fs::write(mysql_bin.join("mysqld.exe"), b"").unwrap();
        fs::write(mysql_bin.join("mysqladmin.exe"), b"").unwrap();
        let mysql_data = datadir(data.path(), DatabaseKind::Mysql);
        fs::create_dir_all(&mysql_data).unwrap();
        fs::write(mysql_data.join("keep.txt"), b"keep").unwrap();

        let error = initialize_database(
            DatabaseKind::Mysql,
            stack.path(),
            "8.4.13.1",
            data.path(),
            3306,
        )
        .unwrap_err();
        assert!(matches!(
            error,
            DatabaseError::UninitializedDatadir {
                kind: DatabaseKind::Mysql,
                ..
            }
        ));
        assert_eq!(fs::read(mysql_data.join("keep.txt")).unwrap(), b"keep");

        let postgres_bin = stack.path().join("postgres").join("18.7").join("bin");
        fs::create_dir_all(&postgres_bin).unwrap();
        fs::write(postgres_bin.join("initdb.exe"), b"").unwrap();
        let postgres_data = datadir(data.path(), DatabaseKind::Postgres);
        fs::create_dir_all(&postgres_data).unwrap();
        fs::write(postgres_data.join("keep.txt"), b"keep").unwrap();

        let error = initialize_database(
            DatabaseKind::Postgres,
            stack.path(),
            "18.7",
            data.path(),
            5432,
        )
        .unwrap_err();
        assert!(matches!(
            error,
            DatabaseError::UninitializedDatadir {
                kind: DatabaseKind::Postgres,
                ..
            }
        ));
        assert_eq!(fs::read(postgres_data.join("keep.txt")).unwrap(), b"keep");
    }

    fn write_fake_binaries(stack: &Path, kind: DatabaseKind, version: &str) {
        let bin = component_dir(stack, ComponentKind::from(kind), version).join("bin");
        fs::create_dir_all(&bin).unwrap();
        let names: &[&str] = match kind {
            DatabaseKind::Mysql => &["mysqld.exe", "mysqladmin.exe"],
            DatabaseKind::Postgres => &["postgres.exe", "pg_ctl.exe", "pg_isready.exe"],
        };
        for name in names {
            fs::write(bin.join(name), b"").unwrap();
        }
    }

    #[test]
    fn rewrite_mysql_config_uses_port_and_disables_x_plugin() {
        let root = tempfile::tempdir().unwrap();
        let basedir = Path::new(r"C:\stack\mysql\8.4.13.1");
        let data_path = datadir(root.path(), DatabaseKind::Mysql);

        rewrite_mysql_config(root.path(), basedir, &data_path, 3307).unwrap();

        let contents = fs::read_to_string(mysql_config_path(root.path())).unwrap();
        assert!(contents.contains("basedir=C:/stack/mysql/8.4.13.1"));
        assert!(contents.contains("port=3307"));
        assert!(contents.contains("mysqlx=OFF"));
        assert!(!contents.contains("mysqlx_port"));
        assert!(contents.contains("bind-address=127.0.0.1"));
    }

    #[test]
    fn mysql_service_spec_contains_port_paths_and_credentials() {
        let stack = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        write_fake_binaries(stack.path(), DatabaseKind::Mysql, "8.4.13.1");
        let credential = credential("root", "secret", 3307);

        let spec = service_spec(
            DatabaseKind::Mysql,
            "8.4.13.1",
            stack.path(),
            data.path(),
            3307,
            &credential,
        )
        .unwrap();

        let expected_bin =
            component_dir(stack.path(), ComponentKind::Mysql, "8.4.13.1").join("bin");
        let expected_defaults = format!(
            "--defaults-file={}",
            mysql_config_path(data.path()).display()
        );

        assert!(spec.executable.ends_with("mysqld.exe"));
        assert!(spec.args.contains(&expected_defaults));
        assert!(spec.args.contains(&"--port=3307".to_string()));
        assert!(spec.args.contains(&"--console".to_string()));
        assert_eq!(spec.working_dir.as_deref(), Some(expected_bin.as_path()));
        assert_eq!(
            spec.log_path,
            Some(log_path(data.path(), DatabaseKind::Mysql))
        );
        assert!(
            log_path(data.path(), DatabaseKind::Mysql)
                .parent()
                .unwrap()
                .is_dir()
        );

        let stop = spec.graceful_stop.unwrap();
        assert!(stop.executable.ends_with("mysqladmin.exe"));
        assert!(stop.args.contains(&"-P3307".to_string()));
        assert!(stop.args.contains(&"shutdown".to_string()));
        assert_eq!(
            stop.env,
            vec![("MYSQL_PWD".to_string(), "secret".to_string())]
        );

        let health = spec.health_check.unwrap();
        assert!(health.args.contains(&"ping".to_string()));
        assert_eq!(
            health.env,
            vec![("MYSQL_PWD".to_string(), "secret".to_string())]
        );
    }

    #[test]
    fn postgres_service_spec_contains_datadir_and_port() {
        let stack = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        write_fake_binaries(stack.path(), DatabaseKind::Postgres, "18.7");
        let credential = credential("postgres", "secret", 5433);

        let spec = service_spec(
            DatabaseKind::Postgres,
            "18.7",
            stack.path(),
            data.path(),
            5433,
            &credential,
        )
        .unwrap();

        let data_path = datadir(data.path(), DatabaseKind::Postgres);
        assert!(spec.executable.ends_with("postgres.exe"));
        assert!(spec.args.contains(&"-D".to_string()));
        assert!(
            spec.args
                .contains(&data_path.to_string_lossy().into_owned())
        );
        assert!(spec.args.contains(&"-p".to_string()));
        assert!(spec.args.contains(&"5433".to_string()));
        assert!(spec.args.contains(&"127.0.0.1".to_string()));
        assert_eq!(
            spec.log_path,
            Some(log_path(data.path(), DatabaseKind::Postgres))
        );

        let stop = spec.graceful_stop.unwrap();
        assert!(stop.executable.ends_with("pg_ctl.exe"));
        assert!(stop.args.contains(&"stop".to_string()));
        assert!(stop.args.contains(&"-m".to_string()));
        assert!(stop.args.contains(&"fast".to_string()));

        let health = spec.health_check.unwrap();
        assert!(health.executable.ends_with("pg_isready.exe"));
        assert!(health.args.contains(&"5433".to_string()));
    }

    #[test]
    fn service_spec_requires_component_binaries() {
        let stack = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let credential = credential("root", "secret", 3306);

        let error = service_spec(
            DatabaseKind::Mysql,
            "8.4.13.1",
            stack.path(),
            data.path(),
            3306,
            &credential,
        )
        .unwrap_err();

        assert!(matches!(
            error,
            DatabaseError::MissingComponent {
                kind: DatabaseKind::Mysql,
                ..
            }
        ));
    }

    #[test]
    fn tail_log_reads_last_bytes_and_missing_files() {
        let root = tempfile::tempdir().unwrap();
        let path = log_path(root.path(), DatabaseKind::Postgres);
        assert_eq!(tail_log(root.path(), DatabaseKind::Postgres, None), "");

        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, b"hello world").unwrap();

        assert_eq!(
            tail_log(root.path(), DatabaseKind::Postgres, Some(5)),
            "world"
        );
        assert_eq!(
            tail_log(root.path(), DatabaseKind::Postgres, None),
            "hello world"
        );

        let mut bytes = b"ok".to_vec();
        bytes.push(0xff);
        bytes.push(b'!');
        fs::write(&path, &bytes).unwrap();
        let tail = tail_log(root.path(), DatabaseKind::Postgres, None);
        assert!(tail.starts_with("ok"));
        assert!(tail.ends_with('!'));

        fs::write(&path, "a".repeat(LOG_TAIL_BYTES + 100)).unwrap();
        assert_eq!(
            tail_log(root.path(), DatabaseKind::Postgres, None).len(),
            LOG_TAIL_BYTES
        );
    }

    #[test]
    fn detects_ports_in_use() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();

        assert!(!port_available(port));
        drop(listener);
        assert!(port_available(port));
    }

    #[test]
    fn database_status_entry_serializes_contract_shape() {
        let entry = DatabaseStatusEntry {
            kind: DatabaseKind::Mysql,
            installed: true,
            version: Some("8.4.13.1".to_string()),
            initialized: true,
            credential: Some(credential("root", "secret", 3306)),
            port: 3306,
            status: ServiceStatus::Stopped,
            pid: None,
        };

        let json = serde_json::to_string(&entry).unwrap();
        assert!(json.contains("\"kind\":\"mysql\""));
        assert!(json.contains("\"initialized\":true"));
        assert!(json.contains("\"port\":3306"));
        assert!(json.contains("\"status\":\"stopped\""));
        assert!(json.contains("\"pid\":null"));
    }
}
