use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use serde::Serialize;

use localserver_core::config::{AppConfig, PHP_VERSIONS};
use localserver_core::database::{
    self, DatabaseCredential, DatabaseKind, DatabaseProvisioning, DatabaseStatus,
    DatabaseStatusEntry,
};
use localserver_core::domain::service::{
    ServiceId, ServiceSnapshot, ServiceStatus, default_services,
};
use localserver_core::domain::site::{
    NewSiteInput, Site, WebServer, normalize_site_name, site_domain,
};
use localserver_core::download::{ComponentKind, embedded_manifest};
use localserver_core::process::{ProcessStatus, ProcessSupervisor};
use localserver_core::stack::{component_dir, is_installed};
use localserver_core::storage;

const DATABASE_START_TIMEOUT: Duration = Duration::from_secs(30);
const DATABASE_HEALTH_INTERVAL: Duration = Duration::from_millis(500);
const LOG_TAIL_BYTES: usize = 4_000;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSnapshot {
    pub version: String,
    pub data_dir: String,
    pub tld: String,
    pub http_port: u16,
    pub https_port: u16,
    pub php_versions: Vec<String>,
    pub services: Vec<ServiceSnapshot>,
    pub sites: Vec<Site>,
}

pub struct AppState {
    data_dir: PathBuf,
    config: Mutex<AppConfig>,
    services: Mutex<Vec<ServiceSnapshot>>,
    sites: Mutex<Vec<Site>>,
    databases: Mutex<HashMap<DatabaseKind, Arc<ProcessSupervisor>>>,
}

#[derive(Debug, Clone)]
pub struct DatabaseRuntime {
    pub version: String,
    pub port: u16,
    pub credential: DatabaseCredential,
}

impl AppState {
    pub fn bootstrap() -> Self {
        let _ = storage::ensure_layout();
        let data_dir = storage::data_dir();
        let config: AppConfig =
            storage::load_json(&data_dir.join("config.json")).unwrap_or_default();
        let sites: Vec<Site> =
            storage::load_json(&data_dir.join("sites.json")).unwrap_or_else(|| vec![seed_site()]);

        Self {
            data_dir,
            config: Mutex::new(config),
            services: Mutex::new(default_services()),
            sites: Mutex::new(sites),
            databases: Mutex::new(HashMap::new()),
        }
    }

    pub fn snapshot(&self) -> AppSnapshot {
        let config = self
            .config
            .lock()
            .map(|value| value.clone())
            .unwrap_or_default();
        let services = self
            .services
            .lock()
            .map(|value| value.clone())
            .unwrap_or_default();
        let sites = self
            .sites
            .lock()
            .map(|value| value.clone())
            .unwrap_or_default();

        AppSnapshot {
            version: env!("CARGO_PKG_VERSION").to_string(),
            data_dir: self.data_dir.display().to_string(),
            tld: config.tld,
            http_port: config.http_port,
            https_port: config.https_port,
            php_versions: PHP_VERSIONS
                .iter()
                .map(|version| version.to_string())
                .collect(),
            services,
            sites,
        }
    }

    pub fn add_site(&self, input: NewSiteInput) -> Result<AppSnapshot, String> {
        let name = normalize_site_name(&input.name)?;

        if !PHP_VERSIONS.contains(&input.php_version.as_str()) {
            return Err(format!("unsupported PHP version: {}", input.php_version));
        }

        let tld = self
            .config
            .lock()
            .map(|value| value.tld.clone())
            .unwrap_or_else(|_| "test".to_string());

        {
            let mut sites = self.sites.lock().map_err(|_| "site store is unavailable")?;

            if sites.iter().any(|site| site.name == name) {
                return Err(format!("a site named {name} already exists"));
            }

            sites.push(Site {
                id: name.clone(),
                name: name.clone(),
                domain: site_domain(&name, &tld),
                path: format!("www/{name}"),
                php_version: input.php_version,
                web_server: input.web_server,
                ssl: true,
            });
        }

        self.persist_sites()?;
        Ok(self.snapshot())
    }

    pub fn remove_site(&self, id: &str) -> Result<AppSnapshot, String> {
        {
            let mut sites = self.sites.lock().map_err(|_| "site store is unavailable")?;
            let before = sites.len();
            sites.retain(|site| site.id != id);

            if sites.len() == before {
                return Err(format!("site {id} was not found"));
            }
        }

        self.persist_sites()?;
        Ok(self.snapshot())
    }

