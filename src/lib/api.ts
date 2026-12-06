import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { openUrl } from "@tauri-apps/plugin-opener";

import { isValidSiteName, normalizeSiteName, siteDomain } from "@/lib/sites";
import type {
  AppSnapshot,
  DatabaseKind,
  DatabaseProvisioning,
  DatabaseStatus,
  DatabaseStatusEntry,
  NewSiteInput,
  ServiceKind,
  Site,
  StackCatalog,
  StackComponentKind,
  StackInstallProgress,
  PhpPoolInfo,
  WebServiceInfo,
  WebServiceKind,
  WebStatus,
  VhostStatus,
  VhostSyncResult,
} from "@/lib/types";

function clone<T>(value: T): T {
  return JSON.parse(JSON.stringify(value)) as T;
}

function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

let mockSnapshot: AppSnapshot = {
  version: "0.0.10",
  dataDir: "data",
  tld: "test",
  httpPort: 8080,
  httpsPort: 8443,
  phpVersions: ["8.2", "8.3", "8.4"],
  services: [
    {
      id: "nginx",
      name: "Nginx",
      version: "1.30.8",
      status: "running",
      port: 8080,
      autostart: true,
    },
    {
      id: "apache",
      name: "Apache",
      version: "2.4.71",
      status: "stopped",
      port: 8081,
      autostart: false,
    },
    {
      id: "php",
      name: "PHP",
      version: "8.4.28",
      status: "running",
      port: 9001,
      autostart: true,
    },
    {
      id: "mysql",
      name: "MySQL",
      version: "8.4 LTS",
      status: "running",
      port: 3306,
      autostart: false,
    },
    {
      id: "postgres",
      name: "PostgreSQL",
      version: "18.7",
      status: "stopped",
      port: 5432,
      autostart: false,
    },
  ],
  sites: [
    {
      id: "welcome",
      name: "welcome",
      domain: "welcome.test",
      path: "www/welcome",
      phpVersion: "8.4",
      webServer: "nginx",
      ssl: true,
    },
  ],
};

let mockVhostHostsSynced = false;

let mockStackCatalog: StackCatalog = {
  components: [
    {
      kind: "adminer",
      version: "6.3.2",
      size: 588974,
      installed: false,
    },
    {
      kind: "apache",
      version: "2.4.71",
      size: 14518924,
      installed: false,
    },
    {
      kind: "mysql",
      version: "8.4.13.1",
      size: 281355352,
      installed: false,
    },
    {
      kind: "nginx",
      version: "1.30.8",
      size: 2775867,
      installed: false,
    },
    {
      kind: "php",
      version: "8.4.28",
      size: 35384096,
      installed: false,
    },
    {
      kind: "php",
      version: "8.3.37",
      size: 34185054,
      installed: false,
    },
    {
      kind: "php",
      version: "8.2.36",
      size: 33785611,
      installed: false,
    },
    {
      kind: "postgres",
      version: "18.7",
      size: 389502595,
      installed: false,
    },
  ],
};

let mockDatabaseStatus: DatabaseStatus = {
  databases: [
    {
      kind: "mysql",
      installed: true,
      version: "8.4.13.1",
      initialized: false,
      credential: null,
      port: 3306,
      status: "stopped",
      pid: null,
    },
    {
      kind: "postgres",
      installed: true,
      version: "18.7",
      initialized: false,
      credential: null,
      port: 5432,
      status: "stopped",
      pid: null,
    },
  ],
};

let mockProvisioning: DatabaseProvisioning = {
  mysql: [],
  postgres: [],
};

let mockWebStatus: WebStatus = {
  nginx: {
    installed: true,
    version: "1.30.8",
    status: "stopped",
    pid: null,
    port: 8080,
    httpsPort: 8443,
  },
  apache: {
    installed: true,
    version: "2.4.71",
    status: "stopped",
    pid: null,
    port: 8081,
    httpsPort: null,
  },
  php: [
    {
      version: "8.4.28",
      installed: true,
      status: "stopped",
      pid: null,
      port: 9001,
    },
    {
      version: "8.3.37",
      installed: true,
      status: "stopped",
      pid: null,
      port: 9002,
    },
    {
      version: "8.2.36",
      installed: true,
      status: "stopped",
      pid: null,
      port: 9003,
    },
  ],
};

