import { useCallback, useEffect, useRef, useState } from "react";
import { CircleAlert, Package, Server } from "lucide-react";

import { PageHeader } from "@/components/page-header";
import { ServiceList } from "@/components/service-list";
import {
  StackCatalogPanel,
  stackComponentName,
} from "@/components/stack-catalog";
import { Badge } from "@/components/ui/badge";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import {
  getStackCatalog,
  installStackComponent,
  onStackInstallProgress,
  setService,
} from "@/lib/api";
import { useI18n } from "@/lib/i18n";
import type {
  AppSnapshot,
  ServiceKind,
  StackCatalog,
  StackComponentInfo,
  StackComponentKind,
  StackInstallProgress,
} from "@/lib/types";
import { cn } from "@/lib/utils";

interface ServicesPageProps {
  snapshot: AppSnapshot;
  onSnapshot: (snapshot: AppSnapshot) => void;
}

type ServiceFilter = "all" | "running" | "stopped";

export function ServicesPage({ snapshot, onSnapshot }: ServicesPageProps) {
  const { t } = useI18n();
  const [pendingId, setPendingId] = useState<ServiceKind | null>(null);
  const [error, setError] = useState("");
  const [filter, setFilter] = useState<ServiceFilter>("all");

  const [catalog, setCatalog] = useState<StackCatalog | null>(null);
  const [catalogLoading, setCatalogLoading] = useState(true);
  const [catalogFailed, setCatalogFailed] = useState(false);
  const [installing, setInstalling] = useState<StackComponentKind | null>(null);
  const [progress, setProgress] = useState<StackInstallProgress | null>(null);
  const [fallbackPercent, setFallbackPercent] = useState(0);
  const [installedNotice, setInstalledNotice] =
    useState<StackComponentKind | null>(null);
  const [installFailed, setInstallFailed] = useState(false);
  const catalogRequested = useRef(false);

  const loadCatalog = useCallback(async () => {
    setCatalogLoading(true);
    setCatalogFailed(false);
    try {
      const next = await getStackCatalog();
      setCatalog(next);
    } catch {
      setCatalogFailed(true);
    } finally {
      setCatalogLoading(false);
    }
  }, []);

  useEffect(() => {
    if (catalogRequested.current) {
      return;
    }
    catalogRequested.current = true;
    void loadCatalog();
  }, [loadCatalog]);

  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | null = null;

    onStackInstallProgress((next) => {
      if (active) {
        setProgress(next);
      }
    })
      .then((stop) => {
        if (active) {
          unlisten = stop;
        } else {
          stop();
        }
      })
      .catch(() => {});

    return () => {
      active = false;
      unlisten?.();
    };
  }, []);

  useEffect(() => {
    if (!installing) {
      setFallbackPercent(0);
      return;
    }
    setFallbackPercent(8);
    const timer = window.setInterval(() => {
      setFallbackPercent((value) => {
        if (value >= 92) {
          return value;
        }
        return Math.min(92, value + Math.max(2, Math.round((92 - value) / 8)));
      });
    }, 140);
    return () => window.clearInterval(timer);
  }, [installing]);

  const running = snapshot.services.filter(
    (service) => service.status === "running",
  ).length;
  const stopped = snapshot.services.length - running;

  function filterServices(value: ServiceFilter) {
    return snapshot.services.filter((service) => {
      if (value === "running") {
        return service.status === "running";
      }
      if (value === "stopped") {
        return service.status !== "running";
      }
      return true;
    });
  }

  async function handleToggle(id: ServiceKind, action: "start" | "stop") {
    setPendingId(id);
    setError("");
    try {
      const next = await setService(id, action);
      onSnapshot(next);
    } catch {
      setError(t("errors.generic"));
    } finally {
      setPendingId(null);
    }
  }

  async function handleInstall(component: StackComponentInfo) {
    setInstalling(component.kind);
    setProgress(null);
    setInstallFailed(false);
    setInstalledNotice(null);
    try {
      const next = await installStackComponent(
        component.kind,
        component.version,
      );
      setCatalog(next);
      setInstalledNotice(component.kind);
    } catch {
      setInstallFailed(true);
    } finally {
      setInstalling(null);
      setProgress(null);
    }
  }

  const successMessage = installedNotice
    ? t("services.installSuccess", {
        name: stackComponentName(installedNotice),
      })
    : "";
  const installErrorMessage = installFailed ? t("services.installError") : "";

  const filters: { id: ServiceFilter; label: string; count: number }[] = [
    { id: "all", label: t("common.all"), count: snapshot.services.length },
    { id: "running", label: t("common.running"), count: running },
    { id: "stopped", label: t("common.stopped"), count: stopped },
  ];

  return (
    <>
      <PageHeader
        icon={Server}
        title={t("services.title")}
        description={t("services.subtitle")}
        action={
          <Badge variant={running > 0 ? "success" : "secondary"}>
            {running}/{snapshot.services.length}{" "}
            {t("common.running").toLowerCase()}
          </Badge>
        }
      />

      <Tabs defaultValue="runtime" className="gap-4">
        <TabsList className="self-start">
          <TabsTrigger value="runtime" className="gap-1.5 px-3 text-xs">
            <Server className="size-3.5" />
            {t("services.tabRuntime")}
          </TabsTrigger>
          <TabsTrigger value="components" className="gap-1.5 px-3 text-xs">
            <Package className="size-3.5" />
            {t("services.tabComponents")}
          </TabsTrigger>
        </TabsList>

        <TabsContent value="runtime">
          <Card>
            <Tabs
              value={filter}
              onValueChange={(value) => setFilter(value as ServiceFilter)}
            >
              <CardHeader className="border-b border-border/70 pb-4">
                <div className="flex flex-wrap items-center justify-between gap-3">
                  <div>
                    <CardTitle>{t("services.title")}</CardTitle>
                    <CardDescription>{t("services.routingNote")}</CardDescription>
                  </div>
                  <TabsList className="h-8">
                    {filters.map((item) => (
                      <TabsTrigger
                        key={item.id}
                        value={item.id}
                        className="gap-1.5 px-2.5 text-xs"
                      >
                        {item.label}
                        <span
                          className={cn(
                            "rounded-full bg-muted px-1.5 py-0.5 text-[10px] leading-none tabular-nums",
                            "group-data-[variant=default]/tabs-list:data-[state=active]:bg-background",
                          )}
                        >
                          {item.count}
                        </span>
                      </TabsTrigger>
                    ))}
                  </TabsList>
                </div>
              </CardHeader>
              <CardContent className="pt-1">
                {filters.map((item) => {
                  const services = filterServices(item.id);
                  return (
                    <TabsContent key={item.id} value={item.id}>
                      {services.length === 0 ? (
                        <p className="py-8 text-center text-sm text-muted-foreground">
                          {t("services.noMatch")}
                        </p>
                      ) : (
                        <ServiceList
                          services={services}
                          onToggle={handleToggle}
                          pendingId={pendingId}
                        />
                      )}
                    </TabsContent>
                  );
                })}
                {error ? (
                  <p className="flex items-center gap-1.5 pt-3 text-xs text-destructive">
                    <CircleAlert className="size-3.5" />
                    {error}
                  </p>
                ) : null}
              </CardContent>
            </Tabs>
          </Card>
        </TabsContent>

        <TabsContent value="components">
          <StackCatalogPanel
            catalog={catalog}
            loading={catalogLoading}
            loadFailed={catalogFailed}
            installing={installing}
            progress={progress}
            fallbackPercent={fallbackPercent}
            successMessage={successMessage}
            errorMessage={installErrorMessage}
            onInstall={handleInstall}
            onRetry={() => void loadCatalog()}
          />
        </TabsContent>
      </Tabs>
    </>
  );
}
