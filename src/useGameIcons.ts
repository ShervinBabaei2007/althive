import { useEffect, useState } from "react";

import { bridge } from "./bridge";

const GAME_ICON_REFRESH_MS = 10 * 60_000;

/**
 * Loads cached Roblox game icons for the given universe IDs, refetched when the
 * list changes and every ten minutes. Missing images keep the letter fallback.
 */
export function useGameIcons(universeIds: number[]): Record<number, string> {
  const [icons, setIcons] = useState<Record<number, string>>({});
  const validIds = universeIds.filter((id) => id > 0);
  const idsKey = [...new Set(validIds)].sort((left, right) => left - right).join(",");

  useEffect(() => {
    const ids = idsKey ? idsKey.split(",").map(Number) : [];
    if (ids.length === 0) {
      return;
    }
    let cancelled = false;
    const load = () => {
      bridge
        .getGameIcons(ids)
        .then((items) => {
          if (!cancelled && Object.keys(items).length > 0) {
            setIcons((previous) => ({ ...previous, ...items }));
          }
        })
        .catch(() => undefined);
    };
    load();
    const timer = window.setInterval(load, GAME_ICON_REFRESH_MS);
    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, [idsKey]);

  return icons;
}
