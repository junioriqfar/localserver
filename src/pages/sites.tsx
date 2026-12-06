import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type FormEvent,
} from "react";
import {
  CircleAlert,
  ExternalLink,
  FolderOpen,
  Globe,
  Loader2,
  Network,
  Plus,
  RefreshCw,
  Server,
  ShieldCheck,
  Trash2,
} from "lucide-react";

import { EmptyState } from "@/components/empty-state";
import { PageHeader } from "@/components/page-header";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardAction,
  CardContent,
  CardDescription,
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
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import {
  addSite,
  getSnapshot,
  getVhostStatus,
  openSite,
  removeSite,
  syncVhosts,
} from "@/lib/api";
import { useI18n } from "@/lib/i18n";
import { isValidSiteName, normalizeSiteName } from "@/lib/sites";
import type {
  AppSnapshot,
  Site,
  VhostStatus,
  VhostSyncResult,
  WebServer,
} from "@/lib/types";

interface SitesPageProps {
  snapshot: AppSnapshot;
  onSnapshot: (snapshot: AppSnapshot) => void;
}

export function SitesPage({ snapshot, onSnapshot }: SitesPageProps) {
  const { t } = useI18n();
  const [name, setName] = useState("");
  const [phpVersion, setPhpVersion] = useState(
    snapshot.phpVersions[snapshot.phpVersions.length - 1] ?? "8.4",
  );
  const [webServer, setWebServer] = useState<WebServer>("nginx");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [removing, setRemoving] = useState<string | null>(null);
  const [removeTarget, setRemoveTarget] = useState<Site | null>(null);
  const [vhostStatus, setVhostStatus] = useState<VhostStatus | null>(null);
  const [vhostLoading, setVhostLoading] = useState(true);
  const [vhostError, setVhostError] = useState(false);
  const [vhostSyncing, setVhostSyncing] = useState(false);
  const [vhostResult, setVhostResult] = useState<VhostSyncResult | null>(null);
  const [vhostActionError, setVhostActionError] = useState("");
  const nameInput = useRef<HTMLInputElement>(null);

  const httpPort = vhostStatus?.httpPort ?? snapshot.httpPort;
  const hasApacheSites = snapshot.sites.some(
    (site) => site.webServer === "apache",
  );

  const loadVhostStatus = useCallback(async () => {
    setVhostLoading(true);
    setVhostError(false);
    try {
      const status = await getVhostStatus();
      setVhostStatus(status);
    } catch {
      setVhostError(true);
    } finally {
      setVhostLoading(false);
    }
  }, []);

  useEffect(() => {
    void loadVhostStatus();
  }, [loadVhostStatus]);

  async function handleApplyVhosts() {
    setVhostSyncing(true);
    setVhostActionError("");
    setVhostResult(null);
    try {
      const result = await syncVhosts();
      const [next, status] = await Promise.all([getSnapshot(), getVhostStatus()]);
      onSnapshot(next);
      setVhostStatus(status);
      setVhostLoading(false);
      setVhostError(false);
      setVhostResult(result);
    } catch {
      setVhostActionError(t("sites.vhostError"));
    } finally {
      setVhostSyncing(false);
    }
  }

  async function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const normalized = normalizeSiteName(name);

    if (!isValidSiteName(normalized)) {
      setError(t("sites.invalid"));
      return;
    }

    setBusy(true);
    setError("");
    try {
      const next = await addSite({ name: normalized, phpVersion, webServer });
      onSnapshot(next);
      setName("");
      setVhostResult(null);
      void loadVhostStatus();
    } catch (cause) {
      const message = cause instanceof Error ? cause.message : "";
      setError(
        message.includes("already exists")
          ? t("sites.duplicate")
          : t("errors.generic"),
      );
    } finally {
      setBusy(false);
    }
  }

  async function handleRemove(id: string) {
    setRemoving(id);
    setError("");
    try {
      const next = await removeSite(id);
      onSnapshot(next);
      setRemoveTarget(null);
      setVhostResult(null);
      void loadVhostStatus();
    } catch {
      setError(t("errors.generic"));
    } finally {
      setRemoving(null);
    }
  }

  function handleOpen(domain: string) {
    void openSite(`http://${domain}:${httpPort}`);
  }

  return (
    <>
      <PageHeader
        icon={Globe}
        title={t("sites.title")}
        description={t("sites.subtitle")}
      />

      <Card className="mb-5">
        <CardHeader>
          <CardTitle className="flex items-center gap-2">
            <span className="flex size-7 items-center justify-center rounded-lg bg-primary/10 text-primary ring-1 ring-primary/15 ring-inset">
              <Network className="size-3.5" />
            </span>
            {t("sites.vhostTitle")}
          </CardTitle>
          <CardDescription className="max-w-3xl">
            {t("sites.vhostDescription", { port: httpPort })}
          </CardDescription>
          <CardAction>
            <Button
              size="sm"
              onClick={() => void handleApplyVhosts()}
              disabled={vhostSyncing}
            >
              {vhostSyncing ? <Loader2 className="animate-spin" /> : <RefreshCw />}
              {vhostSyncing ? t("sites.vhostApplying") : t("sites.vhostApply")}
            </Button>
          </CardAction>
        </CardHeader>
        <CardContent className="space-y-3">
          {vhostLoading ? (
            <p className="flex items-center gap-2 text-xs text-muted-foreground">
              <Loader2 className="size-3.5 animate-spin" />
              {t("sites.vhostLoading")}
            </p>
          ) : vhostError ? (
            <div className="flex flex-wrap items-center gap-2">
              <p className="flex items-center gap-1.5 text-xs text-destructive">
                <CircleAlert className="size-3.5 shrink-0" />
                {t("sites.vhostLoadError")}
              </p>
              <Button
                size="xs"
                variant="outline"
                onClick={() => void loadVhostStatus()}
              >
                <RefreshCw />
                {t("sites.vhostRetry")}
              </Button>
            </div>
          ) : vhostStatus ? (
            <div className="flex flex-wrap items-center gap-2">
              <Badge
                variant={vhostStatus.hostsSynced ? "success" : "warning"}
                className="gap-1"
              >
                {vhostStatus.hostsSynced ? (
                  <ShieldCheck className="size-3" />
                ) : (
                  <RefreshCw className="size-3" />
                )}
                {vhostStatus.hostsSynced
                  ? t("sites.vhostSynced")
                  : t("sites.vhostNotSynced")}
              </Badge>
              <Badge variant="outline" className="gap-1">
                <Globe className="size-3" />
                {t("sites.vhostDomains", {
                  count: vhostStatus.domains.length,
                })}
              </Badge>
              <Badge variant="outline" className="gap-1">
                <Network className="size-3" />
                {t("sites.vhostPort", { port: vhostStatus.httpPort })}
              </Badge>
              {!vhostStatus.hostsSynced ? (
                <span className="text-xs text-muted-foreground">
                  {t("sites.vhostStale")}
                </span>
              ) : null}
            </div>
          ) : null}

          {vhostResult ? (
            <div className="rounded-lg bg-success/8 px-3 py-2.5 ring-1 ring-success/20 ring-inset">
              <p className="flex items-center gap-1.5 text-xs font-medium text-success">
                <ShieldCheck className="size-3.5" />
                {t("sites.vhostResultTitle")}
              </p>
              <div className="mt-1.5 flex flex-wrap gap-x-4 gap-y-1 text-[11px] text-muted-foreground">
                <span>
                  {t("sites.vhostResultSitesAdded", {
                    count: vhostResult.sitesAdded,
                  })}
                </span>
                <span>
                  {t("sites.vhostResultDomains", {
                    count: vhostResult.domains.length,
                  })}
                </span>
                <span>
                  {vhostResult.hostsSynced
                    ? t("sites.vhostResultHostsSynced")
                    : t("sites.vhostResultHostsPending")}
                </span>
                <span>
                  {vhostResult.nginxRestarted
                    ? t("sites.vhostResultNginxRestarted")
                    : t("sites.vhostResultNginxRestartRequired")}
                </span>
              </div>
            </div>
          ) : null}

          {vhostActionError ? (
            <p className="flex items-center gap-1.5 text-xs text-destructive">
              <CircleAlert className="size-3.5 shrink-0" />
              {vhostActionError}
            </p>
          ) : null}

          {hasApacheSites ? (
            <p className="flex items-start gap-1.5 text-xs text-muted-foreground">
              <Server className="mt-0.5 size-3.5 shrink-0 text-warning" />
              {t("sites.apacheVhostNote")}
            </p>
          ) : null}
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle className="flex items-center gap-2">
            <Plus className="size-4 text-primary" />
            {t("sites.addTitle")}
          </CardTitle>
          <CardDescription>{t("sites.addDescription")}</CardDescription>
        </CardHeader>
        <CardContent>
          <form
            onSubmit={handleSubmit}
            className="grid gap-3 md:grid-cols-[minmax(0,1fr)_140px_140px_auto] md:items-end"
          >
            <div className="space-y-1.5">
              <Label
                htmlFor="site-name"
                className="text-xs font-medium text-muted-foreground"
              >
                {t("sites.domain")}
              </Label>
              <Input
                ref={nameInput}
                id="site-name"
                value={name}
                onChange={(event) => setName(event.currentTarget.value)}
                placeholder={t("sites.namePlaceholder")}
                autoComplete="off"
                spellCheck={false}
              />
            </div>
            <div className="space-y-1.5">
              <Label
                htmlFor="site-php"
                className="text-xs font-medium text-muted-foreground"
              >
                {t("common.php")}
              </Label>
              <Select value={phpVersion} onValueChange={setPhpVersion}>
                <SelectTrigger id="site-php" className="w-full">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {snapshot.phpVersions.map((version) => (
                    <SelectItem key={version} value={version}>
                      PHP {version}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>
            <div className="space-y-1.5">
              <Label
                htmlFor="site-server"
                className="text-xs font-medium text-muted-foreground"
              >
                {t("common.server")}
              </Label>
              <Select
                value={webServer}
                onValueChange={(value) => setWebServer(value as WebServer)}
              >
                <SelectTrigger id="site-server" className="w-full">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value="nginx">Nginx</SelectItem>
                  <SelectItem value="apache">Apache</SelectItem>
                </SelectContent>
              </Select>
            </div>
            <Button type="submit" className="w-full md:w-auto" disabled={busy}>
              {busy ? <Loader2 className="animate-spin" /> : <Plus />}
              {t("sites.add")}
            </Button>
          </form>
          {error ? (
            <p className="mt-3 flex items-center gap-1.5 text-xs text-destructive">
              <CircleAlert className="size-3.5 shrink-0" />
              {error}
            </p>
          ) : null}
        </CardContent>
      </Card>

      <div className="mt-5 space-y-2.5">
        {snapshot.sites.length === 0 ? (
          <Card>
            <CardContent className="p-0">
              <EmptyState
                icon={Globe}
                title={t("sites.empty")}
                description={t("sites.subtitle")}
                action={
                  <Button
                    variant="outline"
                    size="sm"
                    onClick={() => nameInput.current?.focus()}
                  >
                    <Plus />
                    {t("sites.add")}
                  </Button>
                }
              />
            </CardContent>
          </Card>
        ) : null}

        {snapshot.sites.map((site) => (
          <Card
            key={site.id}
            className="group gap-0 py-0 transition-colors hover:border-border"
          >
            <CardContent className="flex flex-wrap items-center justify-between gap-3 p-4">
              <div className="flex min-w-0 items-center gap-3">
                <span className="flex size-9 shrink-0 items-center justify-center rounded-lg bg-primary/10 text-primary ring-1 ring-primary/15 ring-inset">
                  <Globe className="size-4" />
                </span>
                <div className="min-w-0">
                  <div className="flex flex-wrap items-center gap-2">
                    <p className="truncate font-mono text-sm font-medium">
                      {site.domain}
                    </p>
                    <Badge variant="outline" className="gap-1">
                      <Network className="size-3" />
                      {t("sites.httpBadge", { port: httpPort })}
                    </Badge>
                  </div>
                  <p className="mt-1 flex items-center gap-1.5 truncate font-mono text-[11px] text-muted-foreground">
                    <FolderOpen className="size-3 shrink-0" />
                    {site.path}
                  </p>
                </div>
              </div>

              <div className="flex flex-wrap items-center gap-2">
                <Badge variant="secondary">PHP {site.phpVersion}</Badge>
                <Badge variant="outline" className="gap-1">
                  <Server className="size-3" />
                  {site.webServer === "nginx" ? "Nginx" : "Apache"}
                </Badge>
                <Button
                  size="sm"
                  variant="outline"
                  onClick={() => handleOpen(site.domain)}
                >
                  <ExternalLink />
                  {t("common.open")}
                </Button>
                <Tooltip>
                  <TooltipTrigger asChild>
                    <Button
                      size="icon-sm"
                      variant="ghost"
                      className="text-muted-foreground hover:text-destructive"
                      aria-label={`${t("sites.remove")}: ${site.domain}`}
                      disabled={removing === site.id}
                      onClick={() => setRemoveTarget(site)}
                    >
                      {removing === site.id ? (
                        <Loader2 className="animate-spin" />
                      ) : (
                        <Trash2 />
                      )}
                    </Button>
                  </TooltipTrigger>
                  <TooltipContent>{t("sites.remove")}</TooltipContent>
                </Tooltip>
              </div>
            </CardContent>
          </Card>
        ))}
      </div>

      <Dialog
        open={removeTarget !== null}
        onOpenChange={(open) => {
          if (!open) {
            setRemoveTarget(null);
          }
        }}
      >
        <DialogContent className="sm:max-w-md">
          <DialogHeader>
            <DialogTitle className="flex items-center gap-2.5">
              <span className="flex size-8 items-center justify-center rounded-lg bg-destructive/10 text-destructive ring-1 ring-destructive/20 ring-inset">
                <Trash2 className="size-4" />
              </span>
              {t("sites.removeTitle")}
            </DialogTitle>
            <DialogDescription>
              {removeTarget
                ? t("sites.removeDescription", {
                    domain: removeTarget.domain,
                    path: removeTarget.path,
                  })
                : ""}
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <DialogClose asChild>
              <Button variant="outline" size="sm">
                {t("common.cancel")}
              </Button>
            </DialogClose>
            <Button
              variant="destructive"
              size="sm"
              disabled={removing !== null}
              onClick={() => {
                if (removeTarget) {
                  void handleRemove(removeTarget.id);
                }
              }}
            >
              {removing !== null ? (
                <Loader2 className="animate-spin" />
              ) : (
                <Trash2 />
              )}
              {t("sites.removeConfirm")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </>
  );
}
