import { useMemo, useState } from "react";

import { displayNameOf, initialsOf } from "../format";
import { useT } from "../i18n";
import { DEFAULT_KEYBINDINGS, comboKeycaps } from "../shortcuts";
import type { AccountSummary, Keybindings, ViewKey } from "../types";
import { KeyCombo, Modal } from "./ui";

interface CommandPaletteProps {
  pages: { key: ViewKey; label: string }[];
  accounts: AccountSummary[];
  onNavigate: (view: ViewKey) => void;
  onOpenAccounts: () => void;
  onShowShortcuts: () => void;
  onOpenAutoClicker: () => void;
  onClose: () => void;
}

/** Ctrl/Cmd+K quick jump to a page, an account, or a common action. */
export function CommandPalette({
  pages,
  accounts,
  onNavigate,
  onOpenAccounts,
  onShowShortcuts,
  onOpenAutoClicker,
  onClose,
}: CommandPaletteProps) {
  const { t } = useT();
  const [query, setQuery] = useState("");

  const needle = query.trim().toLowerCase();
  const matchingPages = useMemo(
    () =>
      pages.filter(
        ({ key, label }) => !needle || label.toLowerCase().includes(needle) || key.includes(needle),
      ),
    [pages, needle],
  );
  const matchingAccounts = useMemo(() => {
    if (!needle) {
      return accounts.slice(0, 8);
    }
    return accounts
      .filter((account) =>
        [displayNameOf(account), account.username, account.displayName, account.group]
          .join(" ")
          .toLowerCase()
          .includes(needle),
      )
      .slice(0, 8);
  }, [accounts, needle]);
  const matchingActions = useMemo(() => {
    const actions = [
      { key: "shortcuts", label: t("shortcuts.title"), run: onShowShortcuts },
      { key: "autoclicker", label: t("shortcuts.autoAction"), run: onOpenAutoClicker },
    ];
    return actions.filter(
      ({ key, label }) => !needle || label.toLowerCase().includes(needle) || key.includes(needle),
    );
  }, [needle, t, onShowShortcuts, onOpenAutoClicker]);

  const empty =
    matchingPages.length === 0 && matchingAccounts.length === 0 && matchingActions.length === 0;

  return (
    <Modal title={t("shortcuts.paletteTitle")} onClose={onClose}>
      <div className="flex flex-col gap-3">
        <input
          className="input"
          value={query}
          onChange={(event) => setQuery(event.target.value)}
          placeholder={t("shortcuts.palettePlaceholder")}
          aria-label={t("shortcuts.palettePlaceholder")}
          autoFocus
          autoComplete="off"
        />
        {empty ? <p className="text-sm text-muted">{t("shortcuts.paletteEmpty")}</p> : null}
        {matchingActions.length > 0 ? (
          <div className="flex flex-col gap-1">
            <span className="nav-section-label p-0">{t("shortcuts.actions")}</span>
            {matchingActions.map(({ key, label, run }) => (
              <button
                key={key}
                type="button"
                className="menu-item"
                onClick={() => {
                  run();
                  onClose();
                }}
              >
                {label}
              </button>
            ))}
          </div>
        ) : null}
        {matchingPages.length > 0 ? (
          <div className="flex flex-col gap-1">
            <span className="nav-section-label p-0">{t("shortcuts.pages")}</span>
            {matchingPages.map(({ key, label }) => (
              <button
                key={key}
                type="button"
                className="menu-item"
                onClick={() => {
                  onNavigate(key);
                  onClose();
                }}
              >
                {label}
              </button>
            ))}
          </div>
        ) : null}
        {matchingAccounts.length > 0 ? (
          <div className="flex flex-col gap-1">
            <span className="nav-section-label p-0">{t("shortcuts.accounts")}</span>
            {matchingAccounts.map((account) => (
              <button
                key={account.userId}
                type="button"
                className="menu-item flex items-center gap-2"
                onClick={() => {
                  onOpenAccounts();
                  onClose();
                }}
              >
                <span className="avatar avatar-sm">{initialsOf(account)}</span>
                <span className="truncate">{displayNameOf(account)}</span>
              </button>
            ))}
          </div>
        ) : null}
      </div>
    </Modal>
  );
}

interface ShortcutsModalProps {
  bindings: Keybindings;
  platform?: string;
  onOpenSettings: () => void;
  onClose: () => void;
}

/** Help panel listing the active keyboard shortcuts with visible key caps. */
export function ShortcutsModal({
  bindings,
  platform,
  onOpenSettings,
  onClose,
}: ShortcutsModalProps) {
  const { t } = useT();
  // Fall back per field so a missing binding never blanks the whole app.
  const active: Keybindings = {
    commandPalette: bindings?.commandPalette || DEFAULT_KEYBINDINGS.commandPalette,
    searchAccounts: bindings?.searchAccounts || DEFAULT_KEYBINDINGS.searchAccounts,
    lockVault: bindings?.lockVault || DEFAULT_KEYBINDINGS.lockVault,
    showShortcuts: bindings?.showShortcuts || DEFAULT_KEYBINDINGS.showShortcuts,
    toggleAutoClicker: bindings?.toggleAutoClicker || DEFAULT_KEYBINDINGS.toggleAutoClicker,
  };
  const rows: [string, string][] = [
    [active.commandPalette, t("shortcuts.jump")],
    [active.searchAccounts, t("shortcuts.search")],
    [active.lockVault, t("shortcuts.lock")],
    [active.showShortcuts, t("shortcuts.help")],
    [active.toggleAutoClicker, t("shortcuts.autoClicker")],
  ];
  const helpKey = comboKeycaps(active.showShortcuts, platform).join(" ");
  return (
    <Modal title={t("shortcuts.title")} onClose={onClose}>
      <div className="flex flex-col gap-3">
        <p className="text-xs text-muted">{t("shortcuts.hint", { key: helpKey })}</p>
        <ul className="flex flex-col gap-2">
          {rows.map(([combo, label]) => (
            <li key={label} className="flex items-center justify-between gap-3 text-sm">
              <span>{label}</span>
              <KeyCombo combo={combo} platform={platform} size="sm" />
            </li>
          ))}
        </ul>
        <p className="text-xs text-muted">{t("shortcuts.autoClickerNote")}</p>
        <div>
          <button type="button" className="btn btn-sm" onClick={onOpenSettings}>
            {t("shortcuts.openSettings")}
          </button>
        </div>
      </div>
    </Modal>
  );
}