    pub fn set_service_status(
        &self,
        id: ServiceId,
        status: ServiceStatus,
    ) -> Result<AppSnapshot, String> {
        {
            let mut services = self
                .services
                .lock()
                .map_err(|_| "service store is unavailable")?;
            let service = services
                .iter_mut()
                .find(|service| service.id == id)
                .ok_or_else(|| format!("service {id:?} was not found"))?;
            service.status = status;
        }

        Ok(self.snapshot())
    }

    pub fn database_port(&self, kind: DatabaseKind) -> u16 {
        let defaults = AppConfig::default();
        match self.config.lock() {
            Ok(config) => match kind {
                DatabaseKind::Mysql => config.mysql_port,
                DatabaseKind::Postgres => config.postgres_port,
            },
            Err(_) => match kind {
                DatabaseKind::Mysql => defaults.mysql_port,
                DatabaseKind::Postgres => defaults.postgres_port,
            },
        }
    }

    pub fn set_database_port(&self, kind: DatabaseKind, port: u16) -> Result<(), String> {
        let config = {
            let mut config = self
                .config
                .lock()
                .map_err(|_| "config store is unavailable")?;
            match kind {
                DatabaseKind::Mysql => config.mysql_port = port,
                DatabaseKind::Postgres => config.postgres_port = port,
            }
            config.clone()
        };

        storage::save_json(&self.data_dir.join("config.json"), &config)
    }

    pub fn database_status(&self) -> Result<DatabaseStatus, String> {
        let manifest = embedded_manifest().map_err(|error| error.to_string())?;
        let stack_root = storage::stack_dir();
        let credentials = database::load_credentials(&self.data_dir);
        let ports = [
            (DatabaseKind::Mysql, self.database_port(DatabaseKind::Mysql)),
            (
                DatabaseKind::Postgres,
                self.database_port(DatabaseKind::Postgres),
            ),
        ];
        let databases = self
            .databases
            .lock()
            .map_err(|_| "database supervisor store is unavailable")?;

        let entries = ports
            .into_iter()
            .map(|(kind, port)| {
                let installed_version = manifest
                    .components
                    .iter()
                    .find(|component| {
                        component.kind == ComponentKind::from(kind)
                            && is_installed(&stack_root, component)
                    })
                    .map(|component| component.version.clone());
                let (status, pid) = match databases.get(&kind) {
                    Some(supervisor) => {
                        let state = supervisor.state();
                        (service_status_from_process(state.status), state.pid)
                    }
                    None => (ServiceStatus::Stopped, None),
                };

                DatabaseStatusEntry {
                    kind,
                    installed: installed_version.is_some(),
                    version: installed_version,
                    initialized: database::is_initialized(&self.data_dir, kind),
                    credential: credentials.get(kind).cloned(),
                    port,
                    status,
                    pid,
                }
            })
            .collect();

        Ok(DatabaseStatus { databases: entries })
    }

    pub fn start_database(&self, kind: DatabaseKind) -> Result<DatabaseStatus, String> {
        let stack_root = storage::stack_dir();
        let data_root = self.data_dir.clone();

        let version = self
            .installed_version(kind)?
            .ok_or_else(|| format!("{kind} is not installed"))?;

        if !database::is_initialized(&data_root, kind) {
            return Err(format!("{kind} is not initialized"));
        }

        let credential = database::load_credentials(&data_root)
            .get(kind)
            .cloned()
            .ok_or_else(|| format!("{kind} credentials are missing; re-initialize the database"))?;

        let port = self.database_port(kind);

        let already_running = {
            let databases = self
                .databases
                .lock()
                .map_err(|_| "database supervisor store is unavailable")?;
            databases
                .get(&kind)
                .map(|supervisor| {
                    matches!(
                        supervisor.state().status,
                        ProcessStatus::Starting | ProcessStatus::Running
                    )
                })
                .unwrap_or(false)
        };
        if already_running {
            return self.database_status();
        }

        if !database::port_available(port) {
            return Err(format!("port {port} is already in use"));
        }

        let spec =
            database::service_spec(kind, &version, &stack_root, &data_root, port, &credential)
                .map_err(|error| error.to_string())?;
        let supervisor = Arc::new(
            ProcessSupervisor::new(spec).with_stop_timeout(database::SERVICE_STOP_TIMEOUT),
        );

        {
            let mut databases = self
                .databases
                .lock()
                .map_err(|_| "database supervisor store is unavailable")?;
            databases.insert(kind, supervisor.clone());
        }

        if let Err(error) = supervisor.start() {
            let _ = supervisor.stop();
            return Err(format!(
                "failed to start {kind}: {error}{}",
                log_suffix(&data_root, kind, &credential)
            ));
        }

        let deadline = Instant::now() + DATABASE_START_TIMEOUT;
        loop {
            let state = supervisor.state();
            if state.status != ProcessStatus::Running {
                let _ = supervisor.stop();
                let details = state
                    .last_error
                    .unwrap_or_else(|| format!("process is {:?}", state.status));
                return Err(format!(
                    "{kind} failed during startup: {details}{}",
                    log_suffix(&data_root, kind, &credential)
                ));
            }

            match supervisor.health_check() {
                Ok(None) => break,
                Ok(Some(exit)) if exit.success => break,
                Ok(Some(_)) | Err(_) => {}
            }

            if Instant::now() >= deadline {
                let _ = supervisor.stop();
                return Err(format!(
                    "{kind} did not become healthy within {}s{}",
                    DATABASE_START_TIMEOUT.as_secs(),
                    log_suffix(&data_root, kind, &credential)
                ));
            }
            thread::sleep(DATABASE_HEALTH_INTERVAL);
        }

        self.database_status()
    }

