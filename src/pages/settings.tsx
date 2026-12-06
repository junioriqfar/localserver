import {
  FolderOpen,
  Globe,
  Languages,
  Lock,
  Moon,
  Network,
  Scale,
  Server,
  Settings,
  Sun,
  Tag,
  type LucideIcon,
} from "lucide-react";

import { PageHeader } from "@/components/page-header";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Switch } from "@/components/ui/switch";
import { useI18n, type Language } from "@/lib/i18n";
import { useTheme } from "@/lib/theme";
import type { AppSnapshot } from "@/lib/types";

export function SettingsPage({ snapshot }: { snapshot: AppSnapshot }) {
  const { language, setLanguage, t } = useI18n();
  const { theme, setTheme } = useTheme();

  return (
    <>
      <PageHeader
        icon={Settings}
        title={t("settings.title")}
        description={t("settings.subtitle")}
      />

      <div className="grid gap-4 lg:grid-cols-5">
        <Card className="lg:col-span-3">
          <CardHeader>
            <CardTitle>{t("settings.appearance")}</CardTitle>
            <CardDescription>{t("settings.appearanceDescription")}</CardDescription>
          </CardHeader>
          <CardContent className="space-y-5">
            <div className="flex items-center justify-between gap-4 rounded-lg border border-border/70 bg-muted/30 p-4">
              <div className="flex min-w-0 items-start gap-3">
                <span className="flex size-9 shrink-0 items-center justify-center rounded-lg bg-primary/10 text-primary ring-1 ring-primary/15 ring-inset">
                  {theme === "dark" ? (
                    <Moon className="size-4" />
                  ) : (
                    <Sun className="size-4" />
                  )}
                </span>
                <div>
                  <Label
                    htmlFor="theme-switch"
                    className="text-sm font-medium"
                  >
                    {t("settings.darkMode")}
                  </Label>
                  <p className="mt-0.5 text-xs leading-relaxed text-muted-foreground">
                    {t("settings.darkModeHint")}
                  </p>
                </div>
              </div>
              <Switch
                id="theme-switch"
                checked={theme === "dark"}
                onCheckedChange={(checked) =>
                  setTheme(checked ? "dark" : "light")
                }
              />
            </div>

            <div className="space-y-2">
              <div className="flex items-end justify-between gap-3">
                <Label
                  htmlFor="settings-language"
                  className="gap-1.5 text-sm font-medium"
                >
                  <Languages className="size-3.5 text-muted-foreground" />
                  {t("settings.language")}
                </Label>
                <span className="text-[11px] text-muted-foreground">
                  {t("settings.languageHint")}
                </span>
              </div>
              <Select
                value={language}
                onValueChange={(value) => setLanguage(value as Language)}
              >
                <SelectTrigger id="settings-language" className="w-full">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value="id">
                    {t("settings.languageId")}
                  </SelectItem>
                  <SelectItem value="en">
                    {t("settings.languageEn")}
                  </SelectItem>
                </SelectContent>
              </Select>
            </div>
          </CardContent>
        </Card>

        <Card className="lg:col-span-2">
          <CardHeader>
            <CardTitle>{t("settings.runtime")}</CardTitle>
            <CardDescription>{t("settings.readonlyNote")}</CardDescription>
          </CardHeader>
          <CardContent>
            <div className="divide-y divide-border/60">
              <RuntimeRow
                icon={Network}
                label={t("settings.httpPort")}
                value={String(snapshot.httpPort)}
              />
              <RuntimeRow
                icon={Lock}
                label={t("settings.httpsPort")}
                value={String(snapshot.httpsPort)}
              />
              <RuntimeRow
                icon={Globe}
                label={t("settings.tld")}
                value={`.${snapshot.tld}`}
              />
              <RuntimeRow
                icon={FolderOpen}
                label={t("settings.dataDir")}
                value={snapshot.dataDir}
              />
            </div>
          </CardContent>
        </Card>

        <Card className="lg:col-span-5">
          <CardHeader>
            <CardTitle>{t("settings.about")}</CardTitle>
            <CardDescription>{t("settings.trayNote")}</CardDescription>
          </CardHeader>
          <CardContent>
            <div className="grid gap-3 sm:grid-cols-3">
              <AboutTile
                icon={Server}
                label={t("settings.application")}
                value={t("common.appName")}
              />
              <AboutTile
                icon={Tag}
                label={t("settings.version")}
                value={snapshot.version}
              />
              <AboutTile
                icon={Scale}
                label={t("common.license")}
                value="MIT"
              />
            </div>
          </CardContent>
        </Card>
      </div>
    </>
  );
}

function RuntimeRow({
  icon: Icon,
  label,
  value,
}: {
  icon: LucideIcon;
  label: string;
  value: string;
}) {
  return (
    <div className="flex items-center justify-between gap-4 py-2.5 first:pt-0 last:pb-0">
      <span className="flex items-center gap-2 text-xs text-muted-foreground">
        <Icon className="size-3.5 text-muted-foreground/70" />
        {label}
      </span>
      <span className="break-all text-right font-mono text-xs font-medium">
        {value}
      </span>
    </div>
  );
}

function AboutTile({
  icon: Icon,
  label,
  value,
}: {
  icon: LucideIcon;
  label: string;
  value: string;
}) {
  return (
    <div className="flex items-center gap-3 rounded-lg border border-border/70 bg-muted/30 px-3.5 py-3">
      <span className="flex size-8 shrink-0 items-center justify-center rounded-lg bg-card text-muted-foreground ring-1 ring-border/70 ring-inset">
        <Icon className="size-4" />
      </span>
      <div className="min-w-0">
        <p className="text-[11px] text-muted-foreground">{label}</p>
        <p className="truncate text-sm font-medium">{value}</p>
      </div>
    </div>
  );
}
