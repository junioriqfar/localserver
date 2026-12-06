import { describe, expect, it } from "vitest";

import { translate } from "@/lib/i18n";

describe("translate", () => {
  it("returns Indonesian copy", () => {
    expect(translate("id", "nav.dashboard")).toBe("Dasbor");
    expect(translate("id", "common.running")).toBe("Berjalan");
  });

  it("returns English copy", () => {
    expect(translate("en", "nav.dashboard")).toBe("Dashboard");
    expect(translate("en", "common.running")).toBe("Running");
  });

  it("interpolates parameters", () => {
    expect(translate("en", "dashboard.runningHint", { total: 4 })).toBe(
      "of 4 services",
    );
    expect(translate("id", "dashboard.runningHint", { total: 4 })).toBe(
      "dari 4 layanan",
    );
  });

  it("keeps unknown placeholders untouched", () => {
    expect(translate("en", "dashboard.runningHint", {})).toBe(
      "of {total} services",
    );
  });
});
