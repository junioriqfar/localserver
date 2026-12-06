import { ChevronRight, Languages, Moon, Server, Sun } from "lucide-react";

import type { PageId } from "@/components/layout/sidebar";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuLabel,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Separator } from "@/components/ui/separator";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import { useI18n, type Language, type TranslationKey } from "@/lib/i18n";
import { useTheme, type Theme } from "@/lib/theme";

const pageLabels: Record<PageId, TranslationKey> = {
  dashboard: "nav.dashboard",
  sites: "nav.sites",
  services: "nav.services",
  databases: "nav.databases",
  settings: "nav.settings",
};

export function Topbar({ page }: { page: PageId }) {
  const { language, setLanguage, t } = useI18n();
  const { theme, setTheme } = useTheme();

  return (
    <header className="flex h-14 shrink-0 items-center justify-between gap-4 border-b border-border/70 bg-background/70 px-5 backdrop-blur-md">
      <div className="flex min-w-0 items-center gap-2 text-xs text-muted-foreground">
        <span className="hidden items-center gap-1.5 sm:flex">
          <Server className="size-3.5" />
          {t("common.appName")}
        </span>
        <ChevronRight className="hidden size-3 opacity-50 sm:block" />
        <span className="truncate text-[13px] font-medium text-foreground">
          {t(pageLabels[page])}
        </span>
        <Badge variant="success" className="ml-1 hidden gap-1.5 md:inline-flex">
          <span className="size-1.5 rounded-full bg-success" />
          {t("topbar.environment")}
        </Badge>
      </div>

      <div className="flex items-center gap-0.5">
        <span className="mr-1 hidden items-center gap-1.5 rounded-full border border-border/70 bg-card/60 px-2.5 py-1 text-[11px] text-muted-foreground shadow-xs lg:flex">
          <span className="size-1.5 rounded-full bg-success" />
          {t("topbar.tray")}
        </span>

        <Separator orientation="vertical" className="mx-1 hidden h-5 sm:block" />

        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <Button
              variant="ghost"
              size="sm"
              className="gap-1.5 px-2 text-xs font-medium"
              aria-label={t("topbar.language")}
            >
              <Languages />
              {language.toUpperCase()}
            </Button>
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end" className="w-48">
            <DropdownMenuLabel>{t("topbar.language")}</DropdownMenuLabel>
            <DropdownMenuSeparator />
            <DropdownMenuRadioGroup
              value={language}
              onValueChange={(value) => setLanguage(value as Language)}
            >
              <DropdownMenuRadioItem value="id">
                {t("settings.languageId")}
              </DropdownMenuRadioItem>
              <DropdownMenuRadioItem value="en">
                {t("settings.languageEn")}
              </DropdownMenuRadioItem>
            </DropdownMenuRadioGroup>
          </DropdownMenuContent>
        </DropdownMenu>

        <Tooltip>
          <DropdownMenu>
            <TooltipTrigger asChild>
              <DropdownMenuTrigger asChild>
                <Button
                  variant="ghost"
                  size="icon"
                  aria-label={t("settings.theme")}
                >
                  {theme === "dark" ? (
                    <Moon className="size-4" />
                  ) : (
                    <Sun className="size-4" />
                  )}
                </Button>
              </DropdownMenuTrigger>
            </TooltipTrigger>
            <DropdownMenuContent align="end" className="w-40">
              <DropdownMenuLabel>{t("settings.theme")}</DropdownMenuLabel>
              <DropdownMenuSeparator />
              <DropdownMenuRadioGroup
                value={theme}
                onValueChange={(value) => setTheme(value as Theme)}
              >
                <DropdownMenuRadioItem value="light">
                  <Sun className="size-4" />
                  {t("settings.light")}
                </DropdownMenuRadioItem>
                <DropdownMenuRadioItem value="dark">
                  <Moon className="size-4" />
                  {t("settings.dark")}
                </DropdownMenuRadioItem>
              </DropdownMenuRadioGroup>
            </DropdownMenuContent>
          </DropdownMenu>
          <TooltipContent>{t("settings.theme")}</TooltipContent>
        </Tooltip>
      </div>
    </header>
  );
}
