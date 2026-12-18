import { useEffect, useMemo, useState } from "react";

import { bridge } from "../bridge";
import { AccountPickerModal } from "../components/modals";
import {
  IconAccounts,
  IconBackup,
  IconClients,
  IconGames,
  IconPlay,
} from "../components/icons";
import { EmptyState, Spinner } from "../components/ui";
import { displayNameOf, formatDateTime, initialsOf } from "../format";
import { useT } from "../i18n";
import type {
  AccountSummary,
  CapabilityReport,
  GameLibraryData,
  LaunchRequest,
  LibraryGame,
  ViewKey,
} from "../types";

interface DashboardViewProps {
  accounts: AccountSummary[];
  library: GameLibraryData;
  capabilities: CapabilityReport;
  onNavigate: (view: ViewKey) => void;
  onLaunch: (request: LaunchRequest) => void;
}

export function DashboardView({
  accounts,
  library,
  capabilities,
  onNavigate,
  onLaunch,
}: DashboardViewProps) {
  const { t, lang } = useT();
  const [runningCount, setRunningCount] = useState<number | null>(null);
  const [scanning, setScanning] = useState(capabilities.processMonitoring);
  const [scanFailed, setScanFailed] = useState(false);
  const [gameToLaunch, setGameToLaunch] = useState<LibraryGame | null>(null);

  useEffect(() => {
    if (!capabilities.processMonitoring) {
      return;
    }
    let cancelled = false;
    bridge
      .scanClients()
      .then((clients) => {
        if (!cancelled) {
          setRunningCount(clients.length);
          setScanFailed(false);
        }
      })
      .catch(() => {
        if (!cancelled) {
          setScanFailed(true);
        }
      })
      .finally(() => {
        if (!cancelled) {
          setScanning(false);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [capabilities.processMonitoring]);

  const healthyCount = useMemo(
    () => accounts.filter((account) => account.health === "healthy").length,
    [accounts],
  );
  const recentAccounts = useMemo(
    () =>
      accounts
        .filter((account) => account.lastUsedAt)
        .sort((left, right) => (right.lastUsedAt ?? "").localeCompare(left.lastUsedAt ?? ""))
        .slice(0, 5),
    [accounts],
  );
  const recentGames = useMemo(() => library.recent.slice(0, 5), [library.recent]);

  return (
    <div className="flex flex-col gap-5">
      <section className="grid grid-cols-2 gap-3 lg:grid-cols-4" aria-label={t("view.dashboard")}>
        <div className="metric-card">
          <span className="metric-label">{t("dash.accounts")}</span>
          <span className="metric-value">{accounts.length}</span>
        </div>
        <div className="metric-card">
          <span className="metric-label">{t("dash.healthy")}</span>
          <span className="metric-value" style={{ color: "var(--success)" }}>
            {healthyCount}
          </span>
        </div>
        <div className="metric-card">
          <span className="metric-label">{t("dash.needsCheck")}</span>
          <span className="metric-value" style={{ color: "var(--warning)" }}>
            {accounts.length - healthyCount}
          </span>
        </div>
        <div className="metric-card">
          <span className="metric-label">{t("dash.running")}</span>
          {!capabilities.processMonitoring ? (
            <>
              <span className="metric-value">—</span>
              <span className="text-xs text-muted">{t("dash.runningUnavailable")}</span>
            </>
          ) : scanning ? (
            <span className="mt-1">
              <Spinner label={t("dash.scanning")} />
            </span>
          ) : (
            <span className="metric-value">{scanFailed ? "—" : (runningCount ?? "—")}</span>
          )}
        </div>
      </section>

      <section className="grid grid-cols-1 gap-5 lg:grid-cols-[1.1fr_1fr]">
        <div className="flex flex-col gap-3">
          <h2 className="text-sm font-semibold">{t("dash.quickActions")}</h2>
          <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
            <button type="button" className="action-card" onClick={() => onNavigate("accounts")}>
              <span className="action-icon">
                <IconAccounts size={17} />
              </span>
              <span>
                <span className="block text-sm font-medium text-ink">{t("dash.manageAccounts")}</span>
                <span className="mt-0.5 block text-xs text-muted">{t("dash.manageAccountsHint")}</span>
              </span>
            </button>
            <button type="button" className="action-card" onClick={() => onNavigate("games")}>
              <span className="action-icon">
                <IconGames size={17} />
              </span>
              <span>
                <span className="block text-sm font-medium text-ink">{t("dash.browseGames")}</span>
                <span className="mt-0.5 block text-xs text-muted">{t("dash.browseGamesHint")}</span>
              </span>
            </button>
            <button type="button" className="action-card" onClick={() => onNavigate("clients")}>
              <span className="action-icon">
                <IconClients size={17} />
              </span>
              <span>
                <span className="block text-sm font-medium text-ink">{t("dash.monitorClients")}</span>
                <span className="mt-0.5 block text-xs text-muted">{t("dash.monitorClientsHint")}</span>
              </span>
            </button>
            <button type="button" className="action-card" onClick={() => onNavigate("backup")}>
              <span className="action-icon">
                <IconBackup size={17} />
              </span>
              <span>
                <span className="block text-sm font-medium text-ink">{t("dash.openBackup")}</span>
                <span className="mt-0.5 block text-xs text-muted">{t("dash.openBackupHint")}</span>
              </span>
            </button>
          </div>
        </div>

        <div className="panel">
          <div className="panel-header">
            <h2 className="panel-title">{t("dash.recentAccounts")}</h2>
            <span className="text-xs text-muted">
              {t("dash.vaultSummary", { count: accounts.length })}
            </span>
          </div>
          {recentAccounts.length === 0 ? (
            <EmptyState title={t("dash.noAccounts")} />
          ) : (
            <ul className="p-1.5">
              {recentAccounts.map((account) => (
                <li key={account.userId}>
                  <button
                    type="button"
                    className="flex w-full items-center gap-3 rounded-lg px-2.5 py-2 text-left hover:bg-surface-2"
                    onClick={() => onNavigate("accounts")}
                  >
                    <span className="avatar">{initialsOf(account)}</span>
                    <span className="min-w-0 flex-1">
                      <span className="block truncate text-sm font-medium">
                        {displayNameOf(account)}
                      </span>
                      <span className="block truncate text-xs text-muted">
                        @{account.username} · {formatDateTime(account.lastUsedAt, lang)}
                      </span>
                    </span>
                    <span
                      className={`badge ${
                        account.health === "healthy"
                          ? "badge-healthy"
                          : account.health === "expired"
                            ? "badge-expired"
                            : "badge-unchecked"
                      }`}
                    >
                      {t(`accounts.health.${account.health}`)}
                    </span>
                  </button>
                </li>
              ))}
            </ul>
          )}
        </div>
      </section>

      <section className="panel">
        <div className="panel-header">
          <h2 className="panel-title">{t("dash.recentGames")}</h2>
        </div>
        {recentGames.length === 0 ? (
          <EmptyState title={t("dash.noRecent")} />
        ) : (
          <ul>
            {recentGames.map((game) => (
              <li key={`${game.universeId}:${game.placeId}`} className="game-row">
                <span className="game-thumb" aria-hidden="true">
                  {game.name.slice(0, 1)}
                </span>
                <span className="min-w-0 flex-1 truncate text-sm font-medium">{game.name}</span>
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={() => setGameToLaunch(game)}
                  aria-label={`${t("games.play")} ${game.name}`}
                >
                  <IconPlay size={14} />
                  {t("games.play")}
                </button>
              </li>
            ))}
          </ul>
        )}
      </section>

      {gameToLaunch ? (
        <AccountPickerModal
          title={t("accounts.chooseAccountTitle")}
          accounts={accounts}
          onClose={() => setGameToLaunch(null)}
          onSelect={(account) => {
            onLaunch({
              userId: account.userId,
              target: { kind: "place", placeId: gameToLaunch.placeId, jobId: null },
              game: gameToLaunch,
            });
            setGameToLaunch(null);
          }}
        />
      ) : null}
    </div>
  );
}