const initialMockSnapshot = clone(mockSnapshot);
const initialMockStackCatalog = clone(mockStackCatalog);
const initialMockDatabaseStatus = clone(mockDatabaseStatus);
const initialMockWebStatus = clone(mockWebStatus);

export function resetMockState() {
  if (isTauriRuntime()) {
    return;
  }
  mockSnapshot = clone(initialMockSnapshot);
  mockVhostHostsSynced = false;
  mockStackCatalog = clone(initialMockStackCatalog);
  mockDatabaseStatus = clone(initialMockDatabaseStatus);
  mockProvisioning = { mysql: [], postgres: [] };
  mockWebStatus = clone(initialMockWebStatus);
}

function mockVhostDomains(): string[] {
  return mockSnapshot.sites
    .filter((site) => site.webServer === "nginx")
    .map((site) =>
      site.domain.endsWith(".test") ? site.domain : siteDomain(site.name, "test"),
    );
}

function validateDatabaseIdentifier(value: string): boolean {
  return /^[a-z_][a-z0-9_]{0,62}$/.test(value);
}

function updateMockDatabaseEntry(
  kind: DatabaseKind,
  update: (entry: DatabaseStatusEntry) => DatabaseStatusEntry,
): DatabaseStatus {
  mockDatabaseStatus = {
    ...mockDatabaseStatus,
    databases: mockDatabaseStatus.databases.map((entry) =>
      entry.kind === kind ? update(entry) : entry,
    ),
  };
  return clone(mockDatabaseStatus);
}

function updateMockWebService(
  kind: "nginx" | "apache",
  update: (entry: WebServiceInfo) => WebServiceInfo,
): WebStatus {
  mockWebStatus = {
    ...mockWebStatus,
    [kind]: update(mockWebStatus[kind]),
  };
  return clone(mockWebStatus);
}

function updateMockPhpPool(
  version: string | undefined,
  update: (entry: PhpPoolInfo) => PhpPoolInfo,
): WebStatus {
  const index = version
    ? mockWebStatus.php.findIndex((pool) => pool.version === version)
    : 0;
  if (index < 0) {
    throw new Error("php_version_not_found");
  }
  mockWebStatus = {
    ...mockWebStatus,
    php: mockWebStatus.php.map((pool, poolIndex) =>
      poolIndex === index ? update(pool) : pool,
    ),
  };
  return clone(mockWebStatus);
}

function mockWebPid(kind: WebServiceKind, version?: string): number {
  if (kind === "nginx") {
    return 6101;
  }
  if (kind === "apache") {
    return 6102;
  }
  const index = version
    ? mockWebStatus.php.findIndex((pool) => pool.version === version)
    : 0;
  return 6201 + Math.max(index, 0);
}

function withServiceStatus(
  snapshot: AppSnapshot,
  id: ServiceKind,
  status: "running" | "stopped",
): AppSnapshot {
  return {
    ...snapshot,
    services: snapshot.services.map((service) =>
      service.id === id ? { ...service, status } : service,
    ),
  };
}

export async function getSnapshot(): Promise<AppSnapshot> {
  if (!isTauriRuntime()) {
    return clone(mockSnapshot);
  }
  return invoke<AppSnapshot>("get_app_snapshot");
}

export async function addSite(input: NewSiteInput): Promise<AppSnapshot> {
  if (!isTauriRuntime()) {
    const name = normalizeSiteName(input.name);
    if (!isValidSiteName(name)) {
      throw new Error("site name is invalid");
    }
    if (mockSnapshot.sites.some((site) => site.name === name)) {
      throw new Error(`a site named ${name} already exists`);
    }
    const site: Site = {
      id: name,
      name,
      domain: siteDomain(name, mockSnapshot.tld),
      path: `www/${name}`,
      phpVersion: input.phpVersion,
      webServer: input.webServer,
      ssl: true,
    };
    mockSnapshot = { ...mockSnapshot, sites: [...mockSnapshot.sites, site] };
    if (site.webServer === "nginx") {
      mockVhostHostsSynced = false;
    }
    return clone(mockSnapshot);
  }
  return invoke<AppSnapshot>("add_site", { input });
}

