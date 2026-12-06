use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

use crate::download::{
    ArchiveExtractor, ComponentKind, DownloadError, DownloadProgress, Downloader, InstallError,
    PathError, StackComponent, StackManifest, ZipExtractor, download_verified, install_staged,
    safe_join, validate_relative_path,
};

const STAGING_DIR: &str = ".staging";

static NEXT_STAGING: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StackCatalogEntry {
    pub kind: ComponentKind,
    pub version: String,
    pub size: u64,
    pub installed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StackCatalog {
    pub components: Vec<StackCatalogEntry>,
}

impl StackCatalog {
    pub fn is_installed(&self, kind: ComponentKind, version: &str) -> bool {
        self.components
            .iter()
            .any(|entry| entry.kind == kind && entry.version == version && entry.installed)
    }
}

#[derive(Debug)]
pub enum StackInstallError {
    UnknownComponent {
        kind: ComponentKind,
        version: String,
    },
    Download(DownloadError),
    UnsafePath(PathError),
    Io(io::Error),
}

impl fmt::Display for StackInstallError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownComponent { kind, version } => {
                write!(
                    formatter,
                    "unknown stack component {} {version}",
                    kind.slug()
                )
            }
            Self::Download(error) => write!(formatter, "download failed: {error}"),
            Self::UnsafePath(error) => write!(formatter, "unsafe path: {error}"),
            Self::Io(error) => write!(formatter, "io error: {error}"),
        }
    }
}

impl std::error::Error for StackInstallError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Download(error) => Some(error),
            Self::UnsafePath(error) => Some(error),
            Self::Io(error) => Some(error),
            _ => None,
        }
    }
}

impl From<DownloadError> for StackInstallError {
    fn from(error: DownloadError) -> Self {
        Self::Download(error)
    }
}

impl From<InstallError> for StackInstallError {
    fn from(error: InstallError) -> Self {
        Self::Download(DownloadError::Install(error))
    }
}

impl From<PathError> for StackInstallError {
    fn from(error: PathError) -> Self {
        Self::UnsafePath(error)
    }
}

impl From<io::Error> for StackInstallError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

pub fn component_dir(root: &Path, kind: ComponentKind, version: &str) -> PathBuf {
    root.join(kind.slug()).join(version)
}

pub fn is_installed(root: &Path, component: &StackComponent) -> bool {
    let directory = component_dir(root, component.kind, &component.version);

    match component.target_file.as_deref() {
        Some(target_file) => {
            let relative = Path::new(target_file);
            validate_relative_path(relative).is_ok()
                && safe_join(&directory, relative)
                    .map(|path| path.is_file())
                    .unwrap_or(false)
        }
        None => fs::read_dir(directory)
            .map(|mut entries| entries.next().is_some())
            .unwrap_or(false),
    }
}

pub fn build_catalog(root: &Path, manifest: &StackManifest) -> StackCatalog {
    let mut components: Vec<StackCatalogEntry> = manifest
        .components
        .iter()
        .map(|component| StackCatalogEntry {
            kind: component.kind,
            version: component.version.clone(),
            size: component.size,
            installed: is_installed(root, component),
        })
        .collect();

    components.sort_by(|left, right| {
        left.kind
            .slug()
            .cmp(right.kind.slug())
            .then_with(|| left.version.cmp(&right.version))
    });

    StackCatalog { components }
}

pub fn install_component(
    manifest: &StackManifest,
    kind: ComponentKind,
    version: &str,
    stack_root: &Path,
    downloader: &dyn Downloader,
    on_progress: &mut dyn FnMut(DownloadProgress),
) -> Result<StackCatalog, StackInstallError> {
    let component = manifest
        .components
        .iter()
        .find(|component| component.kind == kind && component.version == version)
        .ok_or_else(|| StackInstallError::UnknownComponent {
            kind,
            version: version.to_string(),
        })?;

    if is_installed(stack_root, component) {
        return Ok(build_catalog(stack_root, manifest));
    }

    let staging = create_staging_dir(stack_root)?;
    let result = install_into(component, stack_root, &staging, downloader, on_progress);
    cleanup_staging(stack_root, &staging);

    result.map(|()| build_catalog(stack_root, manifest))
}

