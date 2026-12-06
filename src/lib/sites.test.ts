import { describe, expect, it } from "vitest";

import { isValidSiteName, normalizeSiteName, siteDomain } from "@/lib/sites";

describe("normalizeSiteName", () => {
  it("lowercases and trims input", () => {
    expect(normalizeSiteName("  MyProject  ")).toBe("myproject");
  });

  it("removes the .test suffix", () => {
    expect(normalizeSiteName("MyProject.test")).toBe("myproject");
  });

  it("keeps inner dashes and underscores", () => {
    expect(normalizeSiteName("my_project-2")).toBe("my_project-2");
  });
});

describe("isValidSiteName", () => {
  it("accepts common project names", () => {
    expect(isValidSiteName("app")).toBe(true);
    expect(isValidSiteName("my-app_2")).toBe(true);
    expect(isValidSiteName("7")).toBe(true);
  });

  it("rejects invalid characters and edges", () => {
    expect(isValidSiteName("has space")).toBe(false);
    expect(isValidSiteName("-leading")).toBe(false);
    expect(isValidSiteName("trailing-")).toBe(false);
    expect(isValidSiteName("trailing_")).toBe(false);
    expect(isValidSiteName("")).toBe(false);
  });

  it("rejects names longer than 63 characters", () => {
    expect(isValidSiteName("a".repeat(63))).toBe(true);
    expect(isValidSiteName("a".repeat(64))).toBe(false);
  });
});

describe("siteDomain", () => {
  it("builds a .test domain", () => {
    expect(siteDomain("my-app")).toBe("my-app.test");
  });

  it("supports a custom tld", () => {
    expect(siteDomain("my-app", "localhost")).toBe("my-app.localhost");
  });
});
