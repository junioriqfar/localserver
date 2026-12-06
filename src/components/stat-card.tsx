import { ArrowUpRight, type LucideIcon } from "lucide-react";

import { Card, CardContent } from "@/components/ui/card";
import { cn } from "@/lib/utils";

interface StatCardProps {
  label: string;
  value: string | number;
  hint: string;
  icon: LucideIcon;
  accent?: string;
}

export function StatCard({
  label,
  value,
  hint,
  icon: Icon,
  accent = "bg-primary/10 text-primary ring-primary/15",
}: StatCardProps) {
  return (
    <Card className="group gap-0 border-border/70 py-0 transition-colors hover:border-border">
      <CardContent className="p-5">
        <div className="flex items-start justify-between gap-3">
          <p className="text-[11px] font-medium tracking-[0.08em] text-muted-foreground uppercase">
            {label}
          </p>
          <span
            className={cn(
              "flex size-8 items-center justify-center rounded-lg ring-1 ring-inset",
              accent,
            )}
          >
            <Icon className="size-4" />
          </span>
        </div>
        <div className="mt-3 flex items-end justify-between gap-2">
          <p className="text-[28px] leading-none font-semibold tracking-tight tabular-nums">
            {value}
          </p>
          <ArrowUpRight className="mb-1 size-3.5 text-muted-foreground/0 transition-colors group-hover:text-muted-foreground/60" />
        </div>
        <p className="mt-2 text-xs text-muted-foreground">{hint}</p>
      </CardContent>
    </Card>
  );
}
