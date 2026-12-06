import { useCallback, useEffect, useRef, useState } from "react";
import {
  CheckCircle2,
  CircleAlert,
  Code2,
  Globe,
  Loader2,
  Package,
  Play,
  RefreshCw,
  ScrollText,
  Server,
  Settings2,
  Square,
  type LucideIcon,
} from "lucide-react";

import { PageHeader } from "@/components/page-header";
import {
  StackCatalogPanel,
  stackComponentName,
} from "@/components/stack-catalog";
import { StatusBadge } from "@/components/status-badge";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardAction,
  CardContent,
  CardDescription,
  CardFooter,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { ScrollArea } from "@/components/ui/scroll-area";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import {
  getStackCatalog,
  getWebLog,
  getWebStatus,
  installStackComponent,
  onStackInstallProgress,
  startWebService,
  stopWebService,
  updateWebPorts,
} from "@/lib/api";
import { useI18n, type TranslationKey } from "@/lib/i18n";
import type {
  AppSnapshot,
  PhpPoolInfo,
  ServiceStatus,
  StackCatalog,
  StackComponentInfo,
  StackComponentKind,
  StackInstallProgress,
  WebServiceInfo,
  WebServiceKind,
  WebStatus,
} from "@/lib/types";
import { cn } from "@/lib/utils";

interface ServicesPageProps {
  snapshot: AppSnapshot;
  onSnapshot: (snapshot: AppSnapshot) => void;
}

const webAccents: Record<WebServiceKind, string> = {
  nginx:
    "bg-emerald-500/10 text-emerald-600 ring-emerald-500/15 dark:text-emerald-400",
  apache:
    "bg-teal-500/10 text-teal-600 ring-teal-500/15 dark:text-teal-400",
  php: "bg-sky-500/10 text-sky-600 ring-sky-500/15 dark:text-sky-400",
};

function webServiceName(
  kind: WebServiceKind,
  version?: string | null,
): string {
  if (kind === "nginx") {
    return "Nginx";
  }
  if (kind === "apache") {
    return "Apache";
  }
  return version ? `PHP ${version}` : "PHP";
}

function webServiceKey(
  kind: WebServiceKind,
  version?: string | null,
): string {
  return `${kind}:${version ?? ""}`;
}

