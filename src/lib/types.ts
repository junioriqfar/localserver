export type ServiceKind = "nginx" | "apache" | "php" | "mysql" | "postgres";

export type ServiceStatus = "running" | "stopped" | "starting" | "error";

export type WebServer = "nginx" | "apache";

export interface Service {
  id: ServiceKind;
  name: string;
  version: string;
  status: ServiceStatus;
  port: number | null;
  autostart: boolean;
}

export interface Site {
  id: string;
  name: string;
  domain: string;
  path: string;
  phpVersion: string;
  webServer: WebServer;
  ssl: boolean;
}

export interface AppSnapshot {
  version: string;
  dataDir: string;
  tld: string;
  httpPort: number;
  httpsPort: number;
  phpVersions: string[];
  services: Service[];
  sites: Site[];
}

export interface NewSiteInput {
  name: string;
  phpVersion: string;
  webServer: WebServer;
}

export type StackComponentKind =
  | "php"
  | "nginx"
  | "apache"
  | "mysql"
  | "postgres"
  | "adminer";

export interface StackComponentInfo {
  kind: StackComponentKind;
  version: string;
  size: number;
  installed: boolean;
}

export interface StackCatalog {
  components: StackComponentInfo[];
}

export interface StackInstallProgress {
  kind: StackComponentKind;
  version: string;
  downloaded: number;
  total: number | null;
}

export type DatabaseKind = "mysql" | "postgres";

export interface DatabaseCredential {
  username: string;
  password: string;
  port: number;
}

export interface DatabaseStatusEntry {
  kind: DatabaseKind;
  installed: boolean;
  version: string | null;
  initialized: boolean;
  credential: DatabaseCredential | null;
  port: number;
  status: ServiceStatus;
  pid: number | null;
}

export interface DatabaseStatus {
  databases: DatabaseStatusEntry[];
}

export interface ProvisionedDatabase {
  database: string;
  username: string;
  password: string;
}

export interface DatabaseProvisioning {
  mysql: ProvisionedDatabase[];
  postgres: ProvisionedDatabase[];
}

export type WebServiceKind = "nginx" | "apache" | "php";

export interface WebServiceInfo {
  installed: boolean;
  version: string | null;
  status: ServiceStatus;
  pid: number | null;
  port: number;
  httpsPort: number | null;
}

export interface PhpPoolInfo {
  version: string;
  installed: boolean;
  status: ServiceStatus;
  pid: number | null;
  port: number;
}

export interface WebStatus {
  nginx: WebServiceInfo;
  apache: WebServiceInfo;
  php: PhpPoolInfo[];
}

export interface VhostStatus {
  domains: string[];
  hostsSynced: boolean;
  nginxRunning: boolean;
  httpPort: number;
}

export interface VhostSyncResult {
  domains: string[];
  hostsSynced: boolean;
  sitesAdded: number;
  nginxRestarted: boolean;
  message: string;
}
