import { useEffect, useMemo, useState } from "react";

import { bridge } from "../bridge";
import { GameThumb } from "../components/GameThumb";
import {
  IconAccounts,
  IconCheck,
  IconGames,
  IconPlay,
  IconPlus,
  IconShield,
} from "../components/icons";
import { PresenceBadge } from "../components/PresenceBadge";
import { EmptyState, Spinner } from "../components/ui";
import { displayNameOf, initialsOf } from "../format";
import { useT } from "../i18n";
import { useAvatars } from "../useAvatars";
import { useGameIcons } from "../useGameIcons";
import type {
  AccountSummary,
  AppSettings,
  CapabilityReport,
  GameLibraryData,
  LibraryGame,
  UserPresence,
  ViewKey,
} from "../types";

const MAX_HOME_ACCOUNTS = 4;
const MAX_HOME_GAMES = 4;

interface DashboardViewProps {
  accounts: AccountSummary[];
  presence: Record<number, UserPresence>;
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
  presence,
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
  const avatars = useAvatars(accounts);
  const [runningCount, setRunningCount] = useState<number | null>(null);
  const [scanning, setScanning] = useState(capabilities.processMonitoring);
  const [scanFailed, setScanFailed] = useState(false);
  const [recoveryConfigured, setRecoveryConfigured] = useState<boolean | null>(null);

  useEffect(() => {
    let cancelled = false;
    bridge
      .getRecoveryStatus()
      .then((status) => {
        if (!cancelled) {
          setRecoveryConfigured(status.recoveryKeyConfigured);
        }
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, []);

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

  const recentAccounts = useMemo(
    () =>
      [...accounts]
        .sort((left, right) => (right.lastUsedAt ?? "").localeCompare(left.lastUsedAt ?? ""))
        .slice(0, MAX_HOME_ACCOUNTS),
    [accounts],
  );
  const recentGames = useMemo(
    () => library.recent.slice(0, MAX_HOME_GAMES),
    [library.recent],
  );
  const gameIcons = useGameIcons(recentGames.map((game) => game.universeId));
  const onlineCount = useMemo(
    () =>
      accounts.reduce(
        (count, account) => ((presence[account.userId]?.presenceType ?? 0) > 0 ? count + 1 : count),
        0,
      ),
    [accounts, presence],
  );
  const presenceLoaded = Object.keys(presence).length > 0;
  const onlineValue = accounts.length === 0 ? "0" : presenceLoaded ? String(onlineCount) : "—";
  const openGamesValue = !capabilities.processMonitoring
    ? "—"
    : scanning
      ? t("dash.scanning")
      : scanFailed
        ? "—"
        : String(runningCount ?? "—");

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
    <div className="flex flex-col gap-4">
      <section className="dashboard-welcome">
        <div className="min-w-0 flex-1">
          <h2 className="dashboard-greeting">{t("dash.hello")}</h2>
          <p className="dashboard-hint">{t("dash.helloHint")}</p>
        </div>
        <div className="dashboard-actions">
          <button type="button" className="btn btn-primary" onClick={onOpenPlaySheet}>
            <IconPlay size={15} />
            {t("dash.playGame")}
          </button>
          <button type="button" className="btn" onClick={onAddAccount}>
            <IconPlus size={15} />
            {t("dash.addAccount")}
          </button>
        </div>
      </section>

      {recoveryConfigured === false ? (
        <div className="notice notice-warning recovery-reminder" role="status">
          <IconShield size={16} />
          <div className="min-w-0 flex-1">
            <p className="text-sm font-semibold">{t("recoveryKey.reminderTitle")}</p>
            <p className="text-xs leading-relaxed">{t("recoveryKey.reminderBody")}</p>
          </div>
          <button type="button" className="btn btn-sm" onClick={() => onNavigate("safety")}>
            {t("recoveryKey.reminderAction")}
          </button>
        </div>
      ) : null}

      {!onboardingDone ? (
        <section className="panel" aria-labelledby="dashboard-start-heading">
          <div className="panel-header">
            <h2 id="dashboard-start-heading" className="panel-title">
              {t("dash.startHere")}
            </h2>
          </div>
          <div className="flex flex-col gap-4 p-4">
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

      <section className="dashboard-stats" aria-label={t("dash.overview")}>
        <div className="dashboard-stat">
          <span className="dashboard-stat-label">{t("dash.accounts")}</span>
          <span className="dashboard-stat-value">{accounts.length}</span>
        </div>
        <div className="dashboard-stat">
          <span className="dashboard-stat-label">{t("dash.onlineNow")}</span>
          <span className="dashboard-stat-value">{onlineValue}</span>
        </div>
        <button
          type="button"
          className="dashboard-stat dashboard-stat-button"
          onClick={() => onNavigate("clients")}
          aria-label={`${t("dash.running")}: ${openGamesValue}`}
        >
          <span className="dashboard-stat-label">{t("dash.running")}</span>
          <span className="dashboard-stat-value">
            {scanning && capabilities.processMonitoring ? <Spinner /> : openGamesValue}
          </span>
        </button>
      </section>

      <div className="dashboard-columns">
        <section className="panel" aria-labelledby="dashboard-accounts-heading">
          <div className="panel-header">
            <h2 id="dashboard-accounts-heading" className="panel-title">
              {t("dash.recentAccounts")}
            </h2>
            {accounts.length > MAX_HOME_ACCOUNTS ? (
              <button
                type="button"
                className="btn btn-sm"
                onClick={() => onNavigate("accounts")}
              >
                {t("dash.viewAll")}
              </button>
            ) : accounts.length > 0 ? (
              <span className="text-xs text-muted">
                {t("dash.vaultSummary", { count: accounts.length })}
              </span>
            ) : null}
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
                    className="dashboard-account-row"
                    onClick={() => onNavigate("accounts")}
                  >
                    {avatars[account.userId] ? (
                      <img className="avatar avatar-img" src={avatars[account.userId]} alt="" />
                    ) : (
                      <span className="avatar">{initialsOf(account)}</span>
                    )}
                    <span className="min-w-0 flex-1">
                      <span className="block truncate text-sm font-semibold">
                        {displayNameOf(account)}
                      </span>
                      <span className="block truncate text-xs text-muted">
                        @{account.username}
                      </span>
                    </span>
                    {account.health === "expired" ? (
                      <span className="badge badge-expired">
                        {t("accounts.health.expired")}
                      </span>
                    ) : null}
                    <PresenceBadge presence={presence[account.userId]} />
                  </button>
                </li>
              ))}
            </ul>
          )}
        </section>

        <div className="flex flex-col gap-4">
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

          <section className="panel" aria-labelledby="dashboard-games-heading">
            <div className="panel-header">
              <h2 id="dashboard-games-heading" className="panel-title">
                {t("dash.recentGames")}
              </h2>
              <button type="button" className="btn btn-sm" onClick={() => onNavigate("games")}>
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
                    <GameThumb name={game.name} icon={gameIcons[game.universeId]} />
                    <span className="min-w-0 flex-1 truncate text-sm font-medium">
                      {game.name}
                    </span>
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
          </section>
        </div>
      </div>
    </div>
  );
}
