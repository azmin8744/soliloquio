import { afterEach, expect, test, vi } from "vitest";
import { logger } from "./logger.ts";

afterEach(() => vi.restoreAllMocks());

test("emits one JSON line with fixed key order", () => {
  const spy = vi.spyOn(console, "log").mockImplementation(() => {});
  logger.warn("auth.refresh_failed", {
    request_id: "r1",
    who: { ip: "1.2.3.4" },
  });
  expect(spy).toHaveBeenCalledTimes(1);
  const line = spy.mock.calls[0][0] as string;
  const obj = JSON.parse(line);
  expect(Object.keys(obj)).toEqual([
    "timestamp",
    "level",
    "service",
    "event",
    "request_id",
    "who",
  ]);
  expect(obj).toMatchObject({
    level: "warn",
    service: "soliloquio-client",
    event: "auth.refresh_failed",
    who: { ip: "1.2.3.4" },
  });
  expect(new Date(obj.timestamp).toISOString()).toBe(obj.timestamp);
});
