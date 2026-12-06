import { beforeEach, describe, expect, it } from "vitest";

import {
  getWebStatus,
  resetMockState,
  updateWebPorts,
} from "@/lib/api";

describe("web port API", () => {
  beforeEach(() => {
    resetMockState();
  });

  it("persists updated ports across status reads", async () => {
    const updated = await updateWebPorts(8090, 8443, 8091);

    expect(updated.nginx.port).toBe(8090);
    expect(updated.nginx.httpsPort).toBe(8443);
    expect(updated.apache.port).toBe(8091);

    const status = await getWebStatus();
    expect(status.nginx.port).toBe(8090);
    expect(status.nginx.httpsPort).toBe(8443);
    expect(status.apache.port).toBe(8091);
  });

  it("rejects duplicate ports and database port conflicts", async () => {
    await expect(updateWebPorts(8090, 8090, 8091)).rejects.toThrow(
      /conflict/,
    );
    await expect(updateWebPorts(3306, 8443, 8091)).rejects.toThrow(
      /conflict/,
    );
  });
});