    pub fn stop_database(&self, kind: DatabaseKind) -> Result<DatabaseStatus, String> {
        let supervisor = {
            let databases = self
                .databases
                .lock()
                .map_err(|_| "database supervisor store is unavailable")?;
            databases.get(&kind).cloned()
        };

        if let Some(supervisor) = supervisor {
            supervisor
                .stop()
                .map_err(|error| format!("failed to stop {kind}: {error}"))?;
        }

        self.database_status()
    }

    pub fn update_database_port(
        &self,
        kind: DatabaseKind,
        port: u16,
    ) -> Result<DatabaseStatus, String> {
        if port == 0 {
            return Err("database port must be greater than 0".to_string());
        }

        let config = self
            .config
            .lock()
            .map(|config| config.clone())
            .map_err(|_| "config store is unavailable")?;
        let other_kind = match kind {
            DatabaseKind::Mysql => DatabaseKind::Postgres,
            DatabaseKind::Postgres => DatabaseKind::Mysql,
        };
        let other_port = match other_kind {
            DatabaseKind::Mysql => config.mysql_port,
            DatabaseKind::Postgres => config.postgres_port,
        };

        if port == other_port {
            return Err(format!("port {port} is already assigned to {other_kind}"));
        }
        if port == config.http_port || port == config.https_port {
            return Err(format!("port {port} is already used by the web server"));
        }

        {
            let databases = self
                .databases
                .lock()
                .map_err(|_| "database supervisor store is unavailable")?;
            if let Some(supervisor) = databases.get(&kind) {
                let status = supervisor.state().status;
                if matches!(
                    status,
                    ProcessStatus::Starting | ProcessStatus::Running | ProcessStatus::Stopping
                ) {
                    return Err(format!("stop {kind} before changing its port"));
                }
            }
        }

        if !database::port_available(port) {
            return Err(format!("port {port} is already in use"));
        }

        let initialized = database::is_initialized(&self.data_dir, kind);
        let mysql_basedir = if initialized && kind == DatabaseKind::Mysql {
            let version = self.installed_version(kind)?.ok_or_else(|| {
                "cannot update MySQL configuration because MySQL is not installed".to_string()
            })?;
            Some(component_dir(
                &storage::stack_dir(),
                ComponentKind::Mysql,
                &version,
            ))
        } else {
            None
        };

        self.set_database_port(kind, port)?;

        if initialized {
            if let Some(basedir) = mysql_basedir {
                let data_path = database::datadir(&self.data_dir, kind);
                database::rewrite_mysql_config(&self.data_dir, &basedir, &data_path, port)
                    .map_err(|error| error.to_string())?;
            }

            let mut credentials = database::load_credentials(&self.data_dir);
            if let Some(credential) = credentials.get(kind).cloned() {
                credentials.set(kind, DatabaseCredential { port, ..credential });
                database::save_credentials(&self.data_dir, &credentials)
                    .map_err(|error| error.to_string())?;
            }
        }

        self.database_status()
    }

    pub fn database_log(&self, kind: DatabaseKind, max_bytes: Option<usize>) -> String {
        database::tail_log(&self.data_dir, kind, max_bytes)
    }

    pub fn database_provisioning(&self) -> DatabaseProvisioning {
        database::load_provisioning(&self.data_dir)
    }

