use std::path::PathBuf;
use std::sync::Mutex;

use serde::Serialize;

use localserver_core::config::{AppConfig, PHP_VERSIONS};
use localserver_core::domain::service::{
    ServiceId, ServiceSnapshot, ServiceStatus, default_services,
};
use localserver_core::domain::site::{
    NewSiteInput, Site, WebServer, normalize_site_name, site_domain,
};
use localserver_core::storage;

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

    fn persist_sites(&self) -> Result<(), String> {
        let sites = self
            .sites
            .lock()
            .map_err(|_| "site store is unavailable")?
            .clone();
        storage::save_json(&self.data_dir.join("sites.json"), &sites)
    }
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