export function ServicesPage({ snapshot }: ServicesPageProps) {
  const { t } = useI18n();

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

      <Tabs defaultValue="web" className="gap-4">
        <TabsList className="self-start">
          <TabsTrigger value="web" className="gap-1.5 px-3 text-xs">
            <Globe className="size-3.5" />
            {t("services.tabWebStack")}
          </TabsTrigger>
          <TabsTrigger value="components" className="gap-1.5 px-3 text-xs">
            <Package className="size-3.5" />
            {t("services.tabComponents")}
          </TabsTrigger>
        </TabsList>

        <TabsContent value="web">
          <WebStackPanel />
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

function WebStackPanel() {
  const { t } = useI18n();
  const [status, setStatus] = useState<WebStatus | null>(null);
  const [loading, setLoading] = useState(true);
  const [loadFailed, setLoadFailed] = useState(false);
  const [pending, setPending] = useState<Record<string, "start" | "stop">>({});
  const [serviceErrors, setServiceErrors] = useState<Record<string, boolean>>(
    {},
  );
  const [portInputs, setPortInputs] = useState({
    http: "",
    https: "",
    apache: "",
  });
  const [portsDirty, setPortsDirty] = useState(false);
  const [portsSaving, setPortsSaving] = useState(false);
  const [portsError, setPortsError] = useState<TranslationKey | null>(null);
  const [portsNotice, setPortsNotice] = useState(false);
  const [logTarget, setLogTarget] = useState<{
    kind: WebServiceKind;
    version?: string;
  } | null>(null);
  const [logText, setLogText] = useState<string | null>(null);
  const [logLoading, setLogLoading] = useState(false);
  const [logFailed, setLogFailed] = useState(false);
  const loadRequest = useRef(0);
  const logRequest = useRef(0);

  const loadStatus = useCallback(async () => {
    const request = loadRequest.current + 1;
    loadRequest.current = request;
    setLoading(true);
    setLoadFailed(false);
    try {
      const next = await getWebStatus();
      if (loadRequest.current === request) {
        setStatus(next);
        setPortsDirty(false);
      }
    } catch {
      if (loadRequest.current === request) {
        setLoadFailed(true);
      }
    } finally {
      if (loadRequest.current === request) {
        setLoading(false);
      }
    }
  }, []);

  useEffect(() => {
    void loadStatus();
  }, [loadStatus]);

  useEffect(() => {
    return () => {
      loadRequest.current += 1;
      logRequest.current += 1;
    };
  }, []);

  useEffect(() => {
    if (!status || portsDirty) {
      return;
    }
    setPortInputs({
      http: String(status.nginx.port),
      https:
        status.nginx.httpsPort === null
          ? ""
          : String(status.nginx.httpsPort),
      apache: String(status.apache.port),
    });
  }, [status, portsDirty]);

  const portsLocked = Boolean(
    status &&
      (status.nginx.status === "running" ||
        status.nginx.status === "starting" ||
        status.apache.status === "running" ||
        status.apache.status === "starting" ||
        status.php.some(
          (pool) => pool.status === "running" || pool.status === "starting",
        )),
  );

  function handlePortChange(field: "http" | "https" | "apache", value: string) {
    setPortInputs((current) => ({ ...current, [field]: value }));
    setPortsDirty(true);
    setPortsError(null);
    setPortsNotice(false);
  }

  async function handlePortsSave() {
    if (!status || portsSaving || portsLocked) {
      return;
    }
    const values = [portInputs.http, portInputs.https, portInputs.apache].map(
      (value) => value.trim(),
    );
    if (
      values.some(
        (value) =>
          !/^\d+$/.test(value) ||
          Number(value) < 1 ||
          Number(value) > 65535,
      )
    ) {
      setPortsError("services.portsInvalid");
      return;
    }
    const parsed = values.map(Number);
    if (new Set(parsed).size !== parsed.length) {
      setPortsError("services.portsDistinct");
      return;
    }
    setPortsSaving(true);
    setPortsError(null);
    setPortsNotice(false);
    try {
      const next = await updateWebPorts(parsed[0], parsed[1], parsed[2]);
      setStatus(next);
      setPortsDirty(false);
      setPortsNotice(true);
    } catch (error) {
      const message = error instanceof Error ? error.message : "";
      if (/conflict|in use|occupied|already/i.test(message)) {
        setPortsError("services.portsConflict");
      } else if (/invalid|range/i.test(message)) {
        setPortsError("services.portsInvalid");
      } else {
        setPortsError("services.portsUpdateError");
      }
    } finally {
      setPortsSaving(false);
    }
  }

  async function handleServiceAction(
    kind: WebServiceKind,
    action: "start" | "stop",
    version?: string,
  ) {
    const key = webServiceKey(kind, version);
    if (pending[key]) {
      return;
    }
    setPending((current) => ({ ...current, [key]: action }));
    setServiceErrors((current) => {
      const next = { ...current };
      delete next[key];
      return next;
    });
    try {
      const next =
        action === "start"
          ? await startWebService(kind, version)
          : await stopWebService(kind, version);
      setStatus(next);
    } catch {
      setServiceErrors((current) => ({ ...current, [key]: true }));
    } finally {
      setPending((current) => {
        const next = { ...current };
        delete next[key];
        return next;
      });
    }
  }

  const loadLog = useCallback(
    async (kind: WebServiceKind, version?: string) => {
      const request = logRequest.current + 1;
      logRequest.current = request;
      setLogLoading(true);
      setLogFailed(false);
      try {
        const text = await getWebLog(kind, version);
        if (logRequest.current === request) {
          setLogText(text);
        }
      } catch {
        if (logRequest.current === request) {
          setLogFailed(true);
          setLogText(null);
        }
      } finally {
        if (logRequest.current === request) {
          setLogLoading(false);
        }
      }
    },
    [],
  );

  function openLog(kind: WebServiceKind, version?: string) {
    setLogTarget({ kind, version });
    setLogText(null);
    setLogFailed(false);
    void loadLog(kind, version);
  }

  function handleLogOpenChange(open: boolean) {
    if (!open) {
      logRequest.current += 1;
      setLogTarget(null);
      setLogText(null);
      setLogFailed(false);
      setLogLoading(false);
    }
  }

  const logName = logTarget
    ? webServiceName(logTarget.kind, logTarget.version)
    : "";

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <p className="text-xs text-muted-foreground">
          {t("services.webSubtitle")}
        </p>
        <Button
          size="sm"
          variant="outline"
          disabled={loading}
          aria-label={t("services.webRefresh")}
          onClick={() => void loadStatus()}
        >
          <RefreshCw className={loading ? "animate-spin" : undefined} />
          {t("services.webRefresh")}
        </Button>
      </div>

      {loading && !status ? (
        <Card>
          <CardContent className="flex items-center gap-2 py-10 text-sm text-muted-foreground">
            <Loader2 className="size-4 animate-spin" />
            {t("services.webLoading")}
          </CardContent>
        </Card>
      ) : loadFailed && !status ? (
        <Card>
          <CardContent className="space-y-3 py-8">
            <div
              role="alert"
              className="flex items-start gap-2 rounded-lg bg-destructive/5 px-3.5 py-2.5 text-xs text-destructive ring-1 ring-destructive/15 ring-inset"
            >
              <CircleAlert className="mt-0.5 size-3.5 shrink-0" />
              <span>{t("services.webLoadError")}</span>
            </div>
            <Button
              size="sm"
              variant="outline"
              onClick={() => void loadStatus()}
            >
              <RefreshCw />
              {t("services.webRetry")}
            </Button>
          </CardContent>
        </Card>
      ) : status ? (
        <>
          {loadFailed ? (
            <div
              role="alert"
              className="flex items-start gap-2 rounded-lg bg-destructive/5 px-3.5 py-2.5 text-xs text-destructive ring-1 ring-destructive/15 ring-inset"
            >
              <CircleAlert className="mt-0.5 size-3.5 shrink-0" />
              <span>{t("services.webLoadError")}</span>
            </div>
          ) : null}

          <Card>
            <CardHeader>
              <div className="flex items-center gap-3">
                <span
                  className={cn(
                    "flex size-10 items-center justify-center rounded-xl ring-1 ring-inset",
                    webAccents.nginx,
                  )}
                >
                  <Settings2 className="size-5" />
                </span>
                <div>
                  <CardTitle className="text-base">
                    {t("services.portsTitle")}
                  </CardTitle>
                  <CardDescription>
                    {t("services.portsDescription")}
                  </CardDescription>
                </div>
              </div>
            </CardHeader>
            <CardContent className="space-y-3">
              <div className="grid gap-3 sm:grid-cols-3">
                <div className="space-y-1.5">
                  <Label
                    htmlFor="web-port-http"
                    className="text-[11px] text-muted-foreground"
                  >
                    {t("services.portNginxHttp")}
                  </Label>
                  <Input
                    id="web-port-http"
                    type="number"
                    min={1}
                    max={65535}
                    inputMode="numeric"
                    value={portInputs.http}
                    disabled={portsLocked || portsSaving}
                    aria-invalid={portsError ? true : undefined}
                    className="font-mono"
                    onChange={(event) =>
                      handlePortChange("http", event.target.value)
                    }
                  />
                </div>
                <div className="space-y-1.5">
                  <Label
                    htmlFor="web-port-https"
                    className="text-[11px] text-muted-foreground"
                  >
                    {t("services.portNginxHttps")}
                  </Label>
                  <Input
                    id="web-port-https"
                    type="number"
                    min={1}
                    max={65535}
                    inputMode="numeric"
                    value={portInputs.https}
                    disabled={portsLocked || portsSaving}
                    aria-invalid={portsError ? true : undefined}
                    className="font-mono"
                    onChange={(event) =>
                      handlePortChange("https", event.target.value)
                    }
                  />
                </div>
                <div className="space-y-1.5">
                  <Label
                    htmlFor="web-port-apache"
                    className="text-[11px] text-muted-foreground"
                  >
                    {t("services.portApache")}
                  </Label>
                  <Input
                    id="web-port-apache"
                    type="number"
                    min={1}
                    max={65535}
                    inputMode="numeric"
                    value={portInputs.apache}
                    disabled={portsLocked || portsSaving}
                    aria-invalid={portsError ? true : undefined}
                    className="font-mono"
                    onChange={(event) =>
                      handlePortChange("apache", event.target.value)
                    }
                  />
                </div>
              </div>

              {portsLocked ? (
                <p className="flex items-start gap-1.5 text-xs text-muted-foreground">
                  <CircleAlert className="mt-0.5 size-3.5 shrink-0" />
                  {t("services.portsLocked")}
                </p>
              ) : null}
              {portsError ? (
                <p
                  role="alert"
                  className="flex items-start gap-1.5 text-xs text-destructive"
                >
                  <CircleAlert className="mt-0.5 size-3.5 shrink-0" />
                  {t(portsError)}
                </p>
              ) : null}
              {portsNotice ? (
                <p
                  role="status"
                  className="flex items-start gap-1.5 text-xs text-emerald-700 dark:text-emerald-400"
                >
                  <CheckCircle2 className="mt-0.5 size-3.5 shrink-0" />
                  {t("services.portsUpdated")}
                </p>
              ) : null}
            </CardContent>
            <CardFooter className="justify-end border-t border-border/70 pt-4">
              <Button
                size="sm"
                disabled={portsLocked || portsSaving || loading}
                aria-label={t("services.portSave")}
                onClick={() => void handlePortsSave()}
              >
                {portsSaving ? (
                  <Loader2 className="animate-spin" />
                ) : (
                  <Settings2 />
                )}
                {portsSaving
                  ? t("services.portSaving")
                  : t("services.portSave")}
              </Button>
            </CardFooter>
          </Card>

          <div className="grid gap-4 lg:grid-cols-2">
            <WebServiceCard
              kind="nginx"
              info={status.nginx}
              pendingAction={pending[webServiceKey("nginx")]}
              failed={Boolean(serviceErrors[webServiceKey("nginx")])}
              onAction={(kind, action) =>
                void handleServiceAction(kind, action)
              }
              onLog={(kind) => openLog(kind)}
            />
            <WebServiceCard
              kind="apache"
              info={status.apache}
              pendingAction={pending[webServiceKey("apache")]}
              failed={Boolean(serviceErrors[webServiceKey("apache")])}
              onAction={(kind, action) =>
                void handleServiceAction(kind, action)
              }
              onLog={(kind) => openLog(kind)}
            />
          </div>

          <Card>
            <CardHeader className="border-b border-border/70 pb-4">
              <div className="flex items-center gap-3">
                <span
                  className={cn(
                    "flex size-10 items-center justify-center rounded-xl ring-1 ring-inset",
                    webAccents.php,
                  )}
                >
                  <Code2 className="size-5" />
                </span>
                <div>
                  <CardTitle className="text-base">
                    {t("services.phpPools")}
                  </CardTitle>
                  <CardDescription>
                    {t("services.phpPoolsDescription")}
                  </CardDescription>
                </div>
              </div>
              <CardAction>
                <Badge variant="outline">
                  {t("services.phpPoolInstances", {
                    count: status.php.length,
                  })}
                </Badge>
              </CardAction>
            </CardHeader>
            <CardContent className="pt-1">
              {status.php.length === 0 ? (
                <p className="py-6 text-center text-sm text-muted-foreground">
                  {t("services.phpPoolsEmpty")}
                </p>
              ) : (
                <div className="divide-y divide-border/60">
                  {status.php.map((pool) => (
                    <PhpPoolRow
                      key={pool.version}
                      pool={pool}
                      pendingAction={
                        pending[webServiceKey("php", pool.version)]
                      }
                      failed={Boolean(
                        serviceErrors[webServiceKey("php", pool.version)],
                      )}
                      onAction={(action) =>
                        void handleServiceAction("php", action, pool.version)
                      }
                      onLog={() => openLog("php", pool.version)}
                    />
                  ))}
                </div>
              )}
            </CardContent>
          </Card>
        </>
      ) : null}

      <Dialog open={logTarget !== null} onOpenChange={handleLogOpenChange}>
        <DialogContent className="sm:max-w-2xl">
          <DialogHeader>
            <DialogTitle>
              {t("services.webLogTitle", { name: logName })}
            </DialogTitle>
            <DialogDescription>
              {t("services.webLogDescription", { name: logName })}
            </DialogDescription>
          </DialogHeader>
          <ScrollArea className="h-72 w-full rounded-lg border border-border/70 bg-muted/40">
            <div className="min-h-full p-3.5">
              {logLoading ? (
                <span className="flex items-center gap-2 text-xs text-muted-foreground">
                  <Loader2 className="size-3.5 animate-spin" />
                  {t("services.webLogLoading")}
                </span>
              ) : logFailed ? (
                <span
                  role="alert"
                  className="flex items-start gap-1.5 text-xs text-destructive"
                >
                  <CircleAlert className="mt-0.5 size-3.5 shrink-0" />
                  {t("services.webLogError")}
                </span>
              ) : logText && logText.trim().length > 0 ? (
                <pre className="font-mono text-[11px] leading-relaxed break-all whitespace-pre-wrap">
                  {logText}
                </pre>
              ) : (
                <span className="text-xs text-muted-foreground">
                  {t("services.webLogEmpty")}
                </span>
              )}
            </div>
          </ScrollArea>
          <DialogFooter>
            <Button
              variant="outline"
              disabled={logLoading || logTarget === null}
              onClick={() => {
                if (logTarget) {
                  void loadLog(logTarget.kind, logTarget.version);
                }
              }}
            >
              <RefreshCw className={logLoading ? "animate-spin" : undefined} />
              {t("services.webLogRefresh")}
            </Button>
            <DialogClose asChild>
              <Button>{t("common.close")}</Button>
            </DialogClose>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  );
}

