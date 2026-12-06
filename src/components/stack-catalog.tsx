import {
  CheckCircle2,
  CircleAlert,
  Code2,
  Database,
  Download,
  Globe,
  HardDriveDownload,
  Info,
  Loader2,
  RefreshCw,
  Table2,
  type LucideIcon,
} from "lucide-react";

import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { Progress } from "@/components/ui/progress";
import { useI18n, type TranslationKey } from "@/lib/i18n";
import type {
  StackCatalog,
  StackComponentInfo,
  StackComponentKind,
  StackInstallProgress,
} from "@/lib/types";
import { cn, formatSize } from "@/lib/utils";

const stackIcons: Record<StackComponentKind, LucideIcon> = {
  php: Code2,
  nginx: Globe,
  apache: Globe,
  mysql: Database,
  postgres: Database,
  adminer: Table2,
};

const stackAccents: Record<StackComponentKind, string> = {
  php: "bg-sky-500/10 text-sky-600 ring-sky-500/15 dark:text-sky-400",
  nginx:
    "bg-emerald-500/10 text-emerald-600 ring-emerald-500/15 dark:text-emerald-400",
  apache:
    "bg-orange-500/10 text-orange-600 ring-orange-500/15 dark:text-orange-400",
  mysql: "bg-amber-500/10 text-amber-600 ring-amber-500/15 dark:text-amber-400",
  postgres: "bg-cyan-500/10 text-cyan-600 ring-cyan-500/15 dark:text-cyan-400",
  adminer: "bg-teal-500/10 text-teal-600 ring-teal-500/15 dark:text-teal-400",
};

const stackNames: Record<StackComponentKind, string> = {
  php: "PHP",
  nginx: "Nginx",
  apache: "Apache",
  mysql: "MySQL",
  postgres: "PostgreSQL",
  adminer: "Adminer",
};

const stackDescriptions: Partial<Record<StackComponentKind, TranslationKey>> = {
  adminer: "services.adminerDescription",
  nginx: "services.nginxDescription",
  apache: "services.apacheDescription",
  mysql: "services.mysqlDescription",
  postgres: "services.postgresDescription",
  php: "services.phpDescription",
};

export function stackComponentName(kind: StackComponentKind): string {
  return stackNames[kind];
}

interface StackCatalogPanelProps {
  catalog: StackCatalog | null;
  loading: boolean;
  loadFailed: boolean;
  installing: StackComponentKind | null;
  progress: StackInstallProgress | null;
  fallbackPercent: number;
  successMessage: string;
  errorMessage: string;
  onInstall: (component: StackComponentInfo) => void;
  onRetry: () => void;
}

