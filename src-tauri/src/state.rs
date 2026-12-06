use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use serde::Serialize;

use localserver_core::config::{AppConfig, PHP_VERSIONS, load_config};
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
use localserver_core::web::{self, PhpPoolInfo, WebServiceInfo, WebServiceKind, WebStatus};

const DATABASE_START_TIMEOUT: Duration = Duration::from_secs(30);
const DATABASE_HEALTH_INTERVAL: Duration = Duration::from_millis(500);
const LOG_TAIL_BYTES: usize = 4_000;
const WEB_START_TIMEOUT: Duration = Duration::from_secs(30);
const WEB_HEALTH_INTERVAL: Duration = Duration::from_millis(250);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSnapshot {
    pub version: String,
    pub data_dir: String,
    pub tld: String,
    pub http_port: u16,
    pub https_port: u16,
    pub apache_port: u16,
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
    web: Mutex<WebSupervisors>,
}

#[derive(Default)]
pub struct WebSupervisors {
    pub nginx: Option<Arc<ProcessSupervisor>>,
    pub apache: Option<Arc<ProcessSupervisor>>,
    pub php: HashMap<String, Arc<ProcessSupervisor>>,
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
        let config = load_config(&data_dir);
        let sites: Vec<Site> =
            storage::load_json(&data_dir.join("sites.json")).unwrap_or_else(|| vec![seed_site()]);

