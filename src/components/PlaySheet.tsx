import { useCallback, useEffect, useMemo, useState, type FormEvent } from "react";

import { bridge } from "../bridge";
import { displayNameOf, initialsOf, shortId } from "../format";
import { describeError, useT } from "../i18n";
import { useGameIcons } from "../useGameIcons";
import type {
  AccountSummary,
  GameLibraryData,
  GameSummary,
  LaunchRequest,
  LibraryGame,
  SavedPlace,
} from "../types";
import { GameThumb } from "./GameThumb";
import { IconPlay, IconSearch, IconX } from "./icons";
import { Modal, Notice, Spinner } from "./ui";

type PlayStep = "game" | "who" | "check";

interface PlaySheetProps {
  accounts: AccountSummary[];
  library: GameLibraryData;
  initialGame: LibraryGame | null;
  initialAccount: AccountSummary | null;
  onClose: () => void;
  onLibraryChange: (library: GameLibraryData) => void;
  onLaunch: (request: LaunchRequest) => void;
  onOpenInRoblox: (placeId: number) => void;
  onAddAccount: () => void;
}

function toLibraryGame(game: Pick<GameSummary, "universeId" | "placeId" | "name">): LibraryGame {
  return { universeId: game.universeId, placeId: game.placeId, name: game.name };
}

/**
 * One shared play flow for Home, Accounts, and Games:
 * choose a game, choose who plays, then confirm and launch.
 */
