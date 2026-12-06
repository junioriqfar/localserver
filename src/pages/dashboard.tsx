import {
  Activity,
  ArrowUpRight,
  Code2,
  ExternalLink,
  FolderOpen,
  Globe,
  LayoutDashboard,
  Lock,
  Network,
  Plus,
  Server,
  type LucideIcon,
} from "lucide-react";

import { EmptyState } from "@/components/empty-state";
import { PageHeader } from "@/components/page-header";
import { ServiceList } from "@/components/service-list";
import { StatCard } from "@/components/stat-card";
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
import { openSite } from "@/lib/api";
import { useI18n } from "@/lib/i18n";
import type { AppSnapshot } from "@/lib/types";
import type { PageId } from "@/components/layout/sidebar";
import { cn } from "@/lib/utils";

interface DashboardPageProps {
  snapshot: AppSnapshot;
  onNavigate: (page: PageId) => void;
}

export function DashboardPage({ snapshot, onNavigate }: DashboardPageProps) {
  const { t } = useI18n();
  const running = snapshot.services.filter(
    (service) => service.status === "running",
  ).length;

  return (
    <>
      <PageHeader
        icon={LayoutDashboard}
        title={t("dashboard.title")}
        description={t("dashboard.subtitle")}
        action={
          <>
            <Button
              variant="outline"
              size="sm"
              onClick={() => onNavigate("services")}
            >
              <Server />
              {t("common.manage")}
            </Button>
            <Button size="sm" onClick={() => onNavigate("sites")}>
              <Plus />
              {t("sites.add")}
            </Button>
          </>
        }
      />

      <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
        <StatCard
          label={t("dashboard.runningServices")}
          value={running}
          hint={t("dashboard.runningHint", { total: snapshot.services.length })}
          icon={Activity}
        />
        <StatCard
          label={t("dashboard.sites")}
          value={snapshot.sites.length}
          hint={t("dashboard.sitesHint")}
          icon={Globe}
          accent="bg-sky-500/10 text-sky-600 ring-sky-500/15 dark:text-sky-400"
        />
        <StatCard
          label={t("dashboard.phpVersions")}
          value={snapshot.phpVersions.length}
          hint={t("dashboard.phpHint")}
          icon={Code2}
          accent="bg-amber-500/10 text-amber-600 ring-amber-500/15 dark:text-amber-400"
        />
        <StatCard
          label={t("dashboard.httpPort")}
          value={snapshot.httpPort}
          hint={t("dashboard.httpPortHint")}
          icon={Network}
        />
      </div>

      <div className="mt-5 grid gap-4 xl:grid-cols-3">
        <Card className="xl:col-span-2">
          <CardHeader>
            <CardTitle>{t("dashboard.serviceStatus")}</CardTitle>
            <CardDescription>{t("services.routingNote")}</CardDescription>
            <CardAction>
              <Button
                variant="ghost"
                size="sm"
                className="text-muted-foreground"
                onClick={() => onNavigate("services")}
              >
                {t("common.manage")}
                <ArrowUpRight />
              </Button>
            </CardAction>
          </CardHeader>
          <CardContent>
            <ServiceList services={snapshot.services} />
          </CardContent>
        </Card>

        <div className="flex flex-col gap-4">
          <Card>
            <CardHeader>
              <CardTitle>{t("dashboard.sites")}</CardTitle>
              <CardDescription>{t("dashboard.sitesHint")}</CardDescription>
              <CardAction>
                <Button
                  variant="ghost"
                  size="sm"
                  className="text-muted-foreground"
                  onClick={() => onNavigate("sites")}
                >
                  {t("common.viewAll")}
                  <ArrowUpRight />
                </Button>
              </CardAction>
            </CardHeader>
            <CardContent>
              {snapshot.sites.length === 0 ? (
                <EmptyState
                  icon={Globe}
                  title={t("dashboard.noSites")}
                  className="py-6"
                />
              ) : (
                <div className="space-y-0.5">
                  {snapshot.sites.slice(0, 4).map((site) => (
                    <Button
                      key={site.id}
                      type="button"
                      variant="ghost"
                      size="sm"
                      aria-label={`${t("sites.open")}: ${site.domain}`}
                      onClick={() =>
                        void openSite(
                          `http://${site.domain}:${snapshot.httpPort}`,
                        )
                      }
                      className="group h-auto w-full justify-between gap-2 rounded-lg px-2 py-2 text-left font-normal hover:bg-accent/60 [&_svg]:size-3.5"
                    >
                      <div className="min-w-0">
                        <p className="truncate font-mono text-[13px] font-medium">
                          {site.domain}
                        </p>
                        <p className="truncate font-mono text-[11px] text-muted-foreground">
                          {site.path}
                        </p>
                      </div>
                      <div className="flex shrink-0 items-center gap-1.5">
                        <Badge variant="outline">
                          {t("sites.httpBadge", {
                            port: snapshot.httpPort,
                          })}
                        </Badge>
                        <ExternalLink className="size-3.5 text-muted-foreground/0 transition-colors group-hover:text-muted-foreground" />
                      </div>
                    </Button>
                  ))}
                </div>
              )}
            </CardContent>
          </Card>

          <Card>
            <CardHeader>
              <CardTitle>{t("dashboard.environment")}</CardTitle>
              <CardDescription>
                {t("topbar.environment")}
              </CardDescription>
            </CardHeader>
            <CardContent className="space-y-1">
              <EnvRow
                icon={Globe}
                label={t("settings.tld")}
                value={`.${snapshot.tld}`}
              />
              <EnvRow
                icon={Network}
                label={t("settings.httpPort")}
                value={String(snapshot.httpPort)}
              />
              <EnvRow
                icon={Lock}
                label={t("settings.httpsPort")}
                value={String(snapshot.httpsPort)}
              />
              <EnvRow
                icon={FolderOpen}
                label={t("settings.dataDir")}
                value={snapshot.dataDir}
                mono
              />
            </CardContent>
          </Card>
        </div>
      </div>
    </>
  );
}

function EnvRow({
  icon: Icon,
  label,
  value,
  mono = false,
}: {
  icon: LucideIcon;
  label: string;
  value: string;
  mono?: boolean;
}) {
  return (
    <div className="flex items-center justify-between gap-3 py-1.5">
      <span className="flex items-center gap-2 text-xs text-muted-foreground">
        <Icon className="size-3.5 text-muted-foreground/70" />
        {label}
      </span>
      <span
        className={cn(
          "max-w-[55%] truncate text-right text-xs font-medium",
          mono && "font-mono",
        )}
      >
        {value}
      </span>
    </div>
  );
}
