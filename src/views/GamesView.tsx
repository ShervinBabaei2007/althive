import {
  useCallback,
  useEffect,
  useId,
  useMemo,
  useRef,
  useState,
  type FormEvent,
} from "react";

import { bridge } from "../bridge";
import { GameThumb } from "../components/GameThumb";
import { IconPlay, IconSearch, IconServer, IconStar } from "../components/icons";
import { EmptyState, Modal, Notice, Spinner } from "../components/ui";
import { formatDecimal, formatNumber, shortId } from "../format";
import { describeError, useT } from "../i18n";
import { useGameIcons } from "../useGameIcons";
import type {
  AccountSummary,
  GameLibraryData,
  GameSummary,
  LaunchRequest,
  LibraryGame,
  ServerInfo,
} from "../types";

type NotifyKind = "success" | "error" | "info";

interface GamesViewProps {
  accounts: AccountSummary[];
  library: GameLibraryData;
  onLibraryChange: (library: GameLibraryData) => void;
  onNotify: (kind: NotifyKind, message: string) => void;
  /** Opens the shared Play sheet with this game preselected. */
  onPlayGame: (game: LibraryGame) => void;
  /** No-login path; `null` opens the Roblox home. */
  onOpenInRoblox: (placeId: number | null) => void;
  /** Direct launch used when joining a specific server. */
  onLaunch: (request: LaunchRequest) => void;
}

function toLibraryGame(game: Pick<GameSummary, "universeId" | "placeId" | "name">): LibraryGame {
  return { universeId: game.universeId, placeId: game.placeId, name: game.name };
}

function sameGame(left: LibraryGame, right: LibraryGame): boolean {
  if (left.universeId > 0 && right.universeId > 0) {
    return left.universeId === right.universeId;
  }
  return left.placeId > 0 && left.placeId === right.placeId;
}

interface ServersModalProps {
  game: GameSummary;
  icon?: string;
  accounts: AccountSummary[];
  library: GameLibraryData;
  onLibraryChange: (library: GameLibraryData) => void;
  onClose: () => void;
  onLaunch: (request: LaunchRequest) => void;
  onOpenInRoblox: (placeId: number | null) => void;
}