export function PlaySheet({
  accounts,
  library,
  initialGame,
  initialAccount,
  onClose,
  onLibraryChange,
  onLaunch,
  onOpenInRoblox,
  onAddAccount,
}: PlaySheetProps) {
  const { t } = useT();
  const [step, setStep] = useState<PlayStep>(() => {
    if (initialGame && initialAccount) {
      return "check";
    }
    return initialGame ? "who" : "game";
  });
  const [game, setGame] = useState<LibraryGame | null>(initialGame);
  const [account, setAccount] = useState<AccountSummary | null>(initialAccount);

  const [query, setQuery] = useState("");
  const [results, setResults] = useState<GameSummary[]>([]);
  const [searching, setSearching] = useState(initialGame === null);
  const [searched, setSearched] = useState(false);
  const [searchError, setSearchError] = useState<string | null>(null);
  const [accountQuery, setAccountQuery] = useState("");
  const [placeIdInput, setPlaceIdInput] = useState(
    initialGame && initialGame.placeId > 0 ? String(initialGame.placeId) : "",
  );
  const [mode, setMode] = useState<"place" | "private">("place");
  const [jobId, setJobId] = useState("");
  const [privateLink, setPrivateLink] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [lastServerCheck, setLastServerCheck] = useState<{
    key: string;
    id: string;
    name: string | null;
  } | null>(null);

  const lastServerCandidate = useMemo(() => {
    if (step !== "check" || !game || !account || mode !== "place") {
      return null;
    }
    return (
      library.lastServers.find(
        (entry) => entry.userId === account.userId && entry.placeId === game.placeId,
      ) ?? null
    );
  }, [step, game, account, mode, library.lastServers]);
  const lastServerKey = lastServerCandidate
    ? `${lastServerCandidate.userId}:${lastServerCandidate.placeId}:${lastServerCandidate.jobId}`
    : "";

  // Show "Play again on this server" only while that public server still exists.
  useEffect(() => {
    if (!lastServerCandidate || !game) {
      return;
    }
    let cancelled = false;
    bridge
      .getServers(game.placeId)
      .then((page) => {
        if (cancelled) {
          return;
        }
        const match = page.servers.find((server) => server.id === lastServerCandidate.jobId);
        setLastServerCheck({
          key: lastServerKey,
          id: match?.id ?? "",
          name: match?.name ?? null,
        });
      })
      .catch(() => {
        if (!cancelled) {
          setLastServerCheck({ key: lastServerKey, id: "", name: null });
        }
      });
    return () => {
      cancelled = true;
    };
  }, [lastServerCandidate, lastServerKey, game]);

  const lastServerAvailable =
    lastServerCheck && lastServerCheck.key === lastServerKey && lastServerCheck.id
      ? lastServerCheck
      : null;

  const runSearch = useCallback(
    (searchQuery: string) => {
      setSearching(true);
      setSearchError(null);
      bridge
        .searchGames(searchQuery)
        .then((games) => {
          setResults(games);
          setSearched(true);
        })
        .catch((caught: unknown) => {
          setSearchError(describeError(caught, t));
          setSearched(true);
        })
        .finally(() => setSearching(false));
    },
    [t],
  );

  // Load popular games the first time the game step is visible. The state
  // updates happen in promise callbacks so the effect body stays side-effect free.
  useEffect(() => {
    if (step !== "game" || searched || initialGame) {
      return;
    }
    let cancelled = false;
    bridge
      .searchGames("")
      .then((games) => {
        if (!cancelled) {
          setResults(games);
          setSearched(true);
        }
      })
      .catch((caught: unknown) => {
        if (!cancelled) {
          setSearchError(describeError(caught, t));
          setSearched(true);
        }
      })
      .finally(() => {
        if (!cancelled) {
          setSearching(false);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [step, searched, initialGame, t]);

  const savedGames = useMemo(() => {
    const seen = new Set<string>();
    const combined = [...library.favorites, ...library.recent];
    return combined.filter((entry) => {
      const key = entry.universeId > 0 ? `u:${entry.universeId}` : `p:${entry.placeId}`;
      if (seen.has(key)) {
        return false;
      }
      seen.add(key);
      return true;
    });
  }, [library]);

  const icons = useGameIcons([
    ...savedGames.map((entry) => entry.universeId),
    ...results.map((entry) => entry.universeId),
  ]);

  const filteredAccounts = useMemo(() => {
    const needle = accountQuery.trim().toLowerCase();
    if (!needle) {
      return accounts;
    }
    return accounts.filter((entry) =>
      [entry.alias, entry.username, entry.displayName, entry.group]
        .join(" ")
        .toLowerCase()
        .includes(needle),
    );
  }, [accounts, accountQuery]);

  function chooseGame(next: LibraryGame) {
    setGame(next);
    setError(null);
    setStep(account ? "check" : "who");
  }

  function selectAccount(next: AccountSummary) {
    setAccount(next);
    setError(null);
    setStep("check");
  }

  function chooseGameId(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const trimmed = placeIdInput.trim();
    if (!/^\d+$/.test(trimmed)) {
      setError(t("accounts.invalidPlace"));
      return;
    }
    const parsed = Number(trimmed);
    if (!Number.isSafeInteger(parsed) || parsed <= 0) {
      setError(t("accounts.invalidPlace"));
      return;
    }
    const matched = savedGames.find((entry) => entry.placeId === parsed);
    const next: LibraryGame =
      matched ?? {
        universeId: 0,
        placeId: parsed,
        name: t("accounts.placeLabel", { placeId: parsed }),
      };
    setGame(next);
    setError(null);
    // Remember manual place IDs as one-click shortcuts, best effort.
    bridge
      .savePlace(parsed)
      .then(onLibraryChange)
      .catch(() => undefined);
    setStep(account ? "check" : "who");
  }

  function playSavedGame(place: SavedPlace) {
    const next: LibraryGame = { universeId: 0, placeId: place.placeId, name: place.name };
    if (account) {
      launch(next, { kind: "place", placeId: place.placeId, jobId: null });
    } else {
      chooseGame(next);
    }
  }

  async function removeSaved(place: SavedPlace) {
    try {
      onLibraryChange(await bridge.removeSavedPlace(place.placeId));
    } catch (caught) {
      setError(describeError(caught, t));
    }
  }

  function launch(nextGame: LibraryGame, target: LaunchRequest["target"]) {
    if (!account) {
      return;
    }
    onLaunch({
      userId: account.userId,
      target,
      game: nextGame,
      skipConfirm: true,
    });
    onClose();
  }

  async function submitCheck(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!game || !account) {
      return;
    }
    setError(null);

    if (mode === "place") {
      const job = jobId.trim();
      launch(game, { kind: "place", placeId: game.placeId, jobId: job ? job : null });
      return;
    }

    if (!privateLink.trim()) {
      setError(t("accounts.privateLinkRequired"));
      return;
    }
    setBusy(true);
    try {
      const target = await bridge.resolvePrivateLink(account.userId, privateLink.trim());
      onLaunch({
        userId: account.userId,
        target: { kind: "private", placeId: target.placeId, linkCode: target.linkCode },
        label: t("accounts.privateServerLabel"),
        game,
        skipConfirm: true,
      });
      onClose();
    } catch (caught) {
      setError(describeError(caught, t));
    } finally {
      setBusy(false);
    }
  }

  const title =
    step === "game"
      ? t("play.stepGame")
      : step === "who"
        ? t("accounts.chooseAccountTitle")
        : account
          ? t("accounts.launchTitle", { name: displayNameOf(account) })
          : t("play.title");

  return (
    <Modal title={title} onClose={busy ? () => undefined : onClose}>
      {error ? <Notice kind="error">{error}</Notice> : null}

      {step === "game" ? (
        <div className="flex flex-col gap-3">
          <form
            className="toolbar"
            role="search"
            onSubmit={(event) => {
              event.preventDefault();
              runSearch(query.trim());
            }}
          >
            <div className="search-box min-w-[200px] flex-1">
              <IconSearch size={16} />
              <input
                className="input"
                value={query}
                onChange={(event) => setQuery(event.target.value)}
                placeholder={t("play.searchPlaceholder")}
                aria-label={t("play.searchPlaceholder")}
                autoFocus
              />
            </div>
            <button type="submit" className="btn btn-primary" disabled={searching}>
              {searching ? <Spinner /> : <IconSearch size={15} />}
              {t("app.search")}
            </button>
          </form>

          {searchError ? <Notice kind="error">{searchError}</Notice> : null}
          {searching ? (
            <div className="flex justify-center py-4">
              <Spinner label={t("games.searching")} />
            </div>
          ) : null}

          {savedGames.length > 0 ? (
            <section aria-label={t("accounts.launchSavedGame")}>
              <h3 className="field-label mb-1.5">{t("accounts.launchSavedGame")}</h3>
              <ul className="flex max-h-40 flex-col gap-1 overflow-y-auto">
                {savedGames.map((entry) => (
                  <li key={`${entry.universeId}:${entry.placeId}`} className="game-row">
                    <GameThumb name={entry.name} icon={icons[entry.universeId]} />
                    <span className="min-w-0 flex-1 truncate text-sm font-medium">
                      {entry.name}
                    </span>
                    <button
                      type="button"
                      className="btn btn-sm btn-primary"
                      onClick={() => playSavedGame(toSavedPlace(entry))}
                      aria-label={`${t("games.play")} ${entry.name}`}
                    >
                      <IconPlay size={13} />
                      {t("games.play")}
                    </button>
                  </li>
                ))}
              </ul>
            </section>
          ) : null}

          {library.savedPlaces.length > 0 ? (
            <section aria-label={t("accounts.savedPlaces")}>
              <h3 className="field-label mb-1.5">{t("accounts.savedPlaces")}</h3>
              <ul className="flex max-h-40 flex-col gap-1 overflow-y-auto">
                {library.savedPlaces.map((place) => (
                  <li key={place.placeId} className="game-row">
                    <GameThumb name={place.name} icon={place.icon ?? undefined} />
                    <button
                      type="button"
                      className="min-w-0 flex-1 truncate text-left text-sm font-medium"
                      onClick={() => {
                        setPlaceIdInput(String(place.placeId));
                        setError(null);
                      }}
                      aria-label={t("accounts.savedPlaceUse", { name: place.name })}
                    >
                      {place.name}
                    </button>
                    <button
                      type="button"
                      className="btn btn-sm btn-primary"
                      onClick={() => playSavedGame(place)}
                      aria-label={t("accounts.savedPlaceJoin", { name: place.name })}
                    >
                      <IconPlay size={13} />
                      {t("games.play")}
                    </button>
                    <button
                      type="button"
                      className="chip-button"
                      onClick={() => void removeSaved(place)}
                      aria-label={t("accounts.savedPlaceRemove", { name: place.name })}
                    >
                      <IconX size={13} />
                    </button>
                  </li>
                ))}
              </ul>
            </section>
          ) : null}

          {searched && !searching && results.length === 0 && !searchError ? (
            <p className="py-2 text-center text-sm text-muted">{t("games.empty")}</p>
          ) : null}

          {results.length > 0 ? (
            <section aria-label={t("games.results")}>
              <h3 className="field-label mb-1.5">{t("games.results")}</h3>
              <ul className="flex max-h-56 flex-col gap-1 overflow-y-auto">
                {results.map((entry) => {
                  const entryGame = toLibraryGame(entry);
                  const key = `${entry.universeId}:${entry.placeId}`;
                  return (
                    <li key={key} className="game-row">
                      <GameThumb name={entry.name} icon={icons[entry.universeId]} />
                      <span className="min-w-0 flex-1 truncate text-sm font-medium">
                        {entry.name}
                      </span>
                      <span className="text-xs text-muted">
                        {t("games.players", { count: entry.playerCount })}
                      </span>
                      <button
                        type="button"
                        className="btn btn-sm btn-primary"
                        disabled={entry.placeId <= 0}
                        onClick={() => chooseGame(entryGame)}
                        aria-label={`${t("games.play")} ${entry.name}`}
                      >
                        <IconPlay size={13} />
                        {t("games.play")}
                      </button>
                    </li>
                  );
                })}
              </ul>
            </section>
          ) : null}

          <section className="play-options-panel" aria-labelledby="play-game-id-heading">
            <h3 id="play-game-id-heading" className="field-label">
              {t("play.haveGameId")}
            </h3>
            <form className="flex flex-wrap items-end gap-2" onSubmit={chooseGameId}>
              <div className="field min-w-[160px] flex-1">
                <label className="field-label" htmlFor="play-game-id">
                  {t("accounts.launchPlace")}
                </label>
                <input
                  id="play-game-id"
                  className="input"
                  inputMode="numeric"
                  value={placeIdInput}
                  onChange={(event) => setPlaceIdInput(event.target.value)}
                  placeholder={t("accounts.launchPlacePlaceholder")}
                  autoComplete="off"
                />
              </div>
              <button type="submit" className="btn">
                {t("play.chooseGame")}
              </button>
            </form>
          </section>
        </div>
      ) : null}

      {step === "who" ? (
        <div className="flex flex-col gap-3">
          {accounts.length === 0 ? (
            <>
              <Notice kind="warning">
                {t("play.noAccounts")} {t("play.openInRobloxHint")}
              </Notice>
              <div className="flex flex-col gap-2 sm:flex-row">
                <button
                  type="button"
                  className="btn btn-primary flex-1"
                  disabled={!game || game.placeId <= 0}
                  onClick={() => game && onOpenInRoblox(game.placeId)}
                >
                  <IconPlay size={14} />
                  {t("play.openInRoblox")}
                </button>
                <button type="button" className="btn flex-1" onClick={onAddAccount}>
                  {t("accounts.add")}
                </button>
              </div>
            </>
          ) : (
            <>
              <div className="search-box">
                <IconSearch size={16} />
                <input
                  className="input"
                  value={accountQuery}
                  onChange={(event) => setAccountQuery(event.target.value)}
                  placeholder={t("accounts.chooseAccountSearch")}
                  aria-label={t("accounts.chooseAccountSearch")}
                  autoFocus
                />
              </div>
              {filteredAccounts.length === 0 ? (
                <p className="py-2 text-center text-sm text-muted">{t("accounts.empty")}</p>
              ) : (
                <ul className="flex max-h-72 flex-col gap-1 overflow-y-auto">
                  {filteredAccounts.map((entry) => (
                    <li key={entry.userId}>
                      <button
                        type="button"
                        className="flex w-full items-center gap-3 rounded-lg border border-transparent px-2 py-2 text-left hover:border-line hover:bg-surface-2"
                        onClick={() => selectAccount(entry)}
                      >
                        <span className="avatar">{initialsOf(entry)}</span>
                        <span className="min-w-0 flex-1">
                          <span className="block truncate text-sm font-medium text-ink">
                            {displayNameOf(entry)}
                          </span>
                          <span className="block truncate text-xs text-muted">
                            @{entry.username}
                            {entry.group ? ` · ${entry.group}` : ""}
                          </span>
                        </span>
                        <span
                          className={`badge ${
                            entry.health === "healthy"
                              ? "badge-healthy"
                              : entry.health === "expired"
                                ? "badge-expired"
                                : "badge-unchecked"
                          }`}
                        >
                          {t(`accounts.health.${entry.health}`)}
                        </span>
                      </button>
                    </li>
                  ))}
                </ul>
              )}
            </>
          )}
          <div>
            <button type="button" className="btn btn-ghost btn-sm" onClick={() => setStep("game")}>
              {t("play.back")}
            </button>
          </div>
        </div>
      ) : null}

      {step === "check" && game && account ? (
        <form className="flex flex-col gap-4" onSubmit={submitCheck}>
          <p className="text-sm leading-relaxed">
            {t("play.joiningAs", { game: game.name, account: displayNameOf(account) })}
          </p>

          {lastServerAvailable ? (
            <div className="flex flex-wrap items-center gap-2">
              <span className="text-xs text-muted">
                {t("games.lastServer", {
                  name: lastServerAvailable.name?.trim() || shortId(lastServerAvailable.id, 8),
                })}
              </span>
              <button
                type="button"
                className="btn btn-sm"
                disabled={busy}
                onClick={() =>
                  launch(game, {
                    kind: "place",
                    placeId: game.placeId,
                    jobId: lastServerAvailable.id,
                  })
                }
              >
                <IconPlay size={13} />
                {t("games.playAgainServer")}
              </button>
            </div>
          ) : null}

          <section className="play-options-panel" aria-labelledby="play-server-options-heading">
            <h3 id="play-server-options-heading" className="field-label">
              {t("play.serverSection")}
            </h3>
            <p className="field-hint">{t("play.serverHint")}</p>
            <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
              <label className="choice-row">
                <input
                  type="radio"
                  name="play-mode"
                  checked={mode === "place"}
                  onChange={() => {
                    setMode("place");
                    setError(null);
                  }}
                />
                <span>{t("play.publicServer")}</span>
              </label>
              <label className="choice-row">
                <input
                  type="radio"
                  name="play-mode"
                  checked={mode === "private"}
                  onChange={() => {
                    setMode("private");
                    setError(null);
                  }}
                />
                <span>{t("play.privateServer")}</span>
              </label>
            </div>
            {mode === "place" ? (
              <div className="field">
                <label className="field-label" htmlFor="play-job-id">
                  {t("accounts.launchJob")}
                </label>
                <input
                  id="play-job-id"
                  className="input font-mono"
                  value={jobId}
                  onChange={(event) => setJobId(event.target.value)}
                  placeholder={t("accounts.launchJobPlaceholder")}
                  autoComplete="off"
                  spellCheck={false}
                />
              </div>
            ) : (
              <div className="field">
                <label className="field-label" htmlFor="play-private-link">
                  {t("accounts.launchPrivate")}
                </label>
                <textarea
                  id="play-private-link"
                  className="textarea font-mono"
                  value={privateLink}
                  onChange={(event) => setPrivateLink(event.target.value)}
                  placeholder={t("accounts.launchPrivatePlaceholder")}
                  autoComplete="off"
                  spellCheck={false}
                />
              </div>
            )}
          </section>

          <div className="flex items-center gap-2">
            <button
              type="button"
              className="btn btn-ghost btn-sm"
              onClick={() => setStep("who")}
              disabled={busy}
            >
              {t("play.back")}
            </button>
            <button type="submit" className="btn btn-primary flex-1" disabled={busy}>
              {busy ? <Spinner /> : <IconPlay size={14} />}
              {busy ? t("accounts.launchWorking") : t("accounts.launchSubmit")}
            </button>
          </div>
        </form>
      ) : null}
    </Modal>
  );
}

function toSavedPlace(game: LibraryGame): SavedPlace {
  return { placeId: game.placeId, name: game.name, icon: null };
}