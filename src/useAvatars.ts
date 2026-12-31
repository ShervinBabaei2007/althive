import { useEffect, useState } from "react";

import { bridge } from "./bridge";
import type { AccountSummary } from "./types";

const AVATAR_REFRESH_MS = 10 * 60_000;

/**
 * Loads cached Roblox avatar headshots for the given accounts, refetched on
 * account changes and every ten minutes. Missing images keep the initials fallback.
 */
export function useAvatars(accounts: AccountSummary[]): Record<number, string> {
  const [avatars, setAvatars] = useState<Record<number, string>>({});
  const idsKey = accounts.map((account) => account.userId).join(",");

  useEffect(() => {
    const userIds = idsKey ? idsKey.split(",").map(Number) : [];
    if (userIds.length === 0) {
      return;
    }
    let cancelled = false;
    const load = () => {
      bridge
        .getAvatarThumbnails(userIds)
        .then((items) => {
          if (!cancelled) {
            setAvatars((previous) => ({ ...previous, ...items }));
          }
        })
        .catch(() => undefined);
    };
    load();
    const timer = window.setInterval(load, AVATAR_REFRESH_MS);
    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, [idsKey]);

  return avatars;
}