        Self {
            data_dir,
            config: Mutex::new(config),
            services: Mutex::new(default_services()),
            sites: Mutex::new(sites),
            databases: Mutex::new(HashMap::new()),
            web: Mutex::new(WebSupervisors::default()),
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
            apache_port: config.apache_port,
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
        if [config.http_port, config.https_port, config.apache_port].contains(&port) {
            return Err(format!("port {port} is already used by the web server"));
        }

        if self.installed_php_pool_ports()?.contains(&port) {
            return Err(format!("port {port} is already used by a PHP pool"));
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

    pub fn web_status(&self) -> WebStatus {
        let config = self
            .config
            .lock()
            .map(|value| value.clone())
            .unwrap_or_default();
        let stack_root = storage::stack_dir();
        let manifest = embedded_manifest().ok();
        let supervisors = match self.web.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };

        let installed_version = |kind: ComponentKind| -> Option<String> {
            manifest.as_ref().and_then(|manifest| {
                manifest
                    .components
                    .iter()
                    .find(|component| {
                        component.kind == kind && is_installed(&stack_root, component)
                    })
                    .map(|component| component.version.clone())
            })
        };

        let nginx_version = installed_version(ComponentKind::Nginx);
        let apache_version = installed_version(ComponentKind::Apache);
        let (nginx_status, nginx_pid) = supervisor_state(supervisors.nginx.as_deref());
        let (apache_status, apache_pid) = supervisor_state(supervisors.apache.as_deref());

        let php = manifest
            .as_ref()
            .map(|manifest| {
                manifest
                    .components
                    .iter()
                    .filter(|component| {
                        component.kind == ComponentKind::Php && is_installed(&stack_root, component)
                    })
                    .map(|component| {
                        let version = component.version.clone();
                        let (status, pid) = supervisor_state(
                            supervisors
                                .php
                                .get(&version)
                                .map(|supervisor| supervisor.as_ref()),
                        );
                        PhpPoolInfo {
                            port: web::php_pool_port(&version),
                            version,
                            installed: true,
                            status,
                            pid,
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();

        WebStatus {
            nginx: WebServiceInfo {
                installed: nginx_version.is_some(),
                version: nginx_version,
                status: nginx_status,
                pid: nginx_pid,
                port: config.http_port,
                https_port: Some(config.https_port),
            },
            apache: WebServiceInfo {
                installed: apache_version.is_some(),
                version: apache_version,
                status: apache_status,
                pid: apache_pid,
                port: config.apache_port,
                https_port: None,
            },
            php,
        }
    }

    pub fn start_web(
        &self,
        kind: WebServiceKind,
        version: Option<String>,
    ) -> Result<WebStatus, String> {
        let stack_root = storage::stack_dir();
        let data_root = self.data_dir.clone();
        let config = self
            .config
            .lock()
            .map(|value| value.clone())
            .map_err(|_| "config store is unavailable")?;
        let version = web::installed_version(&stack_root, kind, version.as_deref())?
            .ok_or_else(|| format!("{kind} is not installed"))?;

        let port = match kind {
            WebServiceKind::Nginx => config.http_port,
            WebServiceKind::Apache => config.apache_port,
            WebServiceKind::Php => web::php_pool_port(&version),
        };

        {
            let supervisors = self
                .web
                .lock()
                .map_err(|_| "web supervisor store is unavailable")?;
            let running = match kind {
                WebServiceKind::Nginx => supervisor_is_running(supervisors.nginx.as_deref()),
                WebServiceKind::Apache => supervisor_is_running(supervisors.apache.as_deref()),
                WebServiceKind::Php => supervisor_is_running(
                    supervisors
                        .php
                        .get(&version)
                        .map(|supervisor| supervisor.as_ref()),
                ),
            };
            if running {
                drop(supervisors);
                return Ok(self.web_status());
            }
        }

        if !web::port_available(port) {
            return Err(format!("port {port} is already in use"));
        }

        let component_root = component_dir(&stack_root, kind.component_kind(), &version);

        let (spec, stop_timeout) = match kind {
            WebServiceKind::Nginx => {
                let php_pool = web::highest_installed_php(&stack_root)
                    .map(|version| web::php_pool_port(&version));
                let config_path = web::write_nginx_config(
                    &component_root,
                    &data_root,
                    config.http_port,
                    php_pool,
                    &storage::www_dir(),
                )
                .map_err(|error| error.to_string())?;
                let spec = web::nginx_service_spec(&stack_root, &data_root, &version, &config_path)
                    .map_err(|error| error.to_string())?;
                (spec, web::WEB_STOP_TIMEOUT)
            }
            WebServiceKind::Apache => {
                let config_path = web::write_apache_config(
                    &component_root,
                    &data_root,
                    config.apache_port,
                    &storage::www_dir(),
                )
                .map_err(|error| error.to_string())?;
                let spec =
                    web::apache_service_spec(&stack_root, &data_root, &version, &config_path)
                        .map_err(|error| error.to_string())?;
                (spec, web::WEB_STOP_TIMEOUT)
            }
            WebServiceKind::Php => {
                let ini_path = web::write_php_ini(&component_root, &data_root, &version)
                    .map_err(|error| error.to_string())?;
                let spec =
                    web::php_service_spec(&stack_root, &data_root, &version, &ini_path, port)
                        .map_err(|error| error.to_string())?;
                (spec, web::PHP_STOP_TIMEOUT)
            }
        };

        let supervisor = Arc::new(ProcessSupervisor::new(spec).with_stop_timeout(stop_timeout));

        {
            let mut supervisors = self
                .web
                .lock()
                .map_err(|_| "web supervisor store is unavailable")?;
            match kind {
                WebServiceKind::Nginx => supervisors.nginx = Some(supervisor.clone()),
                WebServiceKind::Apache => supervisors.apache = Some(supervisor.clone()),
                WebServiceKind::Php => {
                    supervisors.php.insert(version.clone(), supervisor.clone());
                }
            }
        }

        if let Err(error) = supervisor.start() {
            let _ = supervisor.stop();
            return Err(format!(
                "failed to start {kind}: {error}{}",
                web_log_suffix(&data_root, kind, Some(&version))
            ));
        }

        let deadline = Instant::now() + WEB_START_TIMEOUT;
        loop {
            let state = supervisor.state();
            if state.status != ProcessStatus::Running {
                let _ = supervisor.stop();
                let details = state
                    .last_error
                    .unwrap_or_else(|| format!("process is {:?}", state.status));
                return Err(format!(
                    "{kind} failed during startup: {details}{}",
                    web_log_suffix(&data_root, kind, Some(&version))
                ));
            }

            if web::tcp_health(port) {
                break;
            }

            if Instant::now() >= deadline {
                let _ = supervisor.stop();
                return Err(format!(
                    "{kind} did not become healthy within {}s{}",
                    WEB_START_TIMEOUT.as_secs(),
                    web_log_suffix(&data_root, kind, Some(&version))
                ));
            }
            thread::sleep(WEB_HEALTH_INTERVAL);
        }

        Ok(self.web_status())
    }

    pub fn stop_web(
        &self,
        kind: WebServiceKind,
        version: Option<String>,
    ) -> Result<WebStatus, String> {
        match kind {
            WebServiceKind::Nginx | WebServiceKind::Apache => {
                let supervisor = {
                    let supervisors = self
                        .web
                        .lock()
                        .map_err(|_| "web supervisor store is unavailable")?;
                    match kind {
                        WebServiceKind::Nginx => supervisors.nginx.clone(),
                        WebServiceKind::Apache => supervisors.apache.clone(),
                        WebServiceKind::Php => None,
                    }
                };
                if let Some(supervisor) = supervisor {
                    supervisor
                        .stop()
                        .map_err(|error| format!("failed to stop {kind}: {error}"))?;
                }
            }
            WebServiceKind::Php => {
                let supervisors: Vec<Arc<ProcessSupervisor>> = {
                    let supervisors = self
                        .web
                        .lock()
                        .map_err(|_| "web supervisor store is unavailable")?;
                    match version.as_deref() {
                        Some(version) => {
                            supervisors.php.get(version).cloned().into_iter().collect()
                        }
                        None => supervisors.php.values().cloned().collect(),
                    }
                };
                for supervisor in supervisors {
                    supervisor
                        .stop()
                        .map_err(|error| format!("failed to stop {kind}: {error}"))?;
                }
            }
        }

        Ok(self.web_status())
    }

    pub fn web_log(
        &self,
        kind: WebServiceKind,
        version: Option<&str>,
        max_bytes: Option<usize>,
    ) -> String {
        web::tail_log(&self.data_dir, kind, version, max_bytes)
    }

    pub fn update_web_ports(
        &self,
        http_port: u16,
        https_port: u16,
        apache_port: u16,
    ) -> Result<WebStatus, String> {
        if http_port == 0 || https_port == 0 || apache_port == 0 {
            return Err("web ports must be greater than 0".to_string());
        }

        if http_port == https_port || http_port == apache_port || https_port == apache_port {
            return Err("web ports must be distinct".to_string());
        }

        let config = self
            .config
            .lock()
            .map(|value| value.clone())
            .map_err(|_| "config store is unavailable")?;

        for (label, port) in [
            ("MySQL", config.mysql_port),
            ("PostgreSQL", config.postgres_port),
        ] {
            if [http_port, https_port, apache_port].contains(&port) {
                return Err(format!("port {port} is already assigned to {label}"));
            }
        }

        let php_ports = self.installed_php_pool_ports()?;
        for port in [http_port, https_port, apache_port] {
            if php_ports.contains(&port) {
                return Err(format!("port {port} is already assigned to a PHP pool"));
            }
        }

        {
            let supervisors = self
                .web
                .lock()
                .map_err(|_| "web supervisor store is unavailable")?;
            let running = supervisor_is_active(supervisors.nginx.as_deref())
                || supervisor_is_active(supervisors.apache.as_deref())
                || supervisors
                    .php
                    .values()
                    .any(|supervisor| supervisor_is_active(Some(supervisor.as_ref())));
            if running {
                return Err("stop all web services before changing web ports".to_string());
            }
        }

        for port in [http_port, https_port, apache_port] {
            if !web::port_available(port) {
                return Err(format!("port {port} is already in use"));
            }
        }

        {
            let mut config = self
                .config
                .lock()
                .map_err(|_| "config store is unavailable")?;
            config.http_port = http_port;
            config.https_port = https_port;
            config.apache_port = apache_port;
        }

        self.persist_config()?;
        Ok(self.web_status())
    }

    fn persist_config(&self) -> Result<(), String> {
        let config = self
            .config
            .lock()
            .map_err(|_| "config store is unavailable")?
            .clone();
        storage::save_json(&self.data_dir.join("config.json"), &config)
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

    fn installed_php_pool_ports(&self) -> Result<Vec<u16>, String> {
        let manifest = embedded_manifest().map_err(|error| error.to_string())?;
        let stack_root = storage::stack_dir();

        Ok(manifest
            .components
            .iter()
            .filter(|component| {
                component.kind == ComponentKind::Php && is_installed(&stack_root, component)
            })
            .map(|component| web::php_pool_port(&component.version))
            .collect())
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

fn supervisor_state(supervisor: Option<&ProcessSupervisor>) -> (ServiceStatus, Option<u32>) {
    match supervisor {
        Some(supervisor) => {
            let state = supervisor.state();
            (service_status_from_process(state.status), state.pid)
        }
        None => (ServiceStatus::Stopped, None),
    }
}

fn supervisor_is_running(supervisor: Option<&ProcessSupervisor>) -> bool {
    supervisor
        .map(|supervisor| {
            matches!(
                supervisor.state().status,
                ProcessStatus::Starting | ProcessStatus::Running
            )
        })
        .unwrap_or(false)
}

fn supervisor_is_active(supervisor: Option<&ProcessSupervisor>) -> bool {
    supervisor
        .map(|supervisor| {
            matches!(
                supervisor.state().status,
                ProcessStatus::Starting | ProcessStatus::Running | ProcessStatus::Stopping
            )
        })
        .unwrap_or(false)
}

fn web_log_suffix(data_root: &Path, kind: WebServiceKind, version: Option<&str>) -> String {
    let tail = web::tail_log(data_root, kind, version, Some(LOG_TAIL_BYTES));
    if tail.trim().is_empty() {
        String::new()
    } else {
        format!(
            "
{tail}"
        )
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

    fn test_state(root: &Path) -> AppState {
        AppState {
            data_dir: root.to_path_buf(),
            config: Mutex::new(AppConfig::default()),
            services: Mutex::new(default_services()),
            sites: Mutex::new(Vec::new()),
            databases: Mutex::new(HashMap::new()),
            web: Mutex::new(WebSupervisors::default()),
        }
    }

    fn free_port(excluded: &[u16]) -> u16 {
        loop {
            let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
            let port = listener.local_addr().unwrap().port();
            drop(listener);
            if !excluded.contains(&port) {
                return port;
            }
        }
    }

    #[test]
    fn web_ports_must_be_nonzero_and_distinct() {
        let root = tempfile::tempdir().unwrap();
        let state = test_state(root.path());

        assert!(state.update_web_ports(0, 8443, 8081).is_err());
        assert!(state.update_web_ports(8080, 0, 8081).is_err());
        assert!(state.update_web_ports(8080, 8443, 0).is_err());
        assert!(state.update_web_ports(8080, 8080, 8081).is_err());
        assert!(state.update_web_ports(8080, 8443, 8080).is_err());
        assert!(state.update_web_ports(8080, 8443, 8443).is_err());
    }

    #[test]
    fn web_ports_reject_database_ports() {
        let root = tempfile::tempdir().unwrap();
        let state = test_state(root.path());

        assert!(state.update_web_ports(3306, 8443, 8081).is_err());
        assert!(state.update_web_ports(8080, 5432, 8081).is_err());
        assert!(state.update_web_ports(8080, 8443, 3306).is_err());
    }

    #[test]
    fn web_ports_update_persists_config_and_returns_status() {
        let root = tempfile::tempdir().unwrap();
        let state = test_state(root.path());
        let http = free_port(&[]);
        let https = free_port(&[http]);
        let apache = free_port(&[http, https]);

        let status = state.update_web_ports(http, https, apache).unwrap();
        assert_eq!(status.nginx.port, http);
        assert_eq!(status.nginx.https_port, Some(https));
        assert_eq!(status.apache.port, apache);

        let saved: AppConfig = storage::load_json(&root.path().join("config.json")).unwrap();
        assert_eq!(saved.http_port, http);
        assert_eq!(saved.https_port, https);
        assert_eq!(saved.apache_port, apache);
    }

    #[test]
    fn web_status_reports_configured_ports_and_stopped_services() {
        let root = tempfile::tempdir().unwrap();
        let state = test_state(root.path());

        let status = state.web_status();
        assert_eq!(status.nginx.port, 8080);
        assert_eq!(status.nginx.https_port, Some(8443));
        assert_eq!(status.apache.port, 8081);
        assert_eq!(status.nginx.status, ServiceStatus::Stopped);
        assert_eq!(status.apache.status, ServiceStatus::Stopped);
        assert_eq!(status.nginx.pid, None);
    }
}
