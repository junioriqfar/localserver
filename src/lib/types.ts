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