export function StackCatalogPanel({
  catalog,
  loading,
  loadFailed,
  installing,
  progress,
  fallbackPercent,
  successMessage,
  errorMessage,
  onInstall,
  onRetry,
}: StackCatalogPanelProps) {
  const { t } = useI18n();

  return (
    <Card>
      <CardHeader className="border-b border-border/70 pb-4">
        <CardTitle>{t("services.stackTitle")}</CardTitle>
        <CardDescription>{t("services.stackSubtitle")}</CardDescription>
      </CardHeader>
      <CardContent className="pt-1">
        {loading ? (
          <div className="flex items-center gap-2 py-8 text-sm text-muted-foreground">
            <Loader2 className="size-4 animate-spin" />
            {t("services.stackLoading")}
          </div>
        ) : loadFailed ? (
          <div className="space-y-3 py-2">
            <InlineMessage
              tone="destructive"
              message={t("services.stackError")}
            />
            <Button size="sm" variant="outline" onClick={onRetry}>
              <RefreshCw />
              {t("services.stackRetry")}
            </Button>
          </div>
        ) : !catalog || catalog.components.length === 0 ? (
          <p className="py-8 text-center text-sm text-muted-foreground">
            {t("services.stackEmpty")}
          </p>
        ) : (
          <div className="divide-y divide-border/60">
            {catalog.components.map((component) => {
              const Icon = stackIcons[component.kind];
              const descriptionKey = stackDescriptions[component.kind];
              const pending = installing === component.kind;
              const disabled = component.installed || installing !== null;
              const activeProgress =
                progress && progress.kind === component.kind ? progress : null;
              const total = activeProgress?.total ?? null;
              const percent =
                total && total > 0
                  ? Math.min(
                      100,
                      Math.round(
                        ((activeProgress?.downloaded ?? 0) / total) * 100,
                      ),
                    )
                  : fallbackPercent;
              const detail =
                total && total > 0
                  ? t("services.downloadProgress", {
                      downloaded: formatSize(activeProgress?.downloaded ?? 0),
                      total: formatSize(total),
                    })
                  : t("services.installing");

              return (
                <div
                  key={`${component.kind}-${component.version}`}
                  className="py-3 first:pt-0 last:pb-0"
                >
                  <div className="flex flex-wrap items-center justify-between gap-3">
                    <div className="flex min-w-0 items-center gap-3">
                      <span
                        className={cn(
                          "flex size-9 shrink-0 items-center justify-center rounded-lg ring-1 ring-inset",
                          stackAccents[component.kind],
                        )}
                      >
                        <Icon className="size-4" />
                      </span>
                      <div className="min-w-0">
                        <div className="flex flex-wrap items-center gap-2">
                          <p className="truncate text-sm font-medium">
                            {stackNames[component.kind]}
                          </p>
                          <span className="font-mono text-[11px] text-muted-foreground">
                            v{component.version}
                          </span>
                          {component.installed ? (
                            <Badge variant="success">
                              <CheckCircle2 />
                              {t("services.installed")}
                            </Badge>
                          ) : null}
                        </div>
                        <div className="mt-0.5 flex flex-wrap items-center gap-x-2 gap-y-1 text-xs text-muted-foreground">
                          {descriptionKey ? (
                            <span>{t(descriptionKey)}</span>
                          ) : null}
                          <span
                            className="inline-flex items-center gap-1 font-mono text-[11px]"
                            title={t("services.size")}
                          >
                            <HardDriveDownload className="size-3" />
                            {formatSize(component.size)}
                          </span>
                        </div>
                      </div>
                    </div>
                    <Button
                      size="sm"
                      variant={component.installed ? "outline" : "default"}
                      className="min-w-[92px]"
                      disabled={disabled}
                      aria-label={`${pending ? t("services.installing") : component.installed ? t("services.installed") : t("services.install")} ${stackNames[component.kind]} ${component.version}`}
                      onClick={() => onInstall(component)}
                    >
                      {pending ? (
                        <Loader2 className="animate-spin" />
                      ) : component.installed ? (
                        <CheckCircle2 />
                      ) : (
                        <Download />
                      )}
                      {pending
                        ? t("services.installing")
                        : component.installed
                          ? t("services.installed")
                          : t("services.install")}
                    </Button>
                  </div>
                  {pending ? (
                    <div className="mt-3 space-y-1.5 sm:pl-12">
                      <Progress
                        value={percent}
                        aria-label={t("services.installing")}
                      />
                      <div className="flex items-center justify-between gap-3 text-[11px] text-muted-foreground">
                        <span className="truncate">{detail}</span>
                        <span className="font-mono tabular-nums">
                          {t("services.percent", { percent })}
                        </span>
                      </div>
                    </div>
                  ) : null}
                </div>
              );
            })}
          </div>
        )}

        {successMessage ? (
          <InlineMessage
            tone="success"
            message={successMessage}
            className="mt-4"
          />
        ) : null}
        {errorMessage ? (
          <InlineMessage
            tone="destructive"
            message={errorMessage}
            className="mt-4"
          />
        ) : null}

        <div className="mt-4 flex items-start gap-2 rounded-lg border border-border/70 bg-muted/30 px-3.5 py-2.5 text-xs text-muted-foreground">
          <Info className="mt-0.5 size-3.5 shrink-0" />
          <span>{t("services.moreComing")}</span>
        </div>
      </CardContent>
    </Card>
  );
}

function InlineMessage({
  tone,
  message,
  className,
}: {
  tone: "success" | "destructive";
  message: string;
  className?: string;
}) {
  const Icon = tone === "success" ? CheckCircle2 : CircleAlert;

  return (
    <div
      role="status"
      className={cn(
        "flex items-start gap-2 rounded-lg px-3.5 py-2.5 text-xs ring-1 ring-inset",
        tone === "success"
          ? "bg-success/10 text-success ring-success/20"
          : "bg-destructive/5 text-destructive ring-destructive/15",
        className,
      )}
    >
      <Icon className="mt-0.5 size-3.5 shrink-0" />
      <span>{message}</span>
    </div>
  );
}
