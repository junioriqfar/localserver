import { useState } from "react";
import { CircleAlert, Server } from "lucide-react";

import { PageHeader } from "@/components/page-header";
import { ServiceList } from "@/components/service-list";
import { Badge } from "@/components/ui/badge";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { setService } from "@/lib/api";
import { useI18n } from "@/lib/i18n";
import type { AppSnapshot, ServiceKind } from "@/lib/types";
import { cn } from "@/lib/utils";

interface ServicesPageProps {
  snapshot: AppSnapshot;
  onSnapshot: (snapshot: AppSnapshot) => void;
}

type ServiceFilter = "all" | "running" | "stopped";

export function ServicesPage({ snapshot, onSnapshot }: ServicesPageProps) {
  const { t } = useI18n();
  const [pendingId, setPendingId] = useState<ServiceKind | null>(null);
  const [error, setError] = useState("");
  const [filter, setFilter] = useState<ServiceFilter>("all");

  const running = snapshot.services.filter(
    (service) => service.status === "running",
  ).length;
  const stopped = snapshot.services.length - running;

  function filterServices(value: ServiceFilter) {
    return snapshot.services.filter((service) => {
      if (value === "running") {
        return service.status === "running";
      }
      if (value === "stopped") {
        return service.status !== "running";
      }
      return true;
    });
  }

  async function handleToggle(id: ServiceKind, action: "start" | "stop") {
    setPendingId(id);
    setError("");
    try {
      const next = await setService(id, action);
      onSnapshot(next);
    } catch {
      setError(t("errors.generic"));
    } finally {
      setPendingId(null);
    }
  }

  const filters: { id: ServiceFilter; label: string; count: number }[] = [
    { id: "all", label: t("common.all"), count: snapshot.services.length },
    { id: "running", label: t("common.running"), count: running },
    { id: "stopped", label: t("common.stopped"), count: stopped },
  ];

  return (
    <>
      <PageHeader
        icon={Server}
        title={t("services.title")}
        description={t("services.subtitle")}
        action={
          <Badge variant={running > 0 ? "success" : "secondary"}>
            {running}/{snapshot.services.length}{" "}
            {t("common.running").toLowerCase()}
          </Badge>
        }
      />

      <Card>
        <Tabs value={filter} onValueChange={(value) => setFilter(value as ServiceFilter)}>
          <CardHeader className="border-b border-border/70 pb-4">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div>
                <CardTitle>{t("services.title")}</CardTitle>
                <CardDescription>{t("services.routingNote")}</CardDescription>
              </div>
              <TabsList className="h-8">
                {filters.map((item) => (
                  <TabsTrigger
                    key={item.id}
                    value={item.id}
                    className="gap-1.5 px-2.5 text-xs"
                  >
                    {item.label}
                    <span
                      className={cn(
                        "rounded-full bg-muted px-1.5 py-0.5 text-[10px] leading-none tabular-nums",
                        "group-data-[variant=default]/tabs-list:data-[state=active]:bg-background",
                      )}
                    >
                      {item.count}
                    </span>
                  </TabsTrigger>
                ))}
              </TabsList>
            </div>
          </CardHeader>
          <CardContent className="pt-1">
            {filters.map((item) => {
              const services = filterServices(item.id);
              return (
                <TabsContent key={item.id} value={item.id}>
                  {services.length === 0 ? (
                    <p className="py-8 text-center text-sm text-muted-foreground">
                      {t("services.noMatch")}
                    </p>
                  ) : (
                    <ServiceList
                      services={services}
                      onToggle={handleToggle}
                      pendingId={pendingId}
                    />
                  )}
                </TabsContent>
              );
            })}
            {error ? (
              <p className="flex items-center gap-1.5 pt-3 text-xs text-destructive">
                <CircleAlert className="size-3.5" />
                {error}
              </p>
            ) : null}
          </CardContent>
        </Tabs>
      </Card>
    </>
  );
}