export async function removeSite(id: string): Promise<AppSnapshot> {
  if (!isTauriRuntime()) {
    const removed = mockSnapshot.sites.find((site) => site.id === id);
    mockSnapshot = {
      ...mockSnapshot,
      sites: mockSnapshot.sites.filter((site) => site.id !== id),
    };
    if (removed?.webServer === "nginx") {
      mockVhostHostsSynced = false;
    }
    return clone(mockSnapshot);
  }
  return invoke<AppSnapshot>("remove_site", { id });
}

export async function setService(
  id: ServiceKind,
  action: "start" | "stop",
): Promise<AppSnapshot> {
  if (!isTauriRuntime()) {
    mockSnapshot = withServiceStatus(
      mockSnapshot,
      id,
      action === "start" ? "running" : "stopped",
    );
    return clone(mockSnapshot);
  }
  return invoke<AppSnapshot>(
    action === "start" ? "start_service" : "stop_service",
    { id },
  );
}

export async function getVhostStatus(): Promise<VhostStatus> {
  if (!isTauriRuntime()) {
    await new Promise((resolve) => setTimeout(resolve, 120));
    return clone({
      domains: mockVhostDomains(),
      hostsSynced: mockVhostHostsSynced,
      nginxRunning: mockWebStatus.nginx.status === "running",
      httpPort: mockWebStatus.nginx.port,
    });
  }
  return invoke<VhostStatus>("get_vhost_status");
}

export async function syncVhosts(): Promise<VhostSyncResult> {
  if (!isTauriRuntime()) {
    await new Promise((resolve) => setTimeout(resolve, 350));
    const domains = mockVhostDomains();
    mockVhostHostsSynced = true;
    return clone({
      domains,
      hostsSynced: true,
      sitesAdded: 0,
      nginxRestarted: false,
      message: `${domains.length} vhost(s) synced`,
    });
  }
  return invoke<VhostSyncResult>("sync_vhosts");
}

export async function openSite(url: string): Promise<void> {
  if (!isTauriRuntime()) {
    window.open(url, "_blank", "noopener,noreferrer");
    return;
  }
  await openUrl(url);
}

export async function getStackCatalog(): Promise<StackCatalog> {
  if (!isTauriRuntime()) {
    return clone(mockStackCatalog);
  }
  return invoke<StackCatalog>("get_stack_catalog");
}

export async function getDatabaseStatus(): Promise<DatabaseStatus> {
  if (!isTauriRuntime()) {
    await new Promise((resolve) => setTimeout(resolve, 120));
    return clone(mockDatabaseStatus);
  }
  return invoke<DatabaseStatus>("get_database_status");
}

export async function initializeDatabase(
  kind: DatabaseKind,
  version: string,
): Promise<DatabaseStatus> {
  if (!isTauriRuntime()) {
    await new Promise((resolve) => setTimeout(resolve, 450));
    const entry = mockDatabaseStatus.databases.find(
      (item) => item.kind === kind,
    );
    const port = entry?.port ?? (kind === "mysql" ? 3306 : 5432);
    const credential =
      kind === "mysql"
        ? {
            username: "root",
            password: "localserver-mysql-demo",
            port,
          }
        : {
            username: "postgres",
            password: "localserver-postgres-demo",
            port,
          };
    return updateMockDatabaseEntry(kind, (current) => ({
      ...current,
      version: current.version ?? version,
      initialized: true,
      credential,
    }));
  }
  return invoke<DatabaseStatus>("initialize_database", { kind, version });
}

export async function startDatabase(
  kind: DatabaseKind,
): Promise<DatabaseStatus> {
  if (!isTauriRuntime()) {
    await new Promise((resolve) => setTimeout(resolve, 300));
    return updateMockDatabaseEntry(kind, (entry) => ({
      ...entry,
      status: "running",
      pid: 4242,
    }));
  }
  return invoke<DatabaseStatus>("start_database", { kind });
}

