import { useState } from "react";

import { Sidebar, type PageId } from "@/components/layout/sidebar";
import { Topbar } from "@/components/layout/topbar";
import { TooltipProvider } from "@/components/ui/tooltip";
import { DashboardPage } from "@/pages/dashboard";
import { DatabasesPage } from "@/pages/databases";
import { ServicesPage } from "@/pages/services";
import { SettingsPage } from "@/pages/settings";
import { SitesPage } from "@/pages/sites";
import type { AppSnapshot } from "@/lib/types";

interface AppShellProps {
  snapshot: AppSnapshot;
  onSnapshot: (snapshot: AppSnapshot) => void;
}

export function AppShell({ snapshot, onSnapshot }: AppShellProps) {
  const [page, setPage] = useState<PageId>("dashboard");

  return (
    <TooltipProvider delayDuration={250}>
      <div className="flex h-screen overflow-hidden bg-background">
        <Sidebar active={page} onNavigate={setPage} snapshot={snapshot} />
        <div className="flex min-w-0 flex-1 flex-col">
          <Topbar page={page} />
          <main className="flex-1 overflow-y-auto">
            <div
              key={page}
              className="mx-auto w-full max-w-6xl animate-in px-6 py-6 duration-200 fade-in-0 lg:px-8 lg:py-7"
            >
              {page === "dashboard" ? (
                <DashboardPage snapshot={snapshot} onNavigate={setPage} />
              ) : null}
              {page === "sites" ? (
                <SitesPage snapshot={snapshot} onSnapshot={onSnapshot} />
              ) : null}
              {page === "services" ? (
                <ServicesPage snapshot={snapshot} onSnapshot={onSnapshot} />
              ) : null}
              {page === "databases" ? (
                <DatabasesPage snapshot={snapshot} />
              ) : null}
              {page === "settings" ? (
                <SettingsPage snapshot={snapshot} />
              ) : null}
            </div>
          </main>
        </div>
      </div>
    </TooltipProvider>
  );
}