function ServersModal({
  game,
  icon,
  accounts,
  library,
  onLibraryChange,
  onClose,
  onLaunch,
  onOpenInRoblox,
}: ServersModalProps) {
  const { t, lang } = useT();
  const selectId = useId();
  const [servers, setServers] = useState<ServerInfo[]>([]);
  const [cursor, setCursor] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [loadingMore, setLoadingMore] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [accountId, setAccountId] = useState(accounts[0] ? String(accounts[0].userId) : "");

  useEffect(() => {
    let cancelled = false;
    bridge
      .getServers(game.placeId)
      .then((page) => {
        if (!cancelled) {
          setServers(page.servers);
          setCursor(page.nextPageCursor);
        }
      })
      .catch((caught) => {
        if (!cancelled) {
          setError(describeError(caught, t));
        }
      })
      .finally(() => {
        if (!cancelled) {
          setLoading(false);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [game.placeId, t]);

  async function loadMore() {
    if (!cursor || loadingMore) {
      return;
    }
    setLoadingMore(true);
    setError(null);
    try {
      const page = await bridge.getServers(game.placeId, cursor);
      setServers((previous) => {
        const seen = new Set(previous.map((server) => server.id));
        return [...previous, ...page.servers.filter((server) => !seen.has(server.id))];
      });
      setCursor(page.nextPageCursor);
    } catch (caught) {
      setError(describeError(caught, t));
    } finally {
      setLoadingMore(false);
    }
  }

  const selectedAccount = useMemo(
    () => accounts.find((account) => String(account.userId) === accountId) ?? accounts[0],
    [accountId, accounts],
  );

  const favoriteServerIds = useMemo(
    () =>
      new Set(
        library.favoriteServers
          .filter((server) => server.placeId === game.placeId)
          .map((server) => server.jobId),
      ),
    [library.favoriteServers, game.placeId],
  );
  const lastServer = selectedAccount
    ? library.lastServers.find(
        (entry) => entry.userId === selectedAccount.userId && entry.placeId === game.placeId,
      )
    : undefined;
  const lastServerOnline = lastServer
    ? servers.find((server) => server.id === lastServer.jobId)
    : undefined;

  async function toggleServerFavorite(server: ServerInfo, name: string) {
    setError(null);
    try {
      onLibraryChange(await bridge.toggleFavoriteServer(game.placeId, server.id, name));
    } catch (caught) {
      setError(describeError(caught, t));
    }
  }

  function join(server: ServerInfo) {
    if (!selectedAccount) {
      return;
    }
    onLaunch({
      userId: selectedAccount.userId,
      target: { kind: "place", placeId: game.placeId, jobId: server.id },
      game: toLibraryGame(game),
    });
    onClose();
  }

  return (
    <Modal
      title={t("games.serversTitle", { name: game.name })}
      size="wide"
      onClose={onClose}
      footer={
        <button type="button" className="btn" onClick={onClose}>
          {t("app.close")}
        </button>
      }
    >
      <div className="flex flex-col gap-3">
        {accounts.length === 0 ? (
          <div className="flex flex-col gap-2">
            <Notice kind="warning">{t("games.noAccountToJoin")}</Notice>
            <div>
              <button
                type="button"
                className="btn btn-primary"
                onClick={() => {
                  onOpenInRoblox(game.placeId);
                  onClose();
                }}
              >
                <IconPlay size={14} />
                {t("games.openInRoblox")}
              </button>
            </div>
          </div>
        ) : (
          <div className="flex flex-wrap items-end gap-3">
            <div className="field min-w-[200px]">
              <label className="field-label" htmlFor={selectId}>
                {t("games.launchAs")}
              </label>
              <select
                id={selectId}
                className="select"
                value={selectedAccount ? String(selectedAccount.userId) : ""}
                onChange={(event) => setAccountId(event.target.value)}
              >
                {accounts.map((account) => (
                  <option key={account.userId} value={String(account.userId)}>
                    {account.alias.trim() || account.username} (@{account.username})
                  </option>
                ))}
              </select>
            </div>
          </div>
        )}

        {selectedAccount && lastServerOnline ? (
          <div className="flex flex-wrap items-center gap-2">
            <span className="text-xs text-muted">
              {t("games.lastServer", {
                name: lastServerOnline.name?.trim() || shortId(lastServerOnline.id, 8),
              })}
            </span>
            <button
              type="button"
              className="btn btn-sm"
              onClick={() => join(lastServerOnline)}
            >
              <IconPlay size={13} />
              {t("games.playAgainServer")}
            </button>
          </div>
        ) : null}

        {error ? <Notice kind="error">{error}</Notice> : null}

        {loading ? (
          <div className="flex justify-center py-8">
            <Spinner label={t("games.serversLoading")} />
          </div>
        ) : servers.length === 0 ? (
          <EmptyState icon={<IconServer size={20} />} title={t("games.serversEmpty")} />
        ) : (
          <ul className="server-list">
            {servers.map((server) => {
              const name =
                server.name?.trim() || t("games.serverName", { id: shortId(server.id, 8) });
              const details = [
                t("games.serverPlayers", {
                  playing: formatNumber(server.playing, lang),
                  max: formatNumber(server.maxPlayers, lang),
                }),
                server.fps === null
                  ? null
                  : t("games.serverFps", { fps: formatDecimal(server.fps, lang) }),
                server.ping === null
                  ? null
                  : t("games.serverPing", { ping: formatNumber(server.ping, lang) }),
              ].filter(Boolean);
              return (
                <li key={server.id} className="server-row">
                  <GameThumb name={name} icon={icon} />
                  <div className="server-info">
                    <div className="server-name">{name}</div>
                    <div className="server-meta">{details.join(" · ")}</div>
                  </div>
                  <button
                    type="button"
                    className="btn btn-sm"
                    aria-pressed={favoriteServerIds.has(server.id)}
                    onClick={() => void toggleServerFavorite(server, name)}
                    aria-label={`${favoriteServerIds.has(server.id) ? t("games.removeFavoriteServer") : t("games.favoriteServer")} ${name}`}
                  >
                    <IconStar size={14} filled={favoriteServerIds.has(server.id)} />
                  </button>
                  <button
                    type="button"
                    className="btn btn-sm btn-primary"
                    onClick={() => join(server)}
                    disabled={!selectedAccount}
                    aria-label={`${t("games.join")} ${name}`}
                  >
                    {t("games.join")}
                  </button>
                </li>
              );
            })}
          </ul>
        )}

        {!loading && cursor ? (
          <div className="flex justify-center">
            <button type="button" className="btn" onClick={() => void loadMore()} disabled={loadingMore}>
              {loadingMore ? <Spinner /> : null}
              {t("games.loadMore")}
            </button>
          </div>
        ) : null}
      </div>
    </Modal>
  );
}

export function GamesView({
  accounts,
  library,
  onLibraryChange,
  onNotify,
  onPlayGame,
  onOpenInRoblox,
  onLaunch,
}: GamesViewProps) {
  const { t, lang } = useT();
  const [query, setQuery] = useState("");
  const [results, setResults] = useState<GameSummary[]>([]);
  const [searching, setSearching] = useState(true);
  const [hasLoaded, setHasLoaded] = useState(false);
  const [searchError, setSearchError] = useState<string | null>(null);
  const [favoriteBusy, setFavoriteBusy] = useState<string | null>(null);
  const [serversGame, setServersGame] = useState<GameSummary | null>(null);
  const requestId = useRef(0);
  const icons = useGameIcons([
    ...results.map((game) => game.universeId),
    ...library.favorites.map((game) => game.universeId),
    ...library.recent.map((game) => game.universeId),
  ]);

  const fetchGames = useCallback(
    (searchQuery: string) => {
      const id = ++requestId.current;
      bridge
        .searchGames(searchQuery)
        .then((games) => {
          if (requestId.current === id) {
            setResults(games);
            setSearchError(null);
          }
        })
        .catch((caught: unknown) => {
          if (requestId.current === id) {
            setSearchError(describeError(caught, t));
          }
        })
        .finally(() => {
          if (requestId.current === id) {
            setSearching(false);
            setHasLoaded(true);
          }
        });
    },
    [t],
  );

  useEffect(() => {
    fetchGames("");
    return () => {
      requestId.current += 1;
    };
  }, [fetchGames]);

  function runSearch(searchQuery: string) {
    setSearching(true);
    setSearchError(null);
    fetchGames(searchQuery);
  }

  function handleSearch(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    runSearch(query.trim());
  }

  function isFavorite(game: LibraryGame): boolean {
    return library.favorites.some((favorite) => sameGame(favorite, game));
  }

  async function toggleFavorite(game: LibraryGame) {
    const key = `${game.universeId}:${game.placeId}`;
    setFavoriteBusy(key);
    try {
      await bridge.toggleFavorite(game);
      const data = await bridge.getLibrary();
      onLibraryChange(data);
      onNotify("success", t("games.favoriteUpdated"));
    } catch (caught) {
      onNotify("error", describeError(caught, t));
    } finally {
      setFavoriteBusy(null);
    }
  }

  async function clearRecent() {
    try {
      await bridge.clearRecent();
      const data = await bridge.getLibrary();
      onLibraryChange(data);
    } catch (caught) {
      onNotify("error", describeError(caught, t));
    }
  }

  return (
    <div className="flex flex-col gap-4">
      <form className="toolbar" role="search" onSubmit={handleSearch}>
        <div className="search-box">
          <IconSearch size={16} />
          <input
            className="input"
            value={query}
            onChange={(event) => setQuery(event.target.value)}
            placeholder={t("games.searchPlaceholder")}
            aria-label={t("games.searchPlaceholder")}
          />
        </div>
        <button type="submit" className="btn btn-primary" disabled={searching}>
          {searching ? <Spinner /> : <IconSearch size={15} />}
          {t("app.search")}
        </button>
        <button
          type="button"
          className="btn"
          disabled={searching}
          onClick={() => {
            setQuery("");
            runSearch("");
          }}
        >
          {t("games.explore")}
        </button>
      </form>

      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <section className="panel" aria-labelledby="games-favorites-heading">
          <div className="panel-header">
            <h2 id="games-favorites-heading" className="panel-title">
              {t("games.favorites")}
            </h2>
          </div>
          {library.favorites.length === 0 ? (
            <p className="px-4 py-5 text-sm text-muted">{t("games.noFavorites")}</p>
          ) : (
            <ul>
              {library.favorites.map((game) => (
                <LibraryGameRow
                  key={`${game.universeId}:${game.placeId}`}
                  game={game}
                  icon={icons[game.universeId]}
                  favorite
                  favoriteBusy={favoriteBusy === `${game.universeId}:${game.placeId}`}
                  onToggleFavorite={() => void toggleFavorite(game)}
                  onPlay={() => onPlayGame(game)}
                  playLabel={`${t("games.play")} ${game.name}`}
                  favoriteLabel={`${t("games.removeFavorite")} ${game.name}`}
                />
              ))}
            </ul>
          )}
        </section>

        <section className="panel" aria-labelledby="games-recent-heading">
          <div className="panel-header">
            <h2 id="games-recent-heading" className="panel-title">
              {t("games.recent")}
            </h2>
            {library.recent.length > 0 ? (
              <button type="button" className="btn btn-sm btn-ghost" onClick={() => void clearRecent()}>
                {t("games.clearRecent")}
              </button>
            ) : null}
          </div>
          {library.recent.length === 0 ? (
            <p className="px-4 py-5 text-sm text-muted">{t("games.noRecent")}</p>
          ) : (
            <ul>
              {library.recent.map((game) => (
                <LibraryGameRow
                  key={`${game.universeId}:${game.placeId}`}
                  game={game}
                  icon={icons[game.universeId]}
                  favorite={isFavorite(game)}
                  favoriteBusy={favoriteBusy === `${game.universeId}:${game.placeId}`}
                  onToggleFavorite={() => void toggleFavorite(game)}
                  onPlay={() => onPlayGame(game)}
                  playLabel={`${t("games.play")} ${game.name}`}
                  favoriteLabel={`${isFavorite(game) ? t("games.removeFavorite") : t("games.addFavorite")} ${game.name}`}
                />
              ))}
            </ul>
          )}
        </section>
      </div>

      <section className="panel" aria-labelledby="games-results-heading">
        <div className="panel-header">
          <h2 id="games-results-heading" className="panel-title">
            {t("games.results")}
          </h2>
          {searching ? <Spinner label={t("games.searching")} /> : null}
        </div>
        {searchError ? (
          <div className="p-4">
            <Notice kind="error">{searchError}</Notice>
          </div>
        ) : null}
        {!searching && hasLoaded && results.length === 0 && !searchError ? (
          <EmptyState title={t("games.empty")} />
        ) : results.length > 0 ? (
          <ul>
            {results.map((game) => {
              const libraryGame = toLibraryGame(game);
              const favorite = isFavorite(libraryGame);
              const key = `${game.universeId}:${game.placeId}`;
              return (
                <li key={key} className="game-row">
                  <GameThumb name={game.name} icon={icons[game.universeId]} />
                  <div className="min-w-0 flex-1">
                    <div className="truncate text-sm font-medium">{game.name}</div>
                    <div className="mt-0.5 flex flex-wrap items-center gap-x-2 gap-y-0.5 text-xs text-muted">
                      <span>{t("games.players", { count: formatNumber(game.playerCount, lang) })}</span>
                      <span aria-hidden="true">·</span>
                      <span>
                        {game.likePercentage === null
                          ? t("games.noRating")
                          : t("games.rating", { percent: game.likePercentage })}
                      </span>
                    </div>
                  </div>
                  <div className="flex flex-wrap items-center justify-end gap-1.5">
                    <button
                      type="button"
                      className="chip-button"
                      aria-pressed={favorite}
                      aria-label={`${favorite ? t("games.removeFavorite") : t("games.addFavorite")} ${game.name}`}
                      disabled={favoriteBusy === key}
                      onClick={() => void toggleFavorite(libraryGame)}
                    >
                      <IconStar size={14} filled={favorite} />
                    </button>
                    <button
                      type="button"
                      className="btn btn-sm"
                      disabled={game.placeId <= 0}
                      onClick={() => setServersGame(game)}
                    >
                      <IconServer size={14} />
                      {t("games.servers")}
                    </button>
                    <button
                      type="button"
                      className="btn btn-sm btn-primary"
                      disabled={game.placeId <= 0}
                      onClick={() => onPlayGame(libraryGame)}
                      aria-label={`${t("games.play")} ${game.name}`}
                    >
                      <IconPlay size={13} />
                      {t("games.play")}
                    </button>
                  </div>
                </li>
              );
            })}
          </ul>
        ) : null}
      </section>

      {serversGame ? (
        <ServersModal
          game={serversGame}
          icon={icons[serversGame.universeId]}
          accounts={accounts}
          library={library}
          onLibraryChange={onLibraryChange}
          onClose={() => setServersGame(null)}
          onLaunch={onLaunch}
          onOpenInRoblox={onOpenInRoblox}
        />
      ) : null}
    </div>
  );
}

interface LibraryGameRowProps {
  game: LibraryGame;
  icon?: string;
  favorite: boolean;
  favoriteBusy: boolean;
  playLabel: string;
  favoriteLabel: string;
  onToggleFavorite: () => void;
  onPlay: () => void;
}

function LibraryGameRow({
  game,
  icon,
  favorite,
  favoriteBusy,
  playLabel,
  favoriteLabel,
  onToggleFavorite,
  onPlay,
}: LibraryGameRowProps) {
  const { t } = useT();
  return (
    <li className="game-row">
      <GameThumb name={game.name} icon={icon} />
      <span className="min-w-0 flex-1 truncate text-sm font-medium">{game.name}</span>
      <button
        type="button"
        className="chip-button"
        aria-pressed={favorite}
        aria-label={favoriteLabel}
        disabled={favoriteBusy}
        onClick={onToggleFavorite}
      >
        <IconStar size={14} filled={favorite} />
      </button>
      <button type="button" className="btn btn-sm" onClick={onPlay} aria-label={playLabel}>
        <IconPlay size={13} />
        {t("games.play")}
      </button>
    </li>
  );
}