export async function stopDatabase(
  kind: DatabaseKind,
): Promise<DatabaseStatus> {
  if (!isTauriRuntime()) {
    await new Promise((resolve) => setTimeout(resolve, 300));
    return updateMockDatabaseEntry(kind, (entry) => ({
      ...entry,
      status: "stopped",
      pid: null,
    }));
  }
  return invoke<DatabaseStatus>("stop_database", { kind });
}

export async function updateDatabasePort(
  kind: DatabaseKind,
  port: number,
): Promise<DatabaseStatus> {
  if (!isTauriRuntime()) {
    await new Promise((resolve) => setTimeout(resolve, 300));
    if (!Number.isInteger(port) || port < 1 || port > 65535) {
      throw new Error("port_invalid");
    }
    const conflict = mockDatabaseStatus.databases.find(
      (entry) => entry.kind !== kind && entry.port === port,
    );
    if (conflict) {
      throw new Error(`port_conflict: ${conflict.kind}`);
    }
    return updateMockDatabaseEntry(kind, (entry) => ({
      ...entry,
      port,
      credential: entry.credential ? { ...entry.credential, port } : null,
    }));
  }
  return invoke<DatabaseStatus>("update_database_port", { kind, port });
}

export async function getDatabaseLog(
  kind: DatabaseKind,
  maxBytes?: number,
): Promise<string> {
  if (!isTauriRuntime()) {
    await new Promise((resolve) => setTimeout(resolve, 160));
    const entry = mockDatabaseStatus.databases.find(
      (item) => item.kind === kind,
    );
    const name = kind === "mysql" ? "MySQL" : "PostgreSQL";
    return [
      `[localserver] ${name} demo log`,
      `[localserver] data directory: ${mockSnapshot.dataDir}/${kind}`,
      `[localserver] listening on 127.0.0.1:${entry?.port ?? "-"}`,
      `[localserver] process status: ${entry?.status ?? "stopped"}`,
      `[localserver] pid: ${entry?.pid ?? "-"}`,
    ].join("\n");
  }
  return invoke<string>("get_database_log", { kind, maxBytes });
}

export async function getDatabaseProvisioning(): Promise<DatabaseProvisioning> {
  if (!isTauriRuntime()) {
    await new Promise((resolve) => setTimeout(resolve, 120));
    return clone(mockProvisioning);
  }
  return invoke<DatabaseProvisioning>("get_database_provisioning");
}

export async function createDatabase(
  kind: DatabaseKind,
  database: string,
  username?: string,
): Promise<DatabaseProvisioning> {
  if (!isTauriRuntime()) {
    await new Promise((resolve) => setTimeout(resolve, 300));
    const entry = mockDatabaseStatus.databases.find(
      (item) => item.kind === kind,
    );
    if (entry?.status !== "running") {
      throw new Error("service_not_running");
    }
    if (!validateDatabaseIdentifier(database)) {
      throw new Error("invalid_database_name");
    }
    const resolvedUsername = username || database;
    if (!validateDatabaseIdentifier(resolvedUsername)) {
      throw new Error("invalid_username");
    }
    if (mockProvisioning[kind].some((item) => item.database === database)) {
      throw new Error("database_exists");
    }
    if (mockProvisioning[kind].some((item) => item.username === resolvedUsername)) {
      throw new Error("username_exists");
    }
    mockProvisioning = {
      ...mockProvisioning,
      [kind]: [
        ...mockProvisioning[kind],
        {
          database,
          username: resolvedUsername,
          password: `demo-${database}-${kind}`,
        },
      ],
    };
    return clone(mockProvisioning);
  }
  return invoke<DatabaseProvisioning>("create_database", {
    kind,
    database,
    username: username || null,
  });
}

export async function installStackComponent(
  kind: StackComponentKind,
  version: string,
): Promise<StackCatalog> {
  if (!isTauriRuntime()) {
    await new Promise((resolve) => setTimeout(resolve, 450));
    mockStackCatalog = {
      ...mockStackCatalog,
      components: mockStackCatalog.components.map((component) =>
        component.kind === kind && component.version === version
          ? { ...component, installed: true }
          : component,
      ),
    };
    return clone(mockStackCatalog);
  }
  return invoke<StackCatalog>("install_stack_component", { kind, version });
}