fn install_into(
    component: &StackComponent,
    stack_root: &Path,
    staging: &Path,
    downloader: &dyn Downloader,
    on_progress: &mut dyn FnMut(DownloadProgress),
) -> Result<(), StackInstallError> {
    let destination = component_dir(stack_root, component.kind, &component.version);

    match component.target_file.as_deref() {
        Some(target_file) => {
            let relative = Path::new(target_file);
            validate_relative_path(relative)?;
            let target = safe_join(&destination, relative)?;
            let staged_file = staging.join("download.bin");

            download_verified(
                downloader,
                &component.url,
                &component.sha256,
                &staged_file,
                on_progress,
            )?;

            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }

            if target.exists() {
                fs::remove_file(&target)?;
            }

            fs::rename(&staged_file, &target)?;
            Ok(())
        }
        None => {
            let archive = staging.join("download.zip");
            let extracted = staging.join("extracted");

            download_verified(
                downloader,
                &component.url,
                &component.sha256,
                &archive,
                on_progress,
            )?;

            ZipExtractor.extract(&archive, &extracted)?;

            let source = match component.archive_root.as_deref() {
                Some(root) => {
                    let relative = Path::new(root);
                    validate_relative_path(relative)?;
                    safe_join(&extracted, relative)?
                }
                None => extracted.clone(),
            };

            if !source.is_dir() {
                return Err(DownloadError::Archive(format!(
                    "archive does not contain the expected root: {}",
                    source.display()
                ))
                .into());
            }

            install_staged(&source, &destination)?;
            Ok(())
        }
    }
}

fn create_staging_dir(stack_root: &Path) -> io::Result<PathBuf> {
    let sequence = NEXT_STAGING.fetch_add(1, Ordering::Relaxed);
    let staging = stack_root
        .join(STAGING_DIR)
        .join(format!("{}-{sequence}", process::id()));
    fs::create_dir_all(&staging)?;
    Ok(staging)
}

fn cleanup_staging(stack_root: &Path, staging: &Path) {
    let _ = fs::remove_dir_all(staging);
    let _ = fs::remove_dir(stack_root.join(STAGING_DIR));
}

#[cfg(test)]
mod tests {
    use std::io::{Cursor, Write};

    use sha2::{Digest, Sha256};
    use zip::write::SimpleFileOptions;

    use super::*;
    use crate::download::MockDownloader;

    const URL: &str = "https://example.test/adminer.php";

    fn sha256_hex(bytes: &[u8]) -> String {
        let digest = Sha256::digest(bytes);
        digest.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    fn manifest_with(body: &[u8]) -> StackManifest {
        StackManifest {
            schema_version: 1,
            components: vec![StackComponent {
                kind: ComponentKind::Adminer,
                version: "6.3.2".to_string(),
                url: URL.to_string(),
                sha256: sha256_hex(body),
                size: body.len() as u64,
                archive_root: None,
                target_file: Some("adminer.php".to_string()),
            }],
        }
    }

    fn downloaded_bytes() -> Vec<u8> {
        b"adminer 6.3.2 test payload".to_vec()
    }

    #[test]
    fn component_dir_uses_kind_slug_and_version() {
        let root = Path::new("stack");
        assert_eq!(
            component_dir(root, ComponentKind::Adminer, "6.3.2"),
            PathBuf::from("stack").join("adminer").join("6.3.2")
        );
        assert_eq!(ComponentKind::Postgres.slug(), "postgres");
    }

    #[test]
    fn installs_target_file_component() {
        let root = tempfile::tempdir().unwrap();
        let body = downloaded_bytes();
        let manifest = manifest_with(&body);
        let downloader = MockDownloader::new().with_response(URL, body.clone());

        let catalog = install_component(
            &manifest,
            ComponentKind::Adminer,
            "6.3.2",
            root.path(),
            &downloader,
            &mut |_| {},
        )
        .unwrap();

        let installed = root
            .path()
            .join("adminer")
            .join("6.3.2")
            .join("adminer.php");
        assert_eq!(fs::read(&installed).unwrap(), body);
        assert!(catalog.components[0].installed);
        assert!(catalog.is_installed(ComponentKind::Adminer, "6.3.2"));
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
    }

    #[test]
    fn checksum_mismatch_leaves_no_installed_file_or_staging() {
        let root = tempfile::tempdir().unwrap();
        let body = downloaded_bytes();
        let mut manifest = manifest_with(&body);
        manifest.components[0].sha256 = "0".repeat(64);
        let downloader = MockDownloader::new().with_response(URL, body);

        let result = install_component(
            &manifest,
            ComponentKind::Adminer,
            "6.3.2",
            root.path(),
            &downloader,
            &mut |_| {},
        );

        assert!(matches!(
            result,
            Err(StackInstallError::Download(
                DownloadError::ChecksumMismatch { .. }
            ))
        ));
        assert!(
            !root
                .path()
                .join("adminer")
                .join("6.3.2")
                .join("adminer.php")
                .exists()
        );
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 0);
    }