function WebServiceCard({
  kind,
  info,
  pendingAction,
  failed,
  onAction,
  onLog,
}: {
  kind: "nginx" | "apache";
  info: WebServiceInfo;
  pendingAction?: "start" | "stop";
  failed: boolean;
  onAction: (kind: "nginx" | "apache", action: "start" | "stop") => void;
  onLog: (kind: "nginx" | "apache") => void;
}) {
  const { t } = useI18n();
  const Icon: LucideIcon = kind === "nginx" ? Globe : Server;
  const name = webServiceName(kind);
  const isRunning = info.status === "running";
  const isStarting = info.status === "starting";
  const busy = Boolean(pendingAction) || isStarting;
  const displayStatus: ServiceStatus =
    pendingAction === "start" ? "starting" : info.status;
  const actionLabel = pendingAction
    ? pendingAction === "stop"
      ? t("services.stopping")
      : t("services.starting")
    : isStarting
      ? t("services.starting")
      : isRunning
        ? t("common.stop")
        : t("common.start");
  const ActionIcon = busy ? Loader2 : isRunning ? Square : Play;
  const descriptionKey: TranslationKey =
    kind === "nginx"
      ? "services.webNginxDescription"
      : "services.webApacheDescription";

  return (
    <Card>
      <CardHeader>
        <div className="flex items-center gap-3">
          <span
            className={cn(
              "flex size-10 items-center justify-center rounded-xl ring-1 ring-inset",
              webAccents[kind],
            )}
          >
            <Icon className="size-5" />
          </span>
          <div>
            <div className="flex flex-wrap items-center gap-2">
              <CardTitle className="text-base">{name}</CardTitle>
              <span className="font-mono text-[11px] text-muted-foreground">
                {info.version ? `v${info.version}` : "-"}
              </span>
            </div>
            <CardDescription>{t(descriptionKey)}</CardDescription>
          </div>
        </div>
        <CardAction>
          <div className="flex flex-col items-end gap-1.5">
            <Badge variant={info.installed ? "success" : "secondary"}>
              {info.installed ? <CheckCircle2 /> : <CircleAlert />}
              {info.installed
                ? t("services.installed")
                : t("services.notInstalled")}
            </Badge>
            {info.installed ? (
              <div className="flex flex-wrap items-center justify-end gap-1.5">
                <StatusBadge status={displayStatus} />
                {displayStatus === "running" && info.pid !== null ? (
                  <Badge variant="outline" className="font-mono">
                    {t("services.pid", { pid: info.pid })}
                  </Badge>
                ) : null}
              </div>
            ) : null}
          </div>
        </CardAction>
      </CardHeader>
      <CardContent>
        <div className="flex flex-wrap items-center gap-2 rounded-lg border border-border/70 bg-muted/40 px-3.5 py-3">
          <Badge variant="outline" className="font-mono">
            HTTP :{info.port}
          </Badge>
          {info.httpsPort !== null ? (
            <Badge variant="outline" className="font-mono">
              HTTPS :{info.httpsPort}
            </Badge>
          ) : null}
        </div>
        {failed ? (
          <p
            role="alert"
            className="mt-2 flex items-start gap-1.5 text-xs text-destructive"
          >
            <CircleAlert className="mt-0.5 size-3.5 shrink-0" />
            {t("services.webServiceError")}
          </p>
        ) : null}
      </CardContent>
      <CardFooter className="flex-wrap justify-between gap-2 border-t border-border/70 pt-4">
        <Button
          size="sm"
          variant={isRunning ? "outline" : "default"}
          className={
            isRunning
              ? "border-destructive/30 text-destructive hover:bg-destructive/10 hover:text-destructive"
              : undefined
          }
          disabled={!info.installed || busy}
          aria-label={`${actionLabel} ${name}`}
          onClick={() => onAction(kind, isRunning ? "stop" : "start")}
        >
          <ActionIcon className={busy ? "animate-spin" : undefined} />
          {actionLabel}
        </Button>
        <Button
          size="sm"
          variant="outline"
          disabled={!info.installed}
          aria-label={`${t("services.viewLog")} ${name}`}
          onClick={() => onLog(kind)}
        >
          <ScrollText />
          {t("services.viewLog")}
        </Button>
      </CardFooter>
    </Card>
  );
}

