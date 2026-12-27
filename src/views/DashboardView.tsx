import { useEffect, useMemo, useState } from "react";

import { bridge } from "../bridge";
import { AccountPickerModal } from "../components/modals";
import {
  IconAccounts,
  IconClients,
  IconGames,
  IconPlay,
  IconPlus,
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
  onAddAccount: () => void;
}

export function DashboardView({
  accounts,
  library,
  capabilities,
  onNavigate,
  onLaunch,
  onAddAccount,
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
      [...accounts]
        .sort((left, right) => (right.lastUsedAt ?? "").localeCompare(left.lastUsedAt ?? ""))
        .slice(0, 5),
    [accounts],
  );
  const recentGames = useMemo(() => library.recent.slice(0, 5), [library.recent]);

  return (
    <div className="flex flex-col gap-5">
      <section className="hero-card">
        <span className="hero-icon">
          <IconGames size={28} />
        </span>
        <div>
          <h2 className="hero-title">{t("dash.hello")}</h2>
          <p className="hero-text">{t("dash.helloHint")}</p>
        </div>
      </section>

      <section
        className="grid grid-cols-1 gap-3 sm:grid-cols-3"
        aria-label={t("dash.quickActions")}
      >
        <button type="button" className="big-action" onClick={() => onNavigate("games")}>
          <span className="big-action-icon">
            <IconGames size={24} />
          </span>
          <span>
            <span className="big-action-title">{t("dash.playGame")}</span>
            <span className="big-action-hint">{t("dash.playGameHint")}</span>
          </span>
        </button>
        <button type="button" className="big-action" onClick={onAddAccount}>
          <span className="big-action-icon">
            <IconPlus size={24} />
          </span>
          <span>
            <span className="big-action-title">{t("dash.addAccount")}</span>
            <span className="big-action-hint">{t("dash.addAccountHint")}</span>
          </span>
        </button>
        <button type="button" className="big-action" onClick={() => onNavigate("clients")}>
          <span className="big-action-icon">
            <IconClients size={24} />
          </span>
          <span>
            <span className="big-action-title">{t("dash.openGames")}</span>
            <span className="big-action-hint">{t("dash.openGamesHint")}</span>
          </span>
        </button>
      </section>

      <section className="grid grid-cols-2 gap-3 lg:grid-cols-4" aria-label={t("dash.accounts")}>
        <div className="metric-card">
          <span className="metric-label">{t("dash.accounts")}</span>
          <span className="metric-value">{accounts.length}</span>
        </div>
        <div className="metric-card">
          <span className="metric-label">{t("dash.healthy")}</span>
          <span className="metric-value text-success">{healthyCount}</span>
        </div>
        <div className="metric-card">
          <span className="metric-label">{t("dash.needsCheck")}</span>
          <span className="metric-value text-warning">{accounts.length - healthyCount}</span>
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

      <section className="grid grid-cols-1 gap-5 lg:grid-cols-2">
        <div className="panel">
          <div className="panel-header">
            <h2 className="panel-title">{t("dash.recentAccounts")}</h2>
            <span className="text-xs text-muted">
              {t("dash.vaultSummary", { count: accounts.length })}
            </span>
          </div>
          {recentAccounts.length === 0 ? (
            <EmptyState
              icon={<IconAccounts size={24} />}
              title={t("dash.noAccounts")}
              action={
                <button type="button" className="btn btn-primary" onClick={onAddAccount}>
                  <IconPlus size={16} />
                  {t("dash.addFirst")}
                </button>
              }
            />
          ) : (
            <ul className="p-2">
              {recentAccounts.map((account) => (
                <li key={account.userId}>
                  <button
                    type="button"
                    className="flex w-full items-center gap-3 rounded-xl px-2.5 py-2.5 text-left hover:bg-surface-2"
                    onClick={() => onNavigate("accounts")}
                  >
                    <span className="avatar">{initialsOf(account)}</span>
                    <span className="min-w-0 flex-1">
                      <span className="block truncate text-sm font-semibold">
                        {displayNameOf(account)}
                      </span>
                      <span className="block truncate text-xs text-muted">
                        @{account.username}
                        {account.lastUsedAt
                          ? ` · ${formatDateTime(account.lastUsedAt, lang)}`
                          : ""}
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

        <div className="panel">
          <div className="panel-header">
            <h2 className="panel-title">{t("dash.recentGames")}</h2>
            <button
              type="button"
              className="btn btn-sm"
              onClick={() => onNavigate("games")}
            >
              {t("dash.findGame")}
            </button>
          </div>
          {recentGames.length === 0 ? (
            <EmptyState
              icon={<IconGames size={24} />}
              title={t("dash.noRecent")}
              action={
                <button
                  type="button"
                  className="btn btn-primary"
                  onClick={() => onNavigate("games")}
                >
                  <IconPlay size={14} />
                  {t("dash.findGame")}
                </button>
              }
            />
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
                    className="btn btn-sm btn-primary"
                    onClick={() => setGameToLaunch(game)}
                    aria-label={`${t("games.play")} ${game.name}`}
                  >
                    <IconPlay size={13} />
                    {t("games.play")}
                  </button>
                </li>
              ))}
            </ul>
          )}
        </div>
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