    #[test]
    fn second_install_is_idempotent_without_downloader() {
        let root = tempfile::tempdir().unwrap();
        let body = downloaded_bytes();
        let manifest = manifest_with(&body);
        let first = MockDownloader::new().with_response(URL, body.clone());

        install_component(
            &manifest,
            ComponentKind::Adminer,
            "6.3.2",
            root.path(),
            &first,
            &mut |_| {},
        )
        .unwrap();

        let empty = MockDownloader::new();
        let catalog = install_component(
            &manifest,
            ComponentKind::Adminer,
            "6.3.2",
            root.path(),
            &empty,
            &mut |_| {},
        )
        .unwrap();

        assert!(catalog.components[0].installed);
        assert!(
            root.path()
                .join("adminer")
                .join("6.3.2")
                .join("adminer.php")
                .is_file()
        );
    }

    #[test]
    fn reports_progress_up_to_expected_size() {
        let root = tempfile::tempdir().unwrap();
        let body = vec![7u8; 4096];
        let manifest = manifest_with(&body);
        let downloader = MockDownloader::new()
            .with_response(URL, body.clone())
            .with_chunk_size(512);
        let mut events = Vec::new();

        install_component(
            &manifest,
            ComponentKind::Adminer,
            "6.3.2",
            root.path(),
            &downloader,
            &mut |progress| events.push(progress),
        )
        .unwrap();

        assert!(!events.is_empty());
        let last = events.last().unwrap();
        assert_eq!(last.downloaded, body.len() as u64);
        assert_eq!(last.total, Some(body.len() as u64));
    }

