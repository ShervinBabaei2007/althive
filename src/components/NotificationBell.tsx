import { useEffect, useRef, useState } from "react";

import { formatTime } from "../format";
import { useT } from "../i18n";
import { IconBell } from "./icons";

export interface DisconnectNotice {
  id: number;
  userId: number;
  name: string;
  username: string;
  at: number;
  read: boolean;
}

interface NotificationBellProps {
  items: DisconnectNotice[];
  onMarkAllRead: () => void;
  onClear: () => void;
  onOpenAccounts: () => void;
}

/** Top-bar bell that lists accounts that went offline while AltHive was open. */
export function NotificationBell({
  items,
  onMarkAllRead,
  onClear,
  onOpenAccounts,
}: NotificationBellProps) {
  const { t, lang } = useT();
  const [open, setOpen] = useState(false);
  const wrapper = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) {
      return;
    }
    function onPointerDown(event: Event) {
      if (wrapper.current && !wrapper.current.contains(event.target as Node)) {
        setOpen(false);
      }
    }
    function onKeyDown(event: KeyboardEvent) {
      if (event.key === "Escape") {
        setOpen(false);
      }
    }
    document.addEventListener("pointerdown", onPointerDown);
    document.addEventListener("keydown", onKeyDown);
    return () => {
      document.removeEventListener("pointerdown", onPointerDown);
      document.removeEventListener("keydown", onKeyDown);
    };
  }, [open]);

  const unread = items.filter((item) => !item.read).length;
  const label = unread > 0 ? `${t("notify.title")} (${unread})` : t("notify.title");

  return (
    <div className="notification-wrap" ref={wrapper}>
      <button
        type="button"
        className="btn btn-sm btn-icon notification-button"
        aria-label={label}
        aria-haspopup="dialog"
        aria-expanded={open}
        onClick={() => setOpen((value) => !value)}
      >
        <IconBell size={16} />
        {unread > 0 ? (
          <span className="notification-count" aria-hidden="true">
            {unread > 9 ? "9+" : unread}
          </span>
        ) : null}
      </button>
      {open ? (
        <div className="notification-menu" role="dialog" aria-label={t("notify.title")}>
          <div className="notification-menu-head">
            <span className="text-sm font-semibold">{t("notify.title")}</span>
            <div className="flex items-center gap-1">
              <button
                type="button"
                className="btn btn-ghost btn-sm"
                onClick={onMarkAllRead}
                disabled={unread === 0}
              >
                {t("notify.markAllRead")}
              </button>
              <button
                type="button"
                className="btn btn-ghost btn-sm"
                onClick={onClear}
                disabled={items.length === 0}
              >
                {t("notify.clear")}
              </button>
            </div>
          </div>
          {items.length === 0 ? (
            <p className="notification-empty">{t("notify.empty")}</p>
          ) : (
            <ul className="notification-list">
              {items.map((item) => (
                <li
                  key={item.id}
                  className={`notification-item ${item.read ? "" : "notification-unread"}`}
                >
                  {!item.read ? <span className="notification-dot" aria-hidden="true" /> : null}
                  <div className="min-w-0 flex-1">
                    <p className="text-sm font-medium">
                      {t("notify.disconnected", { name: item.name })}
                    </p>
                    <p className="text-xs text-muted">
                      @{item.username} · {formatTime(new Date(item.at), lang)}
                    </p>
                  </div>
                </li>
              ))}
            </ul>
          )}
          <div className="notification-menu-foot">
            <button
              type="button"
              className="btn btn-sm"
              onClick={() => {
                setOpen(false);
                onOpenAccounts();
              }}
            >
              {t("notify.openAccounts")}
            </button>
          </div>
        </div>
      ) : null}
    </div>
  );
}
