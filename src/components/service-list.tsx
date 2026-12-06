import {
  Code2,
  Database,
  Globe,
  Loader2,
  Play,
  Square,
  Zap,
  type LucideIcon,
} from "lucide-react";

import { StatusBadge } from "@/components/status-badge";
import { Button } from "@/components/ui/button";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import { useI18n } from "@/lib/i18n";
import type { Service, ServiceKind } from "@/lib/types";
import { cn } from "@/lib/utils";

const serviceIcons: Record<ServiceKind, LucideIcon> = {
  nginx: Globe,
  apache: Globe,
  php: Code2,
  mysql: Database,
  postgres: Database,
};

const serviceAccents: Record<ServiceKind, string> = {
  nginx: "bg-emerald-500/10 text-emerald-600 ring-emerald-500/15 dark:text-emerald-400",
  apache: "bg-orange-500/10 text-orange-600 ring-orange-500/15 dark:text-orange-400",
  php: "bg-sky-500/10 text-sky-600 ring-sky-500/15 dark:text-sky-400",
  mysql: "bg-amber-500/10 text-amber-600 ring-amber-500/15 dark:text-amber-400",
  postgres: "bg-cyan-500/10 text-cyan-600 ring-cyan-500/15 dark:text-cyan-400",
};

interface ServiceListProps {
  services: Service[];
  onToggle?: (id: ServiceKind, action: "start" | "stop") => void;
  pendingId?: ServiceKind | null;
}

export function ServiceList({ services, onToggle, pendingId }: ServiceListProps) {
  const { t } = useI18n();

  return (
    <div className="divide-y divide-border/60">
      {services.map((service) => {
        const Icon = serviceIcons[service.id];
        const running = service.status === "running";
        const pending = pendingId === service.id;

        return (
          <div
            key={service.id}
            className="flex items-center justify-between gap-3 py-3 first:pt-0 last:pb-0"
          >
            <div className="flex min-w-0 items-center gap-3">
              <span
                className={cn(
                  "flex size-9 shrink-0 items-center justify-center rounded-lg ring-1 ring-inset",
                  serviceAccents[service.id],
                )}
              >
                <Icon className="size-4" />
              </span>
              <div className="min-w-0">
                <div className="flex items-center gap-2">
                  <p className="truncate text-sm font-medium">{service.name}</p>
                  <span className="hidden font-mono text-[11px] text-muted-foreground sm:inline">
                    {service.version}
                  </span>
                  {service.autostart ? (
                    <Tooltip>
                      <TooltipTrigger asChild>
                        <span className="text-muted-foreground/80" tabIndex={0}>
                          <Zap className="size-3.5" />
                          <span className="sr-only">{t("common.autostart")}</span>
                        </span>
                      </TooltipTrigger>
                      <TooltipContent>{t("common.autostart")}</TooltipContent>
                    </Tooltip>
                  ) : null}
                </div>
                <p className="mt-0.5 text-xs text-muted-foreground">
                  {t("common.port")}{" "}
                  <span className="font-mono tabular-nums">
                    {service.port ?? "-"}
                  </span>
                </p>
              </div>
            </div>
            <div className="flex shrink-0 items-center gap-2">
              <StatusBadge status={service.status} />
              {onToggle ? (
                <Button
                  size="sm"
                  variant={running ? "outline" : "default"}
                  className="w-[86px]"
                  disabled={pending}
                  onClick={() =>
                    onToggle(service.id, running ? "stop" : "start")
                  }
                >
                  {pending ? (
                    <Loader2 className="animate-spin" />
                  ) : running ? (
                    <Square />
                  ) : (
                    <Play />
                  )}
                  {running ? t("common.stop") : t("common.start")}
                </Button>
              ) : null}
            </div>
          </div>
        );
      })}
    </div>
  );
}