export async function onStackInstallProgress(
  handler: (progress: StackInstallProgress) => void,
): Promise<() => void> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  const unlisten = await listen<StackInstallProgress>(
    "stack-install-progress",
    (event) => handler(event.payload),
  );
  return unlisten;
}

export async function getWebStatus(): Promise<WebStatus> {
  if (!isTauriRuntime()) {
    await new Promise((resolve) => setTimeout(resolve, 120));
    return clone(mockWebStatus);
  }
  return invoke<WebStatus>("get_web_status");
}

export async function startWebService(
  kind: WebServiceKind,
  version?: string,
): Promise<WebStatus> {
  if (!isTauriRuntime()) {
    await new Promise((resolve) => setTimeout(resolve, 300));
    if (kind === "php") {
      return updateMockPhpPool(version, (pool) => ({
        ...pool,
        status: "running",
        pid: mockWebPid(kind, version),
      }));
    }
    return updateMockWebService(kind, (entry) => ({
      ...entry,
      status: "running",
      pid: mockWebPid(kind, version),
    }));
  }
  return invoke<WebStatus>("start_web_service", {
    kind,
    version: version ?? null,
  });
}

export async function stopWebService(
  kind: WebServiceKind,
  version?: string,
): Promise<WebStatus> {
  if (!isTauriRuntime()) {
    await new Promise((resolve) => setTimeout(resolve, 300));
    if (kind === "php") {
      return updateMockPhpPool(version, (pool) => ({
        ...pool,
        status: "stopped",
        pid: null,
      }));
    }
    return updateMockWebService(kind, (entry) => ({
      ...entry,
      status: "stopped",
      pid: null,
    }));
  }
  return invoke<WebStatus>("stop_web_service", {
    kind,
    version: version ?? null,
  });
}

export async function getWebLog(
  kind: WebServiceKind,
  version?: string,
  maxBytes?: number,
): Promise<string> {
  if (!isTauriRuntime()) {
    await new Promise((resolve) => setTimeout(resolve, 160));
    const name =
      kind === "nginx"
        ? "Nginx"
        : kind === "apache"
          ? "Apache"
          : `PHP-CGI ${version ?? ""}`.trim();
    const entry =
      kind === "php"
        ? mockWebStatus.php.find(
            (pool) => pool.version === version,
          ) ?? mockWebStatus.php[0]
        : mockWebStatus[kind];
    const port = entry?.port ?? "-";
    const httpsPort =
      kind === "php" ? null : (mockWebStatus[kind].httpsPort ?? null);
    return [
      `[localserver] ${name} demo log`,
      `[localserver] version: ${entry?.version ?? version ?? "-"}`,
      `[localserver] listening on 127.0.0.1:${port}${
        httpsPort ? ` (https ${httpsPort})` : ""
      }`,
      `[localserver] process status: ${entry?.status ?? "stopped"}`,
      `[localserver] pid: ${entry?.pid ?? "-"}`,
    ].join("\n");
  }
  return invoke<string>("get_web_log", {
    kind,
    version: version ?? null,
    maxBytes,
  });
}

export async function updateWebPorts(
  httpPort: number,
  httpsPort: number,
  apachePort: number,
): Promise<WebStatus> {
  if (!isTauriRuntime()) {
    await new Promise((resolve) => setTimeout(resolve, 300));
    const ports = [httpPort, httpsPort, apachePort];
    if (ports.some((port) => !Number.isInteger(port) || port < 1 || port > 65535)) {
      throw new Error("port_invalid");
    }
    if (new Set(ports).size !== ports.length) {
      throw new Error("port_conflict");
    }
    const databasePorts = mockDatabaseStatus.databases.map(
      (entry) => entry.port,
    );
    if (ports.some((port) => databasePorts.includes(port))) {
      throw new Error("port_conflict: database");
    }
    mockWebStatus = {
      ...mockWebStatus,
      nginx: {
        ...mockWebStatus.nginx,
        port: httpPort,
        httpsPort,
      },
      apache: {
        ...mockWebStatus.apache,
        port: apachePort,
      },
    };
    return clone(mockWebStatus);
  }
  return invoke<WebStatus>("update_web_ports", {
    httpPort,
    httpsPort,
    apachePort,
  });
}
