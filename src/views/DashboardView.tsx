import { useEffect, useMemo, useState } from "react";

import { bridge } from "../bridge";
import {
  IconAccounts,
  IconCheck,
  IconClients,
  IconGames,
  IconPlay,
  IconPlus,
  IconShield,
} from "../components/icons";
import { EmptyState, Spinner } from "../components/ui";
import { displayNameOf, initialsOf } from "../format";
import { useT } from "../i18n";
import type {
  AccountSummary,
  AppSettings,
  CapabilityReport,
  GameLibraryData,
  LibraryGame,
  ViewKey,
} from "../types";

interface DashboardViewProps {
  accounts: AccountSummary[];
  library: GameLibraryData;
  capabilities: CapabilityReport;
  settings: AppSettings;
  onNavigate: (view: ViewKey) => void;
  /** Opens the shared Play sheet with nothing preselected. */
  onOpenPlaySheet: () => void;
  /** Opens the shared Play sheet with this game preselected. */
  onPlayGame: (game: LibraryGame) => void;
  /** Repeats the last game and account in one click. */
  onPlayAgain: () => void;
  onOpenInRoblox: (placeId: number | null) => void;
  onAddAccount: () => void;
  onOpenKeyDialog: (account: AccountSummary) => void;
}

export function DashboardView({
  accounts,
  library,
  capabilities,
  settings,
  onNavigate,
  onOpenPlaySheet,
  onPlayGame,
  onPlayAgain,
  onOpenInRoblox,
  onAddAccount,
  onOpenKeyDialog,
}: DashboardViewProps) {
  const { t } = useT();
  const [runningCount, setRunningCount] = useState<number | null>(null);
  const [scanning, setScanning] = useState(capabilities.processMonitoring);
  const [scanFailed, setScanFailed] = useState(false);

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

  // Onboarding steps tick themselves from local, non-secret state.
  const addStepDone = accounts.length > 0 || settings.noLoginPlayed;
  const pickStepDone =
    library.recent.length > 0 ||
    library.savedPlaces.length > 0 ||
    settings.lastPlayedGame !== null;
  const playStepDone = settings.lastPlayedGame !== null;
  const onboardingDone = addStepDone && pickStepDone && playStepDone;

  const lastPlayed = settings.lastPlayedGame;
  const lastPlayedAccount = lastPlayed
    ? accounts.find((account) => account.userId === lastPlayed.userId) ?? null
    : null;

  function stepRow(done: boolean, label: string) {
    return (
      <li className="step-item">
        <span className={`step-check ${done ? "step-check-done" : ""}`} aria-hidden="true">
          {done ? <IconCheck size={13} /> : null}
        </span>
        <span className={done ? "text-muted line-through" : ""}>{label}</span>
        <span className="sr-only">{done ? t("dash.stepDone") : ""}</span>
      </li>
    );
  }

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

      {!onboardingDone ? (
        <section className="panel" aria-labelledby="dashboard-start-heading">
          <div className="panel-header">
            <h2 id="dashboard-start-heading" className="panel-title">
              {t("dash.startHere")}
            </h2>
          </div>
          <div className="flex flex-col gap-3 p-4">
            <ul className="step-checklist">
              {stepRow(addStepDone, t("dash.stepAdd"))}
              {stepRow(pickStepDone, t("dash.stepPick"))}
              {stepRow(playStepDone, t("dash.stepPlay"))}
            </ul>
            <div className="flex flex-wrap gap-2">
              {!addStepDone ? (
                <>
                  <button type="button" className="btn btn-primary" onClick={onAddAccount}>
                    <IconPlus size={15} />
                    {t("dash.stepAdd")}
                  </button>
                  <button type="button" className="btn" onClick={() => onOpenInRoblox(null)}>
                    <IconPlay size={14} />
                    {t("dash.justWantToPlay")}
                  </button>
                </>
              ) : (
                <button type="button" className="btn btn-primary" onClick={() => onNavigate("games")}>
                  <IconGames size={15} />
                  {t("dash.findGame")}
                </button>
              )}
            </div>
          </div>
        </section>
      ) : null}

      {lastPlayed ? (
        <section className="panel" aria-labelledby="dashboard-play-again-heading">
          <div className="flex flex-wrap items-center gap-3 p-4">
            <div className="min-w-0 flex-1">
              <p className="truncate text-sm font-semibold" id="dashboard-play-again-heading">
                {t("dash.lastPlayed", { game: lastPlayed.name })}
              </p>
              <p className="text-xs text-muted">{t("dash.playAsDifferent")}</p>
            </div>
            {lastPlayedAccount && lastPlayedAccount.health === "expired" ? (
              <button
                type="button"
                className="btn btn-primary"
                onClick={() => onOpenKeyDialog(lastPlayedAccount)}
              >
                <IconShield size={14} />
                {t("dash.playAgainExpired")}
              </button>
            ) : lastPlayedAccount ? (
              <button type="button" className="btn btn-primary" onClick={onPlayAgain}>
                <IconPlay size={14} />
                {t("dash.playAgain")}
              </button>
            ) : (
              <button
                type="button"
                className="btn btn-primary"
                onClick={() =>
                  onPlayGame({
                    universeId: lastPlayed.universeId,
                    placeId: lastPlayed.placeId,
                    name: lastPlayed.name,
                  })
                }
              >
                <IconPlay size={14} />
                {t("dash.playAgain")}
              </button>
            )}
            {accounts.length <= 1 ? (
              <button type="button" className="btn btn-sm" onClick={onAddAccount}>
                <IconPlus size={14} />
                {t("dash.addAnother")}
              </button>
            ) : null}
          </div>
        </section>
      ) : null}

      <section
        className="grid grid-cols-1 gap-3 sm:grid-cols-3"
        aria-label={t("dash.quickActions")}
      >
        <button type="button" className="big-action" onClick={onOpenPlaySheet}>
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
                    onClick={() => onPlayGame(game)}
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
    </div>
  );
}