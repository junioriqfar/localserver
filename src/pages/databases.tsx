import { useCallback, useEffect, useState } from "react";
import {
  CircleAlert,
  Database,
  Eye,
  EyeOff,
  ExternalLink,
  HardDrive,
  KeyRound,
  Loader2,
  Network,
  RefreshCw,
  ShieldCheck,
  Tag,
  type LucideIcon,
} from "lucide-react";

import { PageHeader } from "@/components/page-header";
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
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Separator } from "@/components/ui/separator";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import { getDatabaseStatus, initializeDatabase } from "@/lib/api";
import { useI18n, type TranslationKey } from "@/lib/i18n";
import type { AppSnapshot, DatabaseKind, DatabaseStatus } from "@/lib/types";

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
  const [loading, setLoading] = useState(true);
  const [loadFailed, setLoadFailed] = useState(false);
  const [initializing, setInitializing] = useState<DatabaseKind | null>(null);
  const [initializeError, setInitializeError] =
    useState<DatabaseKind | null>(null);
  const [visiblePasswords, setVisiblePasswords] = useState<
    Record<DatabaseKind, boolean>
  >({ mysql: false, postgres: false });

  const loadStatus = useCallback(async () => {
    setLoading(true);
    setLoadFailed(false);
    try {
      const next = await getDatabaseStatus();
      setStatus(next);
    } catch {
      setLoadFailed(true);
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void loadStatus();
  }, [loadStatus]);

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

  function togglePassword(kind: DatabaseKind) {
    setVisiblePasswords((current) => ({ ...current, [kind]: !current[kind] }));
  }

  return (
    <>
      <PageHeader
        icon={Database}
        title={t("databases.title")}
        description={t("databases.subtitle")}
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
            const entry = status?.databases.find(
              (item) => item.kind === engine.id,
            );
            const installed = entry?.installed ?? false;
            const initialized = entry?.initialized ?? false;
            const credential = entry?.credential ?? null;
            const version = entry?.version ?? service?.version ?? null;
            const port = credential?.port ?? service?.port ?? null;
            const dataDir = `${snapshot.dataDir}/${engine.id}`;
            const pending = initializing === engine.id;
            const failed = initializeError === engine.id;
            const passwordVisible = visiblePasswords[engine.id];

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
                    <Badge variant={badgeVariant}>
                      <BadgeIcon />
                      {t(badgeLabel)}
                    </Badge>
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
                            {credential.port}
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
                        disabled={pending}
                        aria-label={`${
                          pending
                            ? t("databases.initializing")
                            : t("databases.initialize")
                        } ${t(engine.title)}`}
                        onClick={() =>
                          void handleInitialize(engine.id, version ?? "")
                        }
                      >
                        {pending ? (
                          <Loader2 className="animate-spin" />
                        ) : (
                          <Database />
                        )}
                        {pending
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
                </CardContent>
                <CardFooter className="flex-wrap justify-between gap-3 border-t border-border/70 pt-4">
                  <Badge variant="outline" className="font-mono">
                    127.0.0.1:{port ?? "-"}
                  </Badge>
                  <Tooltip>
                    <TooltipTrigger asChild>
                      <span tabIndex={0}>
                        <Button size="sm" variant="outline" disabled>
                          <ExternalLink />
                          {t("databases.openAdminer")}
                        </Button>
                      </span>
                    </TooltipTrigger>
                    <TooltipContent>{t("databases.adminerSoon")}</TooltipContent>
                  </Tooltip>
                </CardFooter>
              </Card>
            );
          })}
        </div>
      )}

      <p className="mt-4 text-xs text-muted-foreground">
        {t("databases.adminerSoon")}
      </p>
    </>
  );
}

function InfoRow({
  icon: Icon,
  label,
  value,
}: {
  icon: LucideIcon;
  label: string;
  value: string;
}) {
  return (
    <div className="flex items-center justify-between gap-3 py-0.5">
      <span className="flex items-center gap-2 text-xs text-muted-foreground">
        <Icon className="size-3.5 text-muted-foreground/70" />
        {label}
      </span>
      <span className="font-mono text-xs font-medium">{value}</span>
    </div>
  );
}
