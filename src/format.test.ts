import { describe, expect, it } from "vitest";

import {
  displayNameOf,
  formatCpu,
  formatDateTime,
  formatMemory,
  formatRelative,
  initialsOf,
  shortId,
} from "./format";
import type { AccountSummary } from "./types";

const account: AccountSummary = {
  userId: 9001,
  username: "fixture_user",
  displayName: "Fixture User",
  alias: "",
  description: "",
  group: "",
  valid: true,
  health: "healthy",
  lastUsedAt: null,
  lastValidatedAt: null,
  stale: false,
  tags: [],
  fields: {},
};

describe("format helpers", () => {
  it("prefers alias, then username, then a numeric fallback", () => {
    expect(displayNameOf(account)).toBe("fixture_user");
    expect(displayNameOf({ ...account, alias: "Main Alt" })).toBe("Main Alt");
    expect(displayNameOf({ ...account, username: "" })).toBe("Fixture User");
    expect(displayNameOf({ ...account, username: "", displayName: "" })).toBe("#9001");
  });

  it("derives compact initials for avatars", () => {
    expect(initialsOf({ ...account, alias: "Main Alt" })).toBe("MA");
    expect(initialsOf({ ...account, alias: "Zed" })).toBe("ZE");
    expect(initialsOf({ ...account, alias: "", username: "", displayName: "" })).toBe("#9");
  });

  it("formats memory and CPU values with safe fallbacks", () => {
    expect(formatMemory(512 * 1024 * 1024)).toBe("512.0 MiB");
    expect(formatMemory(2 * 1024 * 1024 * 1024)).toBe("2.00 GiB");
    expect(formatMemory(-1)).toBe("—");
    expect(formatMemory(Number.NaN)).toBe("—");
    expect(formatCpu(12.34)).toBe("12.3%");
    expect(formatCpu(null)).toBe("—");
    expect(formatCpu(Number.POSITIVE_INFINITY)).toBe("—");
  });

  it("formats timestamps and rejects invalid values", () => {
    expect(formatDateTime(null, "en")).toBe("—");
    expect(formatDateTime("not-a-date", "en")).toBe("—");
    expect(formatDateTime("2026-01-02T03:04:05Z", "en")).not.toBe("—");
  });

  it("truncates long identifiers", () => {
    expect(shortId("abcdefghijkl", 6)).toBe("abcdef…");
    expect(shortId("abc", 6)).toBe("abc");
  });

  it("renders relative past times and rejects invalid values", () => {
    expect(formatRelative(null, "en")).toBeNull();
    expect(formatRelative("not-a-date", "en")).toBeNull();
    const now = Date.now();
    const yesterday = new Date(now - 86_400_000).toISOString();
    const today = new Date(now - 60 * 60_000).toISOString();
    expect(formatRelative(yesterday, "en")).toBe("yesterday");
    expect(formatRelative(today, "en")).toBe("today");
    const longAgo = new Date(now - 24 * 86_400_000).toISOString();
    expect(formatRelative(longAgo, "en")).toBe("24 days ago");
    expect(formatRelative(longAgo, "de")).toBe("vor 24 Tagen");
  });
});