    #[test]
    fn unknown_component_version_returns_error() {
        let root = tempfile::tempdir().unwrap();
        let body = downloaded_bytes();
        let manifest = manifest_with(&body);
        let downloader = MockDownloader::new().with_response(URL, body);

        let result = install_component(
            &manifest,
            ComponentKind::Adminer,
            "9.9.9",
            root.path(),
            &downloader,
            &mut |_| {},
        );

        assert!(matches!(
            result,
            Err(StackInstallError::UnknownComponent { .. })
        ));
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 0);
    }

    #[test]
    fn catalog_detects_installed_target_files() {
        let root = tempfile::tempdir().unwrap();
        let body = downloaded_bytes();
        let manifest = manifest_with(&body);

        let catalog = build_catalog(root.path(), &manifest);
        assert!(!catalog.components[0].installed);

        let directory = component_dir(root.path(), ComponentKind::Adminer, "6.3.2");
        fs::create_dir_all(&directory).unwrap();
        assert!(!build_catalog(root.path(), &manifest).components[0].installed);

        fs::write(directory.join("adminer.php"), b"payload").unwrap();
        assert!(build_catalog(root.path(), &manifest).components[0].installed);
    }

    #[test]
    fn catalog_detects_installed_archive_components() {
        let root = tempfile::tempdir().unwrap();
        let mut manifest = manifest_with(b"archive");
        manifest.components[0].target_file = None;

        let directory = component_dir(root.path(), ComponentKind::Adminer, "6.3.2");
        fs::create_dir_all(&directory).unwrap();
        assert!(!build_catalog(root.path(), &manifest).components[0].installed);

        fs::write(directory.join("adminer.php"), b"payload").unwrap();
        assert!(build_catalog(root.path(), &manifest).components[0].installed);
    }

    fn archive_component(version: &str, sha256: String, size: u64) -> StackComponent {
        StackComponent {
            kind: ComponentKind::Php,
            version: version.to_string(),
            url: format!("https://example.test/php-{version}.zip"),
            sha256,
            size,
            archive_root: Some(format!("php-{version}")),
            target_file: None,
        }
    }

    #[test]
    fn catalog_serializes_with_camel_case_contract_shape() {
        let catalog = StackCatalog {
            components: vec![StackCatalogEntry {
                kind: ComponentKind::Adminer,
                version: "6.3.2".to_string(),
                size: 588974,
                installed: false,
            }],
        };

        assert_eq!(
            serde_json::to_string(&catalog).unwrap(),
            r#"{"components":[{"kind":"adminer","version":"6.3.2","size":588974,"installed":false}]}"#
        );
    }

    #[test]
    fn catalog_is_sorted_by_kind_then_version() {
        let root = tempfile::tempdir().unwrap();
        let manifest = StackManifest {
            schema_version: 1,
            components: vec![
                archive_component("8.4.28", "0".repeat(64), 10),
                StackComponent {
                    kind: ComponentKind::Adminer,
                    version: "6.3.2".to_string(),
                    url: URL.to_string(),
                    sha256: "0".repeat(64),
                    size: 10,
                    archive_root: None,
                    target_file: Some("adminer.php".to_string()),
                },
            ],
        };

        let catalog = build_catalog(root.path(), &manifest);
        assert_eq!(catalog.components[0].kind, ComponentKind::Adminer);
        assert_eq!(catalog.components[1].kind, ComponentKind::Php);
    }

    fn zip_body(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut cursor = Cursor::new(Vec::new());
        {
            let mut writer = zip::ZipWriter::new(&mut cursor);
            for (name, contents) in entries {
                writer
                    .start_file(*name, SimpleFileOptions::default())
                    .unwrap();
                writer.write_all(contents).unwrap();
            }
            writer.finish().unwrap();
        }
        cursor.into_inner()
    }

    #[test]
    fn installs_archive_component_with_archive_root() {
        let root = tempfile::tempdir().unwrap();
        let body = zip_body(&[("php-8.4.28/bin/php.exe", b"binary")]);
        let url = "https://example.test/php-8.4.28.zip".to_string();
        let manifest = StackManifest {
            schema_version: 1,
            components: vec![archive_component(
                "8.4.28",
                sha256_hex(&body),
                body.len() as u64,
            )],
        };
        let downloader = MockDownloader::new().with_response(url, body);

        let catalog = install_component(
            &manifest,
            ComponentKind::Php,
            "8.4.28",
            root.path(),
            &downloader,
            &mut |_| {},
        )
        .unwrap();

        let installed = root
            .path()
            .join("php")
            .join("8.4.28")
            .join("bin")
            .join("php.exe");
        assert_eq!(fs::read(&installed).unwrap(), b"binary");
        assert!(catalog.components[0].installed);
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
    }

    #[test]
    #[ignore = "downloads Adminer from GitHub; run manually with --ignored"]
    fn installs_adminer_from_upstream() {
        let root = tempfile::tempdir().unwrap();
        let manifest = crate::download::embedded_manifest().unwrap();
        let downloader = crate::download::HttpDownloader::new();

        let catalog = install_component(
            &manifest,
            ComponentKind::Adminer,
            "6.3.2",
            root.path(),
            &downloader,
            &mut |_| {},
        )
        .unwrap();

        assert!(catalog.is_installed(ComponentKind::Adminer, "6.3.2"));
        let file = root
            .path()
            .join("adminer")
            .join("6.3.2")
            .join("adminer.php");
        assert_eq!(fs::metadata(&file).unwrap().len(), 588974);
        assert!(fs::read(&file).unwrap().starts_with(b"<?php"));
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
    }

    #[test]
    #[ignore = "downloads PHP NTS builds from windows.php.net; run manually with --ignored"]
    fn installs_php_releases_from_upstream() {
        let root = tempfile::tempdir().unwrap();
        let manifest = crate::download::embedded_manifest().unwrap();
        let downloader = crate::download::HttpDownloader::new();
        let versions: Vec<String> = manifest
            .components
            .iter()
            .filter(|component| component.kind == ComponentKind::Php)
            .map(|component| component.version.clone())
            .collect();

        assert_eq!(versions.len(), 3);

        for version in versions {
            let catalog = install_component(
                &manifest,
                ComponentKind::Php,
                &version,
                root.path(),
                &downloader,
                &mut |_| {},
            )
            .unwrap();

            assert!(catalog.is_installed(ComponentKind::Php, &version));
            let php = root.path().join("php").join(&version).join("php.exe");
            assert!(php.is_file(), "php.exe is missing for {version}");
            assert!(fs::metadata(&php).unwrap().len() > 100_000);
        }
    }

    fn free_port() -> u16 {
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        listener.local_addr().unwrap().port()
    }

    fn wait_for_database(supervisor: &crate::process::ProcessSupervisor) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
        loop {
            if let Ok(Some(exit)) = supervisor.health_check()
                && exit.success
            {
                return;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "database did not become healthy"
            );
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
    }

    #[test]
    #[ignore = "downloads MySQL and PostgreSQL binaries; run manually with --ignored"]
    fn installs_databases_from_upstream() {
        use crate::database::{self, DatabaseKind};
        use crate::process::{ProcessStatus, ProcessSupervisor};

        let root = tempfile::tempdir().unwrap();
        let manifest = crate::download::embedded_manifest().unwrap();
        let downloader = crate::download::HttpDownloader::new();
        let cases = [
            (
                ComponentKind::Mysql,
                "8.4.13.1",
                "mysql/8.4.13.1/bin/mysqld.exe",
                1_000_000,
            ),
            (
                ComponentKind::Postgres,
                "18.7",
                "postgres/18.7/bin/postgres.exe",
                100_000,
            ),
        ];

        for (kind, version, relative, minimum_size) in cases {
            let catalog = install_component(
                &manifest,
                kind,
                version,
                root.path(),
                &downloader,
                &mut |_| {},
            )
            .unwrap();

            assert!(catalog.is_installed(kind, version));
            let executable = root.path().join(relative);
            assert!(executable.is_file(), "{relative} is missing");
            assert!(fs::metadata(&executable).unwrap().len() > minimum_size);
        }

        let data_root = tempfile::tempdir().unwrap();
        let mysql_port = free_port();
        let postgres_port = free_port();

        let mysql = database::initialize_database(
            DatabaseKind::Mysql,
            root.path(),
            "8.4.13.1",
            data_root.path(),
            mysql_port,
        )
        .unwrap();
        assert_eq!(mysql.username, "root");
        assert_eq!(mysql.port, mysql_port);

        let postgres = database::initialize_database(
            DatabaseKind::Postgres,
            root.path(),
            "18.7",
            data_root.path(),
            postgres_port,
        )
        .unwrap();
        assert_eq!(postgres.username, "postgres");
        assert_eq!(postgres.port, postgres_port);

        assert!(database::is_initialized(
            data_root.path(),
            DatabaseKind::Mysql
        ));
        assert!(database::is_initialized(
            data_root.path(),
            DatabaseKind::Postgres
        ));
        assert!(data_root.path().join("mysql").join("mysql").is_dir());
        assert!(
            data_root
                .path()
                .join("postgres")
                .join("PG_VERSION")
                .is_file()
        );
        assert!(database::credentials_path(data_root.path()).is_file());

        let credentials = database::load_credentials(data_root.path());
        assert_eq!(credentials.get(DatabaseKind::Mysql), Some(&mysql));
        assert_eq!(credentials.get(DatabaseKind::Postgres), Some(&postgres));

        let mysql_spec = database::service_spec(
            DatabaseKind::Mysql,
            "8.4.13.1",
            root.path(),
            data_root.path(),
            mysql_port,
            &mysql,
        )
        .unwrap();
        let mysql_supervisor = ProcessSupervisor::new(mysql_spec)
            .with_stop_timeout(std::time::Duration::from_secs(30));
        mysql_supervisor.start().unwrap();
        wait_for_database(&mysql_supervisor);
        assert_eq!(mysql_supervisor.state().status, ProcessStatus::Running);
        assert!(
            fs::metadata(database::log_path(data_root.path(), DatabaseKind::Mysql))
                .unwrap()
                .len()
                > 0
        );

        let postgres_spec = database::service_spec(
            DatabaseKind::Postgres,
            "18.7",
            root.path(),
            data_root.path(),
            postgres_port,
            &postgres,
        )
        .unwrap();
        let postgres_supervisor = ProcessSupervisor::new(postgres_spec)
            .with_stop_timeout(std::time::Duration::from_secs(30));
        postgres_supervisor.start().unwrap();
        wait_for_database(&postgres_supervisor);
        assert_eq!(postgres_supervisor.state().status, ProcessStatus::Running);
        assert!(
            fs::metadata(database::log_path(data_root.path(), DatabaseKind::Postgres))
                .unwrap()
                .len()
                > 0
        );

        let mysql_entry = database::provision_database(
            DatabaseKind::Mysql,
            root.path(),
            data_root.path(),
            mysql_port,
            &mysql,
            "app_db",
            "app_db",
        )
        .unwrap();
        let postgres_entry = database::provision_database(
            DatabaseKind::Postgres,
            root.path(),
            data_root.path(),
            postgres_port,
            &postgres,
            "app_db",
            "app_db",
        )
        .unwrap();

        let mut provisioning = database::load_provisioning(data_root.path());
        provisioning.push(DatabaseKind::Mysql, mysql_entry.clone());
        provisioning.push(DatabaseKind::Postgres, postgres_entry.clone());
        database::save_provisioning(data_root.path(), &provisioning).unwrap();

        let stored = database::load_provisioning(data_root.path());
        assert_eq!(stored.get(DatabaseKind::Mysql).len(), 1);
        assert_eq!(stored.get(DatabaseKind::Postgres).len(), 1);
        assert_eq!(stored.get(DatabaseKind::Mysql)[0].database, "app_db");
        assert_eq!(stored.get(DatabaseKind::Mysql)[0].username, "app_db");
        assert_eq!(stored.get(DatabaseKind::Postgres)[0].database, "app_db");
        assert_eq!(stored.get(DatabaseKind::Postgres)[0].username, "app_db");

        let mysql_client = root
            .path()
            .join("mysql")
            .join("8.4.13.1")
            .join("bin")
            .join("mysql.exe");
        let output = std::process::Command::new(&mysql_client)
            .arg("--protocol=tcp")
            .arg("-h127.0.0.1")
            .arg(format!("-P{mysql_port}"))
            .arg("-uapp_db")
            .arg("--batch")
            .arg("-e")
            .arg("SELECT 1")
            .arg("app_db")
            .env("MYSQL_PWD", &mysql_entry.password)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "mysql app user could not query app_db: {}",
            String::from_utf8_lossy(&output.stderr)
        );

        let psql_client = root
            .path()
            .join("postgres")
            .join("18.7")
            .join("bin")
            .join("psql.exe");
        let output = std::process::Command::new(&psql_client)
            .arg("--no-psqlrc")
            .arg("-h")
            .arg("127.0.0.1")
            .arg("-p")
            .arg(postgres_port.to_string())
            .arg("-U")
            .arg("app_db")
            .arg("-d")
            .arg("app_db")
            .arg("-v")
            .arg("ON_ERROR_STOP=1")
            .arg("-c")
            .arg("SELECT 1")
            .env("PGPASSWORD", &postgres_entry.password)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "postgres app user could not query app_db: {}",
            String::from_utf8_lossy(&output.stderr)
        );

        mysql_supervisor.stop().unwrap();
        assert_eq!(mysql_supervisor.state().status, ProcessStatus::Stopped);
        postgres_supervisor.stop().unwrap();
        assert_eq!(postgres_supervisor.state().status, ProcessStatus::Stopped);
    }

    #[test]
    #[ignore = "downloads Nginx and Apache Lounge builds; run manually with --ignored"]
    fn installs_web_servers_from_upstream() {
        let root = tempfile::tempdir().unwrap();
        let manifest = crate::download::embedded_manifest().unwrap();
        let downloader = crate::download::HttpDownloader::new();
        let cases = [
            (
                ComponentKind::Nginx,
                "1.30.8",
                "nginx/1.30.8/nginx.exe",
                1_000_000,
            ),
            (
                ComponentKind::Apache,
                "2.4.71",
                "apache/2.4.71/bin/httpd.exe",
                10_000,
            ),
        ];

        for (kind, version, relative, minimum_size) in cases {
            let catalog = install_component(
                &manifest,
                kind,
                version,
                root.path(),
                &downloader,
                &mut |_| {},
            )
            .unwrap();

            assert!(catalog.is_installed(kind, version));
            let executable = root.path().join(relative);
            assert!(executable.is_file(), "{relative} is missing");
            assert!(fs::metadata(&executable).unwrap().len() > minimum_size);
        }
    }
}
