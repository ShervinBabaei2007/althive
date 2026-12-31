import { useT, type TranslationKey } from "../i18n";
import type { UserPresence } from "../types";

type PresenceKind = "offline" | "online" | "ingame" | "studio";

function presenceKind(presenceType: number): PresenceKind {
  if (presenceType === 2) {
    return "ingame";
  }
  if (presenceType === 3) {
    return "studio";
  }
  if (presenceType === 1) {
    return "online";
  }
  return "offline";
}

/** Small Roblox presence badge; shows a neutral checking state until the first result. */
export function PresenceBadge({ presence }: { presence?: UserPresence }) {
  const { t } = useT();
  if (!presence) {
    return (
      <span className="badge presence-badge presence-checking">
        <span className="presence-dot" aria-hidden="true" />
        {t("presence.checking")}
      </span>
    );
  }
  if (presence.presenceType < 0) {
    return (
      <span className="badge presence-badge presence-checking">
        <span className="presence-dot" aria-hidden="true" />
        {t("presence.unavailable")}
      </span>
    );
  }
  const kind = presenceKind(presence.presenceType);
  const label =
    kind === "ingame" && presence.lastLocation
      ? t("presence.playing", { game: presence.lastLocation })
      : t(`presence.${kind}` as TranslationKey);
  return (
    <span className={`badge presence-badge presence-${kind}`}>
      <span className="presence-dot" aria-hidden="true" />
      {label}
    </span>
  );
}
