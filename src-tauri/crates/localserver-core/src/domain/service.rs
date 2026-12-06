use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ServiceId {
    Nginx,
    Apache,
    Php,
    Mysql,
    Postgres,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ServiceStatus {
    Running,
    Stopped,
    Starting,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ServiceSnapshot {
    pub id: ServiceId,
    pub name: String,
    pub version: String,
    pub status: ServiceStatus,
    pub port: Option<u16>,
    pub autostart: bool,
}

pub fn default_services() -> Vec<ServiceSnapshot> {
    vec![
        ServiceSnapshot {
            id: ServiceId::Nginx,
            name: "Nginx".to_string(),
            version: "1.30.8".to_string(),
            status: ServiceStatus::Running,
            port: Some(8080),
            autostart: true,
        },
        ServiceSnapshot {
            id: ServiceId::Apache,
            name: "Apache".to_string(),
            version: "2.4.71".to_string(),
            status: ServiceStatus::Stopped,
            port: Some(8081),
            autostart: false,
        },
        ServiceSnapshot {
            id: ServiceId::Php,
            name: "PHP".to_string(),
            version: "8.4.28".to_string(),
            status: ServiceStatus::Running,
            port: Some(9001),
            autostart: true,
        },
        ServiceSnapshot {
            id: ServiceId::Mysql,
            name: "MySQL".to_string(),
            version: "8.4 LTS".to_string(),
            status: ServiceStatus::Running,
            port: Some(3306),
            autostart: false,
        },
        ServiceSnapshot {
            id: ServiceId::Postgres,
            name: "PostgreSQL".to_string(),
            version: "18.7".to_string(),
            status: ServiceStatus::Stopped,
            port: Some(5432),
            autostart: false,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exposes_every_v1_service() {
        let services = default_services();
        assert_eq!(services.len(), 5);
        assert!(
            services
                .iter()
                .any(|service| service.id == ServiceId::Nginx)
        );
        assert!(
            services
                .iter()
                .any(|service| service.id == ServiceId::Apache)
        );
        assert!(services.iter().any(|service| service.id == ServiceId::Php));
        assert!(
            services
                .iter()
                .any(|service| service.id == ServiceId::Mysql)
        );
        assert!(
            services
                .iter()
                .any(|service| service.id == ServiceId::Postgres)
        );
    }

    #[test]
    fn default_ports_do_not_conflict() {
        let mut ports: Vec<u16> = default_services()
            .iter()
            .filter_map(|service| service.port)
            .collect();
        ports.sort_unstable();
        ports.dedup();
        assert_eq!(ports.len(), 5);
    }
}
