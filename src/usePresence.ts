import { useEffect, useRef, useState } from "react";

import { bridge } from "./bridge";
import type { AccountSummary, UserPresence } from "./types";

const PRESENCE_REFRESH_MS = 30_000;

/** Returns accounts that were online in the last check and are now offline. */
export function findDisconnectedAccounts(
  previousTypes: Record<number, number>,
  items: UserPresence[],
  accounts: AccountSummary[],
): AccountSummary[] {
  const byId = new Map(accounts.map((account) => [account.userId, account]));
  const disconnected: AccountSummary[] = [];
  for (const item of items) {
    const previousType = previousTypes[item.userId];
    if (previousType !== undefined && previousType > 0 && item.presenceType === 0) {
      const account = byId.get(item.userId);
      if (account) {
        disconnected.push(account);
      }
    }
  }
  return disconnected;
}

function unavailablePresence(userId: number): UserPresence {
  return {
    userId,
    presenceType: -1,
    placeId: null,
    rootPlaceId: null,
    gameId: null,
    universeId: null,
    lastLocation: "",
    lastOnline: "",
  };
}

/**
 * Fetches public Roblox presence for the given accounts and refreshes it every 30 seconds.
 * Network failures keep the last known result so cards never flicker.
 * `onDisconnect` fires once when an account goes from online to offline.
 */
export function usePresence(
  accounts: AccountSummary[],
  onDisconnect?: (account: AccountSummary) => void,
): Record<number, UserPresence> {
  const [presence, setPresence] = useState<Record<number, UserPresence>>({});
  const previousTypes = useRef<Record<number, number>>({});
  const accountsRef = useRef(accounts);
  const disconnectRef = useRef(onDisconnect);
  const idsKey = accounts.map((account) => account.userId).join(",");

  useEffect(() => {
    accountsRef.current = accounts;
  }, [accounts]);

  useEffect(() => {
    disconnectRef.current = onDisconnect;
  }, [onDisconnect]);

  useEffect(() => {
    const userIds = idsKey ? idsKey.split(",").map(Number) : [];
    if (userIds.length === 0) {
      previousTypes.current = {};
      return;
    }
    let cancelled = false;
    const load = () => {
      bridge
        .getPresence(userIds)
        .then((items) => {
          if (cancelled) {
            return;
          }
          const next: Record<number, UserPresence> = {};
          const nextTypes: Record<number, number> = {};
          for (const item of items) {
            next[item.userId] = item;
            nextTypes[item.userId] = item.presenceType;
          }
          // Roblox leaves out some user IDs (for example deleted users); show them as unavailable.
          for (const userId of userIds) {
            if (!next[userId]) {
              next[userId] = unavailablePresence(userId);
            }
          }
          for (const account of findDisconnectedAccounts(
            previousTypes.current,
            items,
            accountsRef.current,
          )) {
            disconnectRef.current?.(account);
          }
          previousTypes.current = nextTypes;
          setPresence(next);
        })
        .catch(() => {
          if (cancelled) {
            return;
          }
          // Mark unresolved accounts as unavailable so the badge never stays on "Checking…".
          setPresence((previous) => {
            const next = { ...previous };
            for (const userId of userIds) {
              if (!next[userId]) {
                next[userId] = unavailablePresence(userId);
              }
            }
            return next;
          });
        });
    };
    load();
    const timer = window.setInterval(load, PRESENCE_REFRESH_MS);
    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, [idsKey]);

  return presence;
}
