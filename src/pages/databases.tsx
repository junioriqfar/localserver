import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import {
  CircleAlert,
  CircleCheck,
  Database,
  DatabaseZap,
  Eye,
  EyeOff,
  ExternalLink,
  HardDrive,
  KeyRound,
  Loader2,
  Network,
  Pencil,
  Play,
  Plus,
  RefreshCw,
  ScrollText,
  ShieldCheck,
  Square,
  Tag,
  UserRound,
  type LucideIcon,
} from "lucide-react";

import { PageHeader } from "@/components/page-header";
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
import { Separator } from "@/components/ui/separator";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import {
  createDatabase,
  getDatabaseLog,
  getDatabaseProvisioning,
  getDatabaseStatus,
  initializeDatabase,
  startDatabase,
  stopDatabase,
  updateDatabasePort,
} from "@/lib/api";
import { useI18n, type TranslationKey } from "@/lib/i18n";
import type {
  AppSnapshot,
  DatabaseKind,
  DatabaseProvisioning,
  DatabaseStatus,
  DatabaseStatusEntry,
  ProvisionedDatabase,
  ServiceStatus,
} from "@/lib/types";

const engines: {
  id: DatabaseKind;
  title: TranslationKey;
  description: TranslationKey;
  icon: LucideIcon;
  accent: string;
}[] = [
  {
    id: "mysql",
    title: "databases.mysqlTitle",
    description: "databases.mysqlDescription",
    icon: Database,
    accent:
      "bg-emerald-500/10 text-emerald-600 ring-emerald-500/15 dark:text-emerald-400",
  },
  {
    id: "postgres",
    title: "databases.postgresTitle",
    description: "databases.postgresDescription",
    icon: Database,
    accent:
      "bg-teal-500/10 text-teal-600 ring-teal-500/15 dark:text-teal-400",
  },
];

