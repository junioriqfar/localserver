import { invoke } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";

import { isValidSiteName, normalizeSiteName, siteDomain } from "@/lib/sites";
import type {
  AppSnapshot,
  NewSiteInput,
  ServiceKind,
  Site,
} from "@/lib/types";

function clone<T>(value: T): T {
  return JSON.parse(JSON.stringify(value)) as T;
}

function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

let mockSnapshot: AppSnapshot = {
  version: "0.0.1",
  dataDir: "data",
  tld: "test",
  httpPort: 80,
  httpsPort: 443,
  phpVersions: ["8.2", "8.3", "8.4"],
  services: [
    {
      id: "nginx",
      name: "Nginx",
      version: "1.30.8",
      status: "running",
      port: 80,
      autostart: true,
    },
    {
      id: "apache",
      name: "Apache",
      version: "2.4.71",
      status: "stopped",
      port: 8080,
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
    return clone(mockSnapshot);
  }
  return invoke<AppSnapshot>("add_site", { input });
}

export async function removeSite(id: string): Promise<AppSnapshot> {
  if (!isTauriRuntime()) {
    mockSnapshot = {
      ...mockSnapshot,
      sites: mockSnapshot.sites.filter((site) => site.id !== id),
    };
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

export async function openSite(url: string): Promise<void> {
  if (!isTauriRuntime()) {
    window.open(url, "_blank", "noopener,noreferrer");
    return;
  }
  await openUrl(url);
}
