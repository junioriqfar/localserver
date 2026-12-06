import {
  Database,
  Globe,
  LayoutDashboard,
  Radio,
  ScrollText,
  Server,
  Settings,
  type LucideIcon,
} from "lucide-react";

import { Button } from "@/components/ui/button";
import { Progress } from "@/components/ui/progress";
import { ScrollArea } from "@/components/ui/scroll-area";
import { Separator } from "@/components/ui/separator";
import { useI18n, type TranslationKey } from "@/lib/i18n";
import type { AppSnapshot } from "@/lib/types";
import { cn } from "@/lib/utils";

export type PageId = "dashboard" | "sites" | "services" | "databases" | "settings";

interface NavItem {
  id: PageId;
  label: TranslationKey;
  icon: LucideIcon;
}

const workspaceNav: NavItem[] = [
  { id: "dashboard", label: "nav.dashboard", icon: LayoutDashboard },
  { id: "sites", label: "nav.sites", icon: Globe },
  { id: "services", label: "nav.services", icon: Server },
  { id: "databases", label: "nav.databases", icon: Database },
];

const systemNav: NavItem[] = [
  { id: "settings", label: "nav.settings", icon: Settings },
];

interface SidebarProps {
  active: PageId;
  onNavigate: (page: PageId) => void;
  snapshot: AppSnapshot;
}

export function Sidebar({ active, onNavigate, snapshot }: SidebarProps) {
  const { t } = useI18n();
  const running = snapshot.services.filter(
    (service) => service.status === "running",
  ).length;
  const total = snapshot.services.length;
  const progress = total === 0 ? 0 : Math.round((running / total) * 100);

  const renderItem = (item: NavItem) => {
    const Icon = item.icon;
    const isActive = active === item.id;

    return (
      <Button
        key={item.id}
        type="button"
        variant="ghost"
        size="sm"
        onClick={() => onNavigate(item.id)}
        aria-current={isActive ? "page" : undefined}
        className={cn(
          "group relative h-auto w-full justify-start gap-2.5 rounded-lg px-2.5 py-2 text-[13px] font-medium text-muted-foreground hover:bg-sidebar-accent hover:text-sidebar-accent-foreground",
          isActive &&
            "bg-card text-foreground shadow-xs ring-1 ring-sidebar-border hover:bg-card hover:text-foreground",
        )}
      >
        {isActive ? (
          <span className="absolute inset-y-2 left-0 w-0.5 rounded-full bg-primary" />
        ) : null}
        <Icon
          className={cn(
            "size-4 transition-colors",
            isActive
              ? "text-primary"
              : "text-muted-foreground/80 group-hover:text-foreground",
          )}
        />
        <span className="truncate">{t(item.label)}</span>
      </Button>
    );
  };

  return (
    <aside className="flex w-60 shrink-0 flex-col border-r border-sidebar-border bg-sidebar text-sidebar-foreground">
      <div className="flex h-16 items-center gap-3 px-4">
        <div className="flex size-9 items-center justify-center rounded-xl bg-primary text-primary-foreground shadow-sm">
          <Server className="size-[18px]" />
        </div>
        <div className="min-w-0 flex-1">
          <p className="truncate text-sm font-semibold tracking-tight">
            {t("common.appName")}
          </p>
          <p className="text-[11px] text-muted-foreground">
            {t("common.beta")} · v{snapshot.version}
          </p>
        </div>
      </div>

      <Separator className="bg-sidebar-border" />

      <ScrollArea className="flex-1">
        <nav className="px-3 py-4">
          <p className="px-2 pb-2 text-[10px] font-semibold tracking-[0.12em] text-muted-foreground uppercase">
            {t("nav.workspace")}
          </p>
          <div className="space-y-0.5">
            {workspaceNav.map(renderItem)}
          </div>

          <Separator className="my-4 bg-sidebar-border" />

          <div className="space-y-0.5">{systemNav.map(renderItem)}</div>
        </nav>
      </ScrollArea>

      <div className="p-3">
        <div className="rounded-xl border border-sidebar-border bg-card/70 p-3.5 shadow-xs">
          <div className="flex items-center justify-between gap-2">
            <p className="text-[10px] font-semibold tracking-[0.1em] text-muted-foreground uppercase">
              {t("sidebar.localStack")}
            </p>
            <span className="flex items-center gap-1.5 text-[11px] font-medium text-success">
              <span className="relative flex size-1.5">
                {running > 0 ? (
                  <span className="absolute inline-flex size-full animate-ping rounded-full bg-success opacity-50" />
                ) : null}
                <span className="relative inline-flex size-1.5 rounded-full bg-success" />
              </span>
              {running}/{total}
            </span>
          </div>
          <Progress value={progress} className="mt-3 h-1" />
          <div className="mt-2.5 flex items-center justify-between gap-2 text-[11px] text-muted-foreground">
            <span className="flex items-center gap-1.5">
              <ScrollText className="size-3" />
              {t("common.running")}
            </span>
            <span className="flex items-center gap-1.5">
              <Radio className="size-3" />
              {t("topbar.tray")}
            </span>
          </div>
        </div>
      </div>
    </aside>
  );
}