function PhpPoolRow({
  pool,
  pendingAction,
  failed,
  onAction,
  onLog,
}: {
  pool: PhpPoolInfo;
  pendingAction?: "start" | "stop";
  failed: boolean;
  onAction: (action: "start" | "stop") => void;
  onLog: () => void;
}) {
  const { t } = useI18n();
  const isRunning = pool.status === "running";
  const isStarting = pool.status === "starting";
  const busy = Boolean(pendingAction) || isStarting;
  const displayStatus: ServiceStatus =
    pendingAction === "start" ? "starting" : pool.status;
  const actionLabel = pendingAction
    ? pendingAction === "stop"
      ? t("services.stopping")
      : t("services.starting")
    : isStarting
      ? t("services.starting")
      : isRunning
        ? t("common.stop")
        : t("common.start");
  const ActionIcon = busy ? Loader2 : isRunning ? Square : Play;
  const name = `PHP ${pool.version}`;

  return (
    <div className="py-3 first:pt-0 last:pb-0">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex min-w-0 items-center gap-3">
          <span
            className={cn(
              "flex size-9 shrink-0 items-center justify-center rounded-lg ring-1 ring-inset",
              webAccents.php,
            )}
          >
            <Code2 className="size-4" />
          </span>
          <div className="min-w-0">
            <div className="flex flex-wrap items-center gap-2">
              <p className="truncate text-sm font-medium">PHP</p>
              <span className="font-mono text-[11px] text-muted-foreground">
                v{pool.version}
              </span>
              {!pool.installed ? (
                <Badge variant="secondary">
                  {t("services.notInstalled")}
                </Badge>
              ) : null}
            </div>
            <div className="mt-1 flex flex-wrap items-center gap-1.5">
              <StatusBadge status={displayStatus} />
              <Badge variant="outline" className="font-mono">
                :{pool.port}
              </Badge>
              {displayStatus === "running" && pool.pid !== null ? (
                <Badge variant="outline" className="font-mono">
                  {t("services.pid", { pid: pool.pid })}
                </Badge>
              ) : null}
            </div>
          </div>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <Button
            size="sm"
            variant={isRunning ? "outline" : "default"}
            className={
              isRunning
                ? "border-destructive/30 text-destructive hover:bg-destructive/10 hover:text-destructive"
                : undefined
            }
            disabled={!pool.installed || busy}
            aria-label={`${actionLabel} ${name}`}
            onClick={() => onAction(isRunning ? "stop" : "start")}
          >
            <ActionIcon className={busy ? "animate-spin" : undefined} />
            {actionLabel}
          </Button>
          <Button
            size="sm"
            variant="outline"
            disabled={!pool.installed}
            aria-label={`${t("services.viewLog")} ${name}`}
            onClick={onLog}
          >
            <ScrollText />
            {t("services.viewLog")}
          </Button>
        </div>
      </div>
      {failed ? (
        <p
          role="alert"
          className="mt-2 flex items-start gap-1.5 text-xs text-destructive"
        >
          <CircleAlert className="mt-0.5 size-3.5 shrink-0" />
          {t("services.webServiceError")}
        </p>
      ) : null}
    </div>
  );
}
