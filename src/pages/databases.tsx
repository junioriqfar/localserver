import {
  Database,
  ExternalLink,
  FolderOpen,
  Network,
  Tag,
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
import { Separator } from "@/components/ui/separator";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import { useI18n, type TranslationKey } from "@/lib/i18n";
import type { AppSnapshot, ServiceKind } from "@/lib/types";

const engines: {
  id: Extract<ServiceKind, "mysql" | "postgres">;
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
      "bg-amber-500/10 text-amber-600 ring-amber-500/15 dark:text-amber-400",
  },
  {
    id: "postgres",
    title: "databases.postgresTitle",
    description: "databases.postgresDescription",
    icon: Database,
    accent:
      "bg-cyan-500/10 text-cyan-600 ring-cyan-500/15 dark:text-cyan-400",
  },
];

export function DatabasesPage({ snapshot }: { snapshot: AppSnapshot }) {
  const { t } = useI18n();

  return (
    <>
      <PageHeader
        icon={Database}
        title={t("databases.title")}
        description={t("databases.subtitle")}
      />

      <div className="grid gap-4 lg:grid-cols-2">
        {engines.map((engine) => {
          const Icon = engine.icon;
          const service = snapshot.services.find(
            (item) => item.id === engine.id,
          );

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
                  <StatusBadge status={service?.status ?? "stopped"} />
                </CardAction>
              </CardHeader>
              <CardContent>
                <div className="space-y-1 rounded-lg border border-border/70 bg-muted/40 px-3.5 py-2.5">
                  <InfoRow
                    icon={Tag}
                    label={t("common.version")}
                    value={service?.version ?? "-"}
                  />
                  <InfoRow
                    icon={Network}
                    label={t("common.port")}
                    value={service?.port ? String(service.port) : "-"}
                  />
                  <Separator className="my-2" />
                  <div className="flex items-start justify-between gap-4">
                    <span className="flex shrink-0 items-center gap-2 text-xs text-muted-foreground">
                      <FolderOpen className="size-3.5 text-muted-foreground/70" />
                      {t("databases.dataDir")}
                    </span>
                    <span className="break-all text-right font-mono text-[11px] leading-relaxed">
                      {snapshot.dataDir}/stack/{engine.id}
                    </span>
                  </div>
                </div>
              </CardContent>
              <CardFooter className="justify-between border-t border-border/70 pt-4">
                <Badge variant="outline" className="font-mono">
                  127.0.0.1:{service?.port ?? "-"}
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
