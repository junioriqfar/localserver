import { useEffect, useState } from "react";
import { Loader2 } from "lucide-react";

import { AppShell } from "@/components/layout/app-shell";
import { getSnapshot } from "@/lib/api";
import { useI18n } from "@/lib/i18n";
import type { AppSnapshot } from "@/lib/types";

export default function App() {
  const { t } = useI18n();
  const [snapshot, setSnapshot] = useState<AppSnapshot | null>(null);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    let active = true;

    getSnapshot()
      .then((next) => {
        if (active) {
          setSnapshot(next);
        }
      })
      .catch(() => {
        if (active) {
          setFailed(true);
        }
      });

    return () => {
      active = false;
    };
  }, []);

  if (failed) {
    return (
      <div className="flex min-h-screen items-center justify-center px-6">
        <p className="text-sm text-muted-foreground">{t("errors.generic")}</p>
      </div>
    );
  }

  if (!snapshot) {
    return (
      <div className="flex min-h-screen items-center justify-center gap-3 text-sm text-muted-foreground">
        <Loader2 className="size-4 animate-spin" />
        {t("common.appName")}
      </div>
    );
  }

  return <AppShell snapshot={snapshot} onSnapshot={setSnapshot} />;
}