    pub fn database_runtime(&self, kind: DatabaseKind) -> Result<DatabaseRuntime, String> {
        let version = self
            .installed_version(kind)?
            .ok_or_else(|| format!("{kind} is not installed"))?;
        let credential = database::load_credentials(&self.data_dir)
            .get(kind)
            .cloned()
            .ok_or_else(|| format!("{kind} credentials are missing; re-initialize the database"))?;
        let port = self.database_port(kind);

        let running = {
            let databases = self
                .databases
                .lock()
                .map_err(|_| "database supervisor store is unavailable")?;
            databases
                .get(&kind)
                .map(|supervisor| matches!(supervisor.state().status, ProcessStatus::Running))
                .unwrap_or(false)
        };

        if !running {
            return Err(format!("{kind} is not running; start the database first"));
        }

        Ok(DatabaseRuntime {
            version,
            port,
            credential,
        })
    }

    pub fn create_database(
        &self,
        kind: DatabaseKind,
        database_name: &str,
        username: Option<&str>,
    ) -> Result<DatabaseProvisioning, String> {
        let username = database::resolve_username(database_name, username);

        database::validate_identifier("database", database_name)
            .map_err(|error| error.to_string())?;
        database::validate_identifier("username", &username).map_err(|error| error.to_string())?;

        let runtime = self.database_runtime(kind)?;

        let mut provisioning = database::load_provisioning(&self.data_dir);
        database::ensure_provisioning_available(kind, &provisioning, database_name, &username)
            .map_err(|error| error.to_string())?;

        let entry = database::provision_database_version(
            kind,
            &storage::stack_dir(),
            &runtime.version,
            &self.data_dir,
            runtime.port,
            &runtime.credential,
            database_name,
            &username,
        )
        .map_err(|error| error.to_string())?;

        provisioning.push(kind, entry);
        database::save_provisioning(&self.data_dir, &provisioning)
            .map_err(|error| error.to_string())?;

        Ok(provisioning)
    }

    fn installed_version(&self, kind: DatabaseKind) -> Result<Option<String>, String> {
        let manifest = embedded_manifest().map_err(|error| error.to_string())?;
        let stack_root = storage::stack_dir();

        Ok(manifest
            .components
            .iter()
            .find(|component| {
                component.kind == ComponentKind::from(kind) && is_installed(&stack_root, component)
            })
            .map(|component| component.version.clone()))
    }

    fn persist_sites(&self) -> Result<(), String> {
        let sites = self
            .sites
            .lock()
            .map_err(|_| "site store is unavailable")?
            .clone();
        storage::save_json(&self.data_dir.join("sites.json"), &sites)
    }
}

fn service_status_from_process(status: ProcessStatus) -> ServiceStatus {
    match status {
        ProcessStatus::Starting => ServiceStatus::Starting,
        ProcessStatus::Running => ServiceStatus::Running,
        ProcessStatus::Error => ServiceStatus::Error,
        ProcessStatus::Stopped | ProcessStatus::Stopping => ServiceStatus::Stopped,
    }
}

fn log_suffix(data_root: &Path, kind: DatabaseKind, credential: &DatabaseCredential) -> String {
    let tail = database::tail_log(data_root, kind, Some(LOG_TAIL_BYTES));
    if tail.trim().is_empty() {
        return String::new();
    }

    let tail = if credential.password.is_empty() {
        tail
    } else {
        tail.replace(&credential.password, "[redacted]")
    };
    format!("\n{tail}")
}

fn seed_site() -> Site {
    Site {
        id: "welcome".to_string(),
        name: "welcome".to_string(),
        domain: "welcome.test".to_string(),
        path: "www/welcome".to_string(),
        php_version: "8.4".to_string(),
        web_server: WebServer::Nginx,
        ssl: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_process_statuses_to_service_statuses() {
        assert_eq!(
            service_status_from_process(ProcessStatus::Starting),
            ServiceStatus::Starting
        );
        assert_eq!(
            service_status_from_process(ProcessStatus::Running),
            ServiceStatus::Running
        );
        assert_eq!(
            service_status_from_process(ProcessStatus::Stopping),
            ServiceStatus::Stopped
        );
        assert_eq!(
            service_status_from_process(ProcessStatus::Stopped),
            ServiceStatus::Stopped
        );
        assert_eq!(
            service_status_from_process(ProcessStatus::Error),
            ServiceStatus::Error
        );
    }
}
