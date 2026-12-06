import { Badge } from "@/components/ui/badge";
import { useI18n, type TranslationKey } from "@/lib/i18n";
import type { ServiceStatus } from "@/lib/types";
import { cn } from "@/lib/utils";

const statusConfig: Record<
  ServiceStatus,
  {
    variant: "success" | "secondary" | "warning" | "destructive";
    label: TranslationKey;
    dot: string;
    pulse?: boolean;
  }
> = {
  running: {
    variant: "success",
    label: "common.running",
    dot: "bg-success",
  },
  stopped: {
    variant: "secondary",
    label: "common.stopped",
    dot: "bg-muted-foreground/50",
  },
  starting: {
    variant: "warning",
    label: "common.starting",
    dot: "bg-warning",
    pulse: true,
  },
  error: {
    variant: "destructive",
    label: "common.error",
    dot: "bg-destructive",
    pulse: true,
  },
};

export function StatusBadge({ status }: { status: ServiceStatus }) {
  const { t } = useI18n();
  const config = statusConfig[status];

  return (
    <Badge variant={config.variant} className="gap-1.5 pl-1.5">
      <span className="relative flex size-1.5">
        {config.pulse ? (
          <span
            className={cn(
              "absolute inline-flex size-full animate-ping rounded-full opacity-50",
              config.dot,
            )}
          />
        ) : null}
        <span
          className={cn("relative inline-flex size-1.5 rounded-full", config.dot)}
        />
      </span>
      {t(config.label)}
    </Badge>
  );
}