export function DatabasesPage({ snapshot }: { snapshot: AppSnapshot }) {
  const { t } = useI18n();
  const [status, setStatus] = useState<DatabaseStatus | null>(null);
  const [provisioning, setProvisioning] = useState<DatabaseProvisioning>({
    mysql: [],
    postgres: [],
  });
  const [provisioningFailed, setProvisioningFailed] = useState(false);
  const [loading, setLoading] = useState(true);
  const [loadFailed, setLoadFailed] = useState(false);
  const [initializing, setInitializing] = useState<DatabaseKind | null>(null);
  const [initializeError, setInitializeError] =
    useState<DatabaseKind | null>(null);
  const [servicePending, setServicePending] = useState<{
    kind: DatabaseKind;
    action: "start" | "stop";
  } | null>(null);
  const [serviceError, setServiceError] = useState<DatabaseKind | null>(null);
  const [portTarget, setPortTarget] = useState<DatabaseKind | null>(null);
  const [portInput, setPortInput] = useState("");
  const [portError, setPortError] = useState<string | null>(null);
  const [portSaving, setPortSaving] = useState(false);
  const [logTarget, setLogTarget] = useState<DatabaseKind | null>(null);
  const [logText, setLogText] = useState<string | null>(null);
  const [logLoading, setLogLoading] = useState(false);
  const [logFailed, setLogFailed] = useState(false);
  const logRequest = useRef(0);
  const [visiblePasswords, setVisiblePasswords] = useState<
    Record<DatabaseKind, boolean>
  >({ mysql: false, postgres: false });

  const loadStatus = useCallback(async () => {
    setLoading(true);
    setLoadFailed(false);
    const [statusResult, provisioningResult] = await Promise.allSettled([
      getDatabaseStatus(),
      getDatabaseProvisioning(),
    ]);
    if (statusResult.status === "fulfilled") {
      setStatus(statusResult.value);
    } else {
      setLoadFailed(true);
    }
    if (provisioningResult.status === "fulfilled") {
      setProvisioning(provisioningResult.value);
      setProvisioningFailed(false);
    } else {
      setProvisioningFailed(true);
    }
    setLoading(false);
  }, []);

  useEffect(() => {
    void loadStatus();
  }, [loadStatus]);

  function findEntry(kind: DatabaseKind): DatabaseStatusEntry | undefined {
    return status?.databases.find((item) => item.kind === kind);
  }

  async function handleInitialize(kind: DatabaseKind, version: string) {
    setInitializing(kind);
    setInitializeError(null);
    try {
      const next = await initializeDatabase(kind, version);
      setStatus(next);
    } catch {
      setInitializeError(kind);
    } finally {
      setInitializing(null);
    }
  }

  async function handleServiceAction(
    kind: DatabaseKind,
    action: "start" | "stop",
  ) {
    setServicePending({ kind, action });
    setServiceError(null);
    try {
      const next =
        action === "start"
          ? await startDatabase(kind)
          : await stopDatabase(kind);
      setStatus(next);
    } catch {
      setServiceError(kind);
    } finally {
      setServicePending(null);
    }
  }

  function openPortDialog(kind: DatabaseKind) {
    const entry = findEntry(kind);
    if (!entry || entry.status === "running") {
      return;
    }
    setPortTarget(kind);
    setPortInput(String(entry.port));
    setPortError(null);
  }

  function portErrorMessage(error: unknown): string {
    const message = error instanceof Error ? error.message : "";
    if (/conflict|in use|occupied|already/i.test(message)) {
      return t("databases.portConflict");
    }
    if (/invalid|range/i.test(message)) {
      return t("databases.portInvalid");
    }
    return t("databases.portUpdateError");
  }

  async function handlePortSave() {
    if (!portTarget || portSaving) {
      return;
    }
    const trimmed = portInput.trim();
    const parsed = Number(trimmed);
    if (
      !/^\d+$/.test(trimmed) ||
      !Number.isInteger(parsed) ||
      parsed < 1 ||
      parsed > 65535
    ) {
      setPortError(t("databases.portInvalid"));
      return;
    }
    setPortSaving(true);
    setPortError(null);
    try {
      const next = await updateDatabasePort(portTarget, parsed);
      setStatus(next);
      setPortTarget(null);
      setPortInput("");
    } catch (error) {
      setPortError(portErrorMessage(error));
    } finally {
      setPortSaving(false);
    }
  }

  const loadLog = useCallback(async (kind: DatabaseKind) => {
    const request = logRequest.current + 1;
    logRequest.current = request;
    setLogLoading(true);
    setLogFailed(false);
    try {
      const text = await getDatabaseLog(kind);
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
  }, []);

  function openLogDialog(kind: DatabaseKind) {
    setLogTarget(kind);
    setLogText(null);
    setLogFailed(false);
    void loadLog(kind);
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

  function togglePassword(kind: DatabaseKind) {
    setVisiblePasswords((current) => ({ ...current, [kind]: !current[kind] }));
  }

  function handleProvisioningUpdate(next: DatabaseProvisioning) {
    setProvisioning(next);
    setProvisioningFailed(false);
  }

  const portEngine = engines.find((engine) => engine.id === portTarget);
  const logEngine = engines.find((engine) => engine.id === logTarget);
  const portEngineName = portEngine ? t(portEngine.title) : "";
  const logEngineName = logEngine ? t(logEngine.title) : "";
  const actionsBusy =
    initializing !== null || servicePending !== null || portSaving;

  return (
    <>
      <PageHeader
        icon={Database}
        title={t("databases.title")}
        description={t("databases.subtitle")}
        action={
          <Button
            size="sm"
            variant="outline"
            disabled={loading || actionsBusy}
            aria-label={t("databases.refresh")}
            onClick={() => void loadStatus()}
          >
            <RefreshCw className={loading ? "animate-spin" : undefined} />
            {t("databases.refresh")}
          </Button>
        }
      />

      {loading && !status ? (
        <Card>
          <CardContent className="flex items-center gap-2 py-10 text-sm text-muted-foreground">
            <Loader2 className="size-4 animate-spin" />
            {t("databases.loading")}
          </CardContent>
        </Card>
      ) : loadFailed ? (
        <Card>
          <CardContent className="space-y-3 py-8">
            <div
              role="alert"
              className="flex items-start gap-2 rounded-lg bg-destructive/5 px-3.5 py-2.5 text-xs text-destructive ring-1 ring-destructive/15 ring-inset"
            >
              <CircleAlert className="mt-0.5 size-3.5 shrink-0" />
              <span>{t("databases.loadError")}</span>
            </div>
            <Button
              size="sm"
              variant="outline"
              onClick={() => void loadStatus()}
            >
              <RefreshCw />
              {t("databases.retry")}
            </Button>
          </CardContent>
        </Card>
      ) : (
        <div className="grid gap-4 lg:grid-cols-2">
          {engines.map((engine) => {
            const Icon = engine.icon;
            const service = snapshot.services.find(
              (item) => item.id === engine.id,
            );
            const entry = findEntry(engine.id);
            const installed = entry?.installed ?? false;
            const initialized = entry?.initialized ?? false;
            const credential = entry?.credential ?? null;
            const version = entry?.version ?? service?.version ?? null;
            const port = entry?.port ?? credential?.port ?? service?.port ?? null;
            const dataDir = `${snapshot.dataDir}/${engine.id}`;
            const serviceStatus: ServiceStatus = entry?.status ?? "stopped";
            const isRunning = serviceStatus === "running";
            const isStarting = serviceStatus === "starting";
            const pid = entry?.pid ?? null;
            const initializePending = initializing === engine.id;
            const serviceBusy = servicePending?.kind === engine.id;
            const cardPending = initializePending || serviceBusy;
            const failed = initializeError === engine.id;
            const passwordVisible = visiblePasswords[engine.id];
            const displayStatus: ServiceStatus =
              serviceBusy && servicePending?.action === "start"
                ? "starting"
                : serviceStatus;
            const ServiceIcon =
              serviceBusy || isStarting ? Loader2 : isRunning ? Square : Play;
            const serviceLabel = serviceBusy
              ? servicePending?.action === "stop"
                ? t("databases.stopping")
                : t("databases.starting")
              : isStarting
                ? t("databases.starting")
                : isRunning
                  ? t("common.stop")
                  : t("common.start");

            const badgeVariant: "secondary" | "success" | "warning" =
              !installed
                ? "secondary"
                : initialized
                  ? "success"
                  : "warning";
            const badgeLabel: TranslationKey = !installed
              ? "databases.statusNotInstalled"
              : initialized
                ? "databases.statusInitialized"
                : "databases.statusInstalled";
            const BadgeIcon = !installed
              ? CircleAlert
              : initialized
                ? ShieldCheck
                : HardDrive;

            return (
              <Card key={engine.id}>
                <CardHeader>
                  <div className="flex items-center gap-3">
                    <span
                      className={`flex size-10 items-center justify-center rounded-xl ring-1 ring-inset ${engine.accent}`}
                    >
                      <Icon className="size-5" />
                    </span>
                    <div>
                      <CardTitle className="text-base">
                        {t(engine.title)}
                      </CardTitle>
                      <CardDescription>{t(engine.description)}</CardDescription>
                    </div>
                  </div>
                  <CardAction>
                    <div className="flex flex-col items-end gap-1.5">
                      <Badge variant={badgeVariant}>
                        <BadgeIcon />
                        {t(badgeLabel)}
                      </Badge>
                      {installed ? (
                        <div className="flex flex-wrap items-center justify-end gap-1.5">
                          <StatusBadge status={displayStatus} />
                          {displayStatus === "running" && pid !== null ? (
                            <Badge
                              variant="outline"
                              className="font-mono"
                              title={t("databases.serviceStatus")}
                            >
                              {t("databases.pid", { pid })}
                            </Badge>
                          ) : null}
                        </div>
                      ) : null}
                    </div>
                  </CardAction>
                </CardHeader>
                <CardContent>
                  <div className="space-y-1 rounded-lg border border-border/70 bg-muted/40 px-3.5 py-2.5">
                    <InfoRow
                      icon={Tag}
                      label={t("common.version")}
                      value={
                        installed
                          ? (version ?? "-")
                          : t("databases.statusNotInstalled")
                      }
                    />
                    <InfoRow
                      icon={Network}
                      label={t("common.port")}
                      value={port ? String(port) : "-"}
                      action={
                        installed && initialized ? (
                          <Tooltip>
                            <TooltipTrigger asChild>
                              <span>
                                <Button
                                  type="button"
                                  variant="ghost"
                                  size="icon-xs"
                                  className="text-muted-foreground"
                                  disabled={
                                    isRunning ||
                                    cardPending ||
                                    serviceStatus === "starting"
                                  }
                                  aria-label={`${t("databases.changePort")} ${t(engine.title)}`}
                                  onClick={() => openPortDialog(engine.id)}
                                >
                                  <Pencil />
                                </Button>
                              </span>
                            </TooltipTrigger>
                            <TooltipContent>
                              {isRunning
                                ? t("databases.portLockedRunning")
                                : t("databases.changePort")}
                            </TooltipContent>
                          </Tooltip>
                        ) : null
                      }
                    />
                    <Separator className="my-2" />
                    <div className="flex items-start justify-between gap-4">
                      <span className="flex shrink-0 items-center gap-2 text-xs text-muted-foreground">
                        <HardDrive className="size-3.5 text-muted-foreground/70" />
                        {t("databases.dataDir")}
                      </span>
                      <span className="break-all text-right font-mono text-[11px] leading-relaxed">
                        {dataDir}
                      </span>
                    </div>
                  </div>

                  {!installed ? (
                    <div className="mt-3 rounded-lg border border-warning/20 bg-warning/5 px-3.5 py-2.5">
                      <p className="flex items-start gap-1.5 text-xs text-muted-foreground">
                        <CircleAlert className="mt-0.5 size-3.5 shrink-0 text-warning" />
                        <span>
                          {t("databases.notInstalledNote", {
                            name: t(engine.title),
                          })}
                        </span>
                      </p>
                      <Button className="mt-3 w-full" disabled>
                        <Database />
                        {t("databases.initialize")}
                      </Button>
                    </div>
                  ) : initialized && credential ? (
                    <div className="mt-3 rounded-lg border border-emerald-500/20 bg-emerald-500/5 px-3.5 py-3">
                      <div className="flex items-center gap-2 text-xs font-medium text-emerald-700 dark:text-emerald-400">
                        <KeyRound className="size-3.5" />
                        {t("databases.credentials")}
                      </div>
                      <div className="mt-3 grid gap-2.5 sm:grid-cols-2">
                        <div className="space-y-1">
                          <Label
                            htmlFor={`${engine.id}-username`}
                            className="text-[11px] text-muted-foreground"
                          >
                            {t("databases.username")}
                          </Label>
                          <Input
                            id={`${engine.id}-username`}
                            readOnly
                            value={credential.username}
                            className="h-8 font-mono text-xs"
                          />
                        </div>
                        <div className="space-y-1">
                          <Label
                            htmlFor={`${engine.id}-password`}
                            className="text-[11px] text-muted-foreground"
                          >
                            {t("databases.password")}
                          </Label>
                          <div className="relative">
                            <Input
                              id={`${engine.id}-password`}
                              readOnly
                              type={passwordVisible ? "text" : "password"}
                              value={credential.password}
                              aria-label={`${t("databases.password")} ${t(engine.title)}`}
                              className="h-8 pr-9 font-mono text-xs"
                            />
                            <Tooltip>
                              <TooltipTrigger asChild>
                                <Button
                                  type="button"
                                  variant="ghost"
                                  size="icon-xs"
                                  className="absolute top-1/2 right-1 -translate-y-1/2"
                                  aria-label={`${
                                    passwordVisible
                                      ? t("databases.hidePassword")
                                      : t("databases.showPassword")
                                  } ${t(engine.title)}`}
                                  onClick={() => togglePassword(engine.id)}
                                >
                                  {passwordVisible ? <EyeOff /> : <Eye />}
                                </Button>
                              </TooltipTrigger>
                              <TooltipContent>
                                {passwordVisible
                                  ? t("databases.hidePassword")
                                  : t("databases.showPassword")}
                              </TooltipContent>
                            </Tooltip>
                          </div>
                        </div>
                      </div>

                      <div className="mt-3 flex flex-wrap items-center gap-x-4 gap-y-1.5 text-[11px] text-muted-foreground">
                        <span className="inline-flex items-center gap-1.5">
                          <Network className="size-3" />
                          {t("common.port")}
                          <span className="font-mono font-medium text-foreground">
                            {entry?.port ?? credential.port}
                          </span>
                        </span>
                        <span className="inline-flex min-w-0 items-center gap-1.5">
                          <HardDrive className="size-3 shrink-0" />
                          {t("databases.dataDir")}
                          <span className="break-all font-mono font-medium text-foreground">
                            {dataDir}
                          </span>
                        </span>
                      </div>
                      <p className="mt-3 flex items-start gap-1.5 border-t border-emerald-500/15 pt-2.5 text-[11px] leading-relaxed text-muted-foreground">
                        <ShieldCheck className="mt-0.5 size-3.5 shrink-0 text-emerald-600 dark:text-emerald-400" />
                        {t("databases.credentialsNote")}
                      </p>
                    </div>
                  ) : (
                    <>
                      <Button
                        className="mt-3 w-full"
                        disabled={initializePending}
                        aria-label={`${
                          initializePending
                            ? t("databases.initializing")
                            : t("databases.initialize")
                        } ${t(engine.title)}`}
                        onClick={() =>
                          void handleInitialize(engine.id, version ?? "")
                        }
                      >
                        {initializePending ? (
                          <Loader2 className="animate-spin" />
                        ) : (
                          <Database />
                        )}
                        {initializePending
                          ? t("databases.initializing")
                          : t("databases.initialize")}
                      </Button>
                      <p className="mt-2 text-[11px] leading-relaxed text-muted-foreground">
                        {t("databases.initializeHint")}
                      </p>
                      {failed ? (
                        <p
                          role="alert"
                          className="mt-2 flex items-start gap-1.5 text-xs text-destructive"
                        >
                          <CircleAlert className="mt-0.5 size-3.5 shrink-0" />
                          {t("databases.initializeError")}
                        </p>
                      ) : null}
                    </>
                  )}

                  {initialized ? (
                    <>
                      <Button
                        size="sm"
                        variant={isRunning ? "outline" : "default"}
                        className={
                          isRunning
                            ? "mt-3 w-full border-destructive/30 text-destructive hover:bg-destructive/10 hover:text-destructive"
                            : "mt-3 w-full"
                        }
                        disabled={
                          cardPending ||
                          isStarting ||
                          displayStatus === "starting"
                        }
                        aria-label={`${
                          serviceBusy
                            ? serviceLabel
                            : isRunning
                              ? t("databases.stopService")
                              : t("databases.startService")
                        } ${t(engine.title)}`}
                        onClick={() =>
                          void handleServiceAction(
                            engine.id,
                            isRunning ? "stop" : "start",
                          )
                        }
                      >
                        <ServiceIcon
                          className={
                            serviceBusy || isStarting
                              ? "animate-spin"
                              : undefined
                          }
                        />
                        {serviceLabel}
                      </Button>
                      {serviceError === engine.id ? (
                        <p
                          role="alert"
                          className="mt-2 flex items-start gap-1.5 text-xs text-destructive"
                        >
                          <CircleAlert className="mt-0.5 size-3.5 shrink-0" />
                          {t("databases.serviceError")}
                        </p>
                      ) : null}
                    </>
                  ) : null}
                </CardContent>

                <CardFooter className="flex-wrap justify-between gap-3 border-t border-border/70 pt-4">
                  <Badge variant="outline" className="font-mono">
                    127.0.0.1:{port ?? "-"}
                  </Badge>
                  <div className="flex flex-wrap items-center gap-2">
                    <Tooltip>
                      <TooltipTrigger asChild>
                        <span tabIndex={installed ? undefined : 0}>
                          <Button
                            size="sm"
                            variant="outline"
                            disabled={!installed}
                            aria-label={`${t("databases.viewLog")} ${t(engine.title)}`}
                            onClick={() => openLogDialog(engine.id)}
                          >
                            <ScrollText />
                            {t("databases.viewLog")}
                          </Button>
                        </span>
                      </TooltipTrigger>
                      <TooltipContent>
                        {installed
                          ? t("databases.viewLog")
                          : t("databases.notInstalledNote", {
                              name: t(engine.title),
                            })}
                      </TooltipContent>
                    </Tooltip>
                    <Tooltip>
                      <TooltipTrigger asChild>
                        <span tabIndex={0}>
                          <Button size="sm" variant="outline" disabled>
                            <ExternalLink />
                            {t("databases.openAdminer")}
                          </Button>
                        </span>
                      </TooltipTrigger>
                      <TooltipContent>
                        {t("databases.adminerSoon")}
                      </TooltipContent>
                    </Tooltip>
                  </div>
                </CardFooter>
              </Card>
            );
          })}
        </div>
      )}

      {status && !loadFailed ? (
        <div className="mt-4 grid gap-4 lg:grid-cols-2">
          {engines.map((engine) => {
            const entry = findEntry(engine.id);
            return (
              <ProvisioningCard
                key={engine.id}
                kind={engine.id}
                engineName={t(engine.title)}
                serviceRunning={entry?.status === "running"}
                port={entry?.port ?? null}
                entries={provisioning[engine.id]}
                loadFailed={provisioningFailed}
                onCreated={handleProvisioningUpdate}
              />
            );
          })}
        </div>
      ) : null}

      <p className="mt-4 text-xs text-muted-foreground">
        {t("databases.adminerSoon")}
      </p>

      <Dialog
        open={portTarget !== null}
        onOpenChange={(open) => {
          if (!open && !portSaving) {
            setPortTarget(null);
            setPortError(null);
          }
        }}
      >
        <DialogContent className="sm:max-w-sm">
          <DialogHeader>
            <DialogTitle>
              {t("databases.portDialogTitle", { name: portEngineName })}
            </DialogTitle>
            <DialogDescription>
              {t("databases.portDialogDescription")}
            </DialogDescription>
          </DialogHeader>
          <div className="space-y-1.5">
            <Label htmlFor="database-port">{t("databases.portLabel")}</Label>
            <Input
              id="database-port"
              type="number"
              min={1}
              max={65535}
              inputMode="numeric"
              value={portInput}
              disabled={portSaving}
              aria-invalid={portError ? true : undefined}
              className="font-mono"
              onChange={(event) => {
                setPortInput(event.target.value);
                if (portError) {
                  setPortError(null);
                }
              }}
              onKeyDown={(event) => {
                if (event.key === "Enter") {
                  event.preventDefault();
                  void handlePortSave();
                }
              }}
            />
            {portError ? (
              <p
                role="alert"
                className="flex items-start gap-1.5 text-xs text-destructive"
              >
                <CircleAlert className="mt-0.5 size-3.5 shrink-0" />
                {portError}
              </p>
            ) : null}
          </div>
          <DialogFooter>
            <Button
              variant="outline"
              disabled={portSaving}
              onClick={() => {
                setPortTarget(null);
                setPortError(null);
              }}
            >
              {t("common.cancel")}
            </Button>
            <Button disabled={portSaving} onClick={() => void handlePortSave()}>
              {portSaving ? (
                <Loader2 className="animate-spin" />
              ) : (
                <Pencil />
              )}
              {portSaving ? t("databases.saving") : t("databases.save")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <Dialog open={logTarget !== null} onOpenChange={handleLogOpenChange}>
        <DialogContent className="sm:max-w-2xl">
          <DialogHeader>
            <DialogTitle>
              {t("databases.logTitle", { name: logEngineName })}
            </DialogTitle>
            <DialogDescription>
              {t("databases.logDescription", { name: logEngineName })}
            </DialogDescription>
          </DialogHeader>
          <ScrollArea className="h-72 w-full rounded-lg border border-border/70 bg-muted/40">
            <div className="min-h-full p-3.5">
              {logLoading ? (
                <span className="flex items-center gap-2 text-xs text-muted-foreground">
                  <Loader2 className="size-3.5 animate-spin" />
                  {t("databases.logLoading")}
                </span>
              ) : logFailed ? (
                <span
                  role="alert"
                  className="flex items-start gap-1.5 text-xs text-destructive"
                >
                  <CircleAlert className="mt-0.5 size-3.5 shrink-0" />
                  {t("databases.logError")}
                </span>
              ) : logText && logText.trim().length > 0 ? (
                <pre className="font-mono text-[11px] leading-relaxed break-all whitespace-pre-wrap">
                  {logText}
                </pre>
              ) : (
                <span className="text-xs text-muted-foreground">
                  {t("databases.logEmpty")}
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
                  void loadLog(logTarget);
                }
              }}
            >
              <RefreshCw className={logLoading ? "animate-spin" : undefined} />
              {t("databases.logRefresh")}
            </Button>
            <DialogClose asChild>
              <Button>{t("common.close")}</Button>
            </DialogClose>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </>
  );
}

const databaseIdentifierPattern = /^[a-z_][a-z0-9_]{0,62}$/;

function ProvisioningCard({
  kind,
  engineName,
  serviceRunning,
  port,
  entries,
  loadFailed,
  onCreated,
}: {
  kind: DatabaseKind;
  engineName: string;
  serviceRunning: boolean;
  port: number | null;
  entries: ProvisionedDatabase[];
  loadFailed: boolean;
  onCreated: (next: DatabaseProvisioning) => void;
}) {
  const { t } = useI18n();
  const [database, setDatabase] = useState("");
  const [username, setUsername] = useState("");
  const [creating, setCreating] = useState(false);
  const [databaseError, setDatabaseError] = useState<string | null>(null);
  const [usernameError, setUsernameError] = useState<string | null>(null);
  const [createError, setCreateError] = useState<string | null>(null);
  const [success, setSuccess] = useState<string | null>(null);
  const [visiblePasswords, setVisiblePasswords] = useState<
    Record<string, boolean>
  >({});

  const databaseId = `provision-${kind}-database`;
  const usernameId = `provision-${kind}-username`;
  const accent =
    kind === "mysql"
      ? "bg-emerald-500/10 text-emerald-600 ring-emerald-500/15 dark:text-emerald-400"
      : "bg-teal-500/10 text-teal-600 ring-teal-500/15 dark:text-teal-400";

  async function handleCreate() {
    if (!serviceRunning || creating) {
      return;
    }
    const nextDatabase = database.trim();
    const nextUsername = username.trim();
    let invalid = false;

    if (!databaseIdentifierPattern.test(nextDatabase)) {
      setDatabaseError(t("databases.provisioningInvalidName"));
      invalid = true;
    }
    if (nextUsername && !databaseIdentifierPattern.test(nextUsername)) {
      setUsernameError(t("databases.provisioningInvalidName"));
      invalid = true;
    }
    if (!invalid) {
      if (entries.some((entry) => entry.database === nextDatabase)) {
        setDatabaseError(t("databases.provisioningDuplicate"));
        invalid = true;
      } else if (
        entries.some(
          (entry) => entry.username === (nextUsername || nextDatabase),
        )
      ) {
        setUsernameError(t("databases.provisioningUsernameDuplicate"));
        invalid = true;
      }
    }
    if (invalid) {
      setSuccess(null);
      return;
    }

    setCreating(true);
    setCreateError(null);
    setSuccess(null);
    try {
      const next = await createDatabase(
        kind,
        nextDatabase,
        nextUsername || undefined,
      );
      onCreated(next);
      setDatabase("");
      setUsername("");
      setSuccess(
        t("databases.provisioningCreated", { database: nextDatabase }),
      );
    } catch (error) {
      const message = error instanceof Error ? error.message : "";
      if (/service_not_running|not[ _-]?running/i.test(message)) {
        setCreateError(t("databases.provisioningServiceNotRunning"));
      } else if (/duplicate|exists|already/i.test(message)) {
        if (/username/i.test(message)) {
          setUsernameError(t("databases.provisioningUsernameDuplicate"));
        } else {
          setDatabaseError(t("databases.provisioningDuplicate"));
        }
      } else if (/invalid|format|lowercase|name/i.test(message)) {
        setDatabaseError(t("databases.provisioningInvalidName"));
      } else {
        setCreateError(t("databases.provisioningCreateError"));
      }
    } finally {
      setCreating(false);
    }
  }

  function togglePassword(databaseName: string) {
    setVisiblePasswords((current) => ({
      ...current,
      [databaseName]: !current[databaseName],
    }));
  }

  return (
    <Card>
      <CardHeader>
        <div className="flex items-center gap-3">
          <span
            className={`flex size-10 items-center justify-center rounded-xl ring-1 ring-inset ${accent}`}
          >
            <DatabaseZap className="size-5" />
          </span>
          <div>
            <CardTitle className="text-base">
              {t("databases.provisioningTitle")}
            </CardTitle>
            <CardDescription>
              {engineName} · {t("databases.provisioningDescription")}
            </CardDescription>
          </div>
        </div>
      </CardHeader>
      <CardContent className="space-y-3">
        <form
          className="space-y-3 rounded-lg border border-border/70 bg-muted/40 p-3.5"
          onSubmit={(event) => {
            event.preventDefault();
            void handleCreate();
          }}
        >
          <div className="grid gap-3 sm:grid-cols-2">
            <div className="space-y-1.5">
              <Label
                htmlFor={databaseId}
                className="text-[11px] text-muted-foreground"
              >
                {t("databases.provisioningDatabaseLabel")}
              </Label>
              <Input
                id={databaseId}
                value={database}
                autoComplete="off"
                spellCheck={false}
                placeholder={t("databases.provisioningDatabasePlaceholder")}
                aria-label={`${t("databases.provisioningDatabaseLabel")} ${engineName}`}
                aria-invalid={databaseError ? true : undefined}
                disabled={!serviceRunning || creating}
                className="h-8 font-mono text-xs"
                onChange={(event) => {
                  setDatabase(event.target.value);
                  setDatabaseError(null);
                  setSuccess(null);
                }}
              />
              {databaseError ? (
                <p
                  role="alert"
                  className="flex items-start gap-1.5 text-xs text-destructive"
                >
                  <CircleAlert className="mt-0.5 size-3.5 shrink-0" />
                  {databaseError}
                </p>
              ) : null}
            </div>
            <div className="space-y-1.5">
              <Label
                htmlFor={usernameId}
                className="text-[11px] text-muted-foreground"
              >
                {t("databases.provisioningUsernameLabel")}
              </Label>
              <Input
                id={usernameId}
                value={username}
                autoComplete="off"
                spellCheck={false}
                placeholder={t("databases.provisioningUsernamePlaceholder")}
                aria-label={`${t("databases.provisioningUsernameLabel")} ${engineName}`}
                aria-invalid={usernameError ? true : undefined}
                disabled={!serviceRunning || creating}
                className="h-8 font-mono text-xs"
                onChange={(event) => {
                  setUsername(event.target.value);
                  setUsernameError(null);
                  setSuccess(null);
                }}
              />
              {usernameError ? (
                <p
                  role="alert"
                  className="flex items-start gap-1.5 text-xs text-destructive"
                >
                  <CircleAlert className="mt-0.5 size-3.5 shrink-0" />
                  {usernameError}
                </p>
              ) : null}
            </div>
          </div>

          <div className="flex flex-wrap items-center justify-between gap-2">
            <span className="flex items-start gap-1.5 text-[11px] text-muted-foreground">
              {!serviceRunning ? (
                <>
                  <CircleAlert className="mt-0.5 size-3.5 shrink-0 text-warning" />
                  {t("databases.provisioningServiceNotRunning")}
                </>
              ) : null}
            </span>
            <Button
              type="submit"
              size="sm"
              disabled={!serviceRunning || creating}
              aria-label={`${t("databases.provisioningCreate")} ${engineName}`}
            >
              {creating ? <Loader2 className="animate-spin" /> : <Plus />}
              {creating
                ? t("databases.provisioningCreating")
                : t("databases.provisioningCreate")}
            </Button>
          </div>

          {createError ? (
            <p
              role="alert"
              className="flex items-start gap-1.5 text-xs text-destructive"
            >
              <CircleAlert className="mt-0.5 size-3.5 shrink-0" />
              {createError}
            </p>
          ) : null}
          {success ? (
            <p
              role="status"
              className="flex items-start gap-1.5 text-xs text-emerald-700 dark:text-emerald-400"
            >
              <CircleCheck className="mt-0.5 size-3.5 shrink-0" />
              {success}
            </p>
          ) : null}
          {loadFailed ? (
            <p className="flex items-start gap-1.5 text-xs text-muted-foreground">
              <CircleAlert className="mt-0.5 size-3.5 shrink-0" />
              {t("databases.provisioningLoadError")}
            </p>
          ) : null}
        </form>

        {entries.length === 0 ? (
          <p className="rounded-lg border border-dashed border-border/80 px-3.5 py-3 text-xs text-muted-foreground">
            {t("databases.provisioningEmpty")}
          </p>
        ) : (
          <ul className="space-y-2">
            {entries.map((entry) => {
              const passwordVisible =
                visiblePasswords[entry.database] ?? false;
              return (
                <li
                  key={entry.database}
                  className="rounded-lg border border-border/70 bg-background/40 px-3.5 py-3"
                >
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <span className="flex min-w-0 items-center gap-2">
                      <Database className="size-3.5 shrink-0 text-muted-foreground/70" />
                      <span className="truncate font-mono text-sm font-medium">
                        {entry.database}
                      </span>
                    </span>
                    <Badge variant="outline" className="font-mono">
                      <Network />
                      {t("common.port")} {port ?? "-"}
                    </Badge>
                  </div>
                  <div className="mt-2.5 grid gap-2 sm:grid-cols-2">
                    <div className="space-y-1">
                      <span className="flex items-center gap-1.5 text-[11px] text-muted-foreground">
                        <UserRound className="size-3" />
                        {t("databases.username")}
                      </span>
                      <Input
                        readOnly
                        value={entry.username}
                        aria-label={`${t("databases.username")} ${entry.database}`}
                        className="h-8 font-mono text-xs"
                      />
                    </div>
                    <div className="space-y-1">
                      <span className="flex items-center gap-1.5 text-[11px] text-muted-foreground">
                        <KeyRound className="size-3" />
                        {t("databases.password")}
                      </span>
                      <div className="relative">
                        <Input
                          readOnly
                          type={passwordVisible ? "text" : "password"}
                          value={entry.password}
                          aria-label={`${t("databases.password")} ${entry.database}`}
                          className="h-8 pr-9 font-mono text-xs"
                        />
                        <Tooltip>
                          <TooltipTrigger asChild>
                            <Button
                              type="button"
                              variant="ghost"
                              size="icon-xs"
                              className="absolute top-1/2 right-1 -translate-y-1/2"
                              aria-label={`${
                                passwordVisible
                                  ? t("databases.hidePassword")
                                  : t("databases.showPassword")
                              } ${entry.database}`}
                              onClick={() => togglePassword(entry.database)}
                            >
                              {passwordVisible ? <EyeOff /> : <Eye />}
                            </Button>
                          </TooltipTrigger>
                          <TooltipContent>
                            {passwordVisible
                              ? t("databases.hidePassword")
                              : t("databases.showPassword")}
                          </TooltipContent>
                        </Tooltip>
                      </div>
                    </div>
                  </div>
                </li>
              );
            })}
          </ul>
        )}
      </CardContent>
    </Card>
  );
}

function InfoRow({
  icon: Icon,
  label,
  value,
  action,
}: {
  icon: LucideIcon;
  label: string;
  value: string;
  action?: ReactNode;
}) {
  return (
    <div className="flex items-center justify-between gap-3 py-0.5">
      <span className="flex items-center gap-2 text-xs text-muted-foreground">
        <Icon className="size-3.5 text-muted-foreground/70" />
        {label}
      </span>
      <span className="flex items-center gap-1.5">
        <span className="font-mono text-xs font-medium">{value}</span>
        {action}
      </span>
    </div>
  );
}
