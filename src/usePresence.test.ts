import { describe, expect, it } from "vitest";

import { findDisconnectedAccounts } from "./usePresence";
import type { AccountSummary, UserPresence } from "./types";

const baseAccount: AccountSummary = {
  userId: 1001,
  username: "main_user",
  displayName: "Main User",
  alias: "Main",
  description: "",
  group: "",
  tags: [],
  fields: {},
  valid: true,
  health: "healthy",
  lastUsedAt: null,
  lastValidatedAt: null,
  stale: false,
};

function presence(userId: number, presenceType: number): UserPresence {
  return {
    userId,
    presenceType,
    placeId: null,
    rootPlaceId: null,
    gameId: null,
    universeId: null,
    lastLocation: "",
    lastOnline: "",
  };
}

describe("findDisconnectedAccounts", () => {
  it("finds an account that changed from online to offline", () => {
    const result = findDisconnectedAccounts(
      { 1001: 2 },
      [presence(1001, 0)],
      [baseAccount],
    );
    expect(result.map((account) => account.alias)).toEqual(["Main"]);
  });

  it("ignores an account that was offline before, stays online, or is seen for the first time", () => {
    const accounts = [
      baseAccount,
      { ...baseAccount, userId: 1002, alias: "Alt" },
      { ...baseAccount, userId: 1003, alias: "Other" },
    ];
    expect(
      findDisconnectedAccounts(
        { 1001: 0, 1002: 2 },
        [presence(1001, 0), presence(1002, 2), presence(1003, 0)],
        accounts,
      ),
    ).toEqual([]);
  });

  it("ignores accounts whose last check failed", () => {
    expect(
      findDisconnectedAccounts({ 1001: -1 }, [presence(1001, 0)], [baseAccount]),
    ).toEqual([]);
  });
});
