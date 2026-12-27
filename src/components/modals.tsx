import { useDeferredValue, useId, useMemo, useState, type FormEvent } from "react";

import { bridge } from "../bridge";
import { displayNameOf, initialsOf } from "../format";
import { describeError, useT } from "../i18n";
import type {
  AccountSummary,
  GameLibraryData,
  LaunchRequest,
  LibraryGame,
  SavedPlace,
} from "../types";
import { IconSearch, IconX } from "./icons";
import { Modal, Notice, Spinner } from "./ui";

interface AccountFormModalProps {
  mode: "add" | "edit";
  account?: AccountSummary;
  existingGroups: string[];
  onClose: () => void;
  onSaved: (account: AccountSummary, mode: "add" | "edit") => void;
}

export function AccountFormModal({
  mode,
  account,
  existingGroups,
  onClose,
  onSaved,
}: AccountFormModalProps) {
  const { t } = useT();
  const groupListId = useId();
  const [token, setToken] = useState("");
  const [alias, setAlias] = useState(account?.alias ?? "");
  const [group, setGroup] = useState(account?.group ?? "");
  const [description, setDescription] = useState(account?.description ?? "");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [fieldError, setFieldError] = useState<string | null>(null);

  async function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (mode === "add" && !token.trim()) {
      setFieldError(t("accounts.tokenRequired"));
      return;
    }
    setFieldError(null);
    setError(null);
    setBusy(true);
    try {
      let saved: AccountSummary;
      if (mode === "add") {
        saved = await bridge.addAccount({ securityToken: token.trim(), alias, group, description });
      } else if (account) {
        saved = await bridge.updateAccount(account.userId, { alias, group, description });
      } else {
        throw new Error("Missing account");
      }
      onSaved(saved, mode);
      onClose();
    } catch (caught) {
      setError(describeError(caught, t));
    } finally {
      setBusy(false);
    }
  }

  const title =
    mode === "add"
      ? t("accounts.addTitle")
      : t("accounts.editTitle", { name: account ? displayNameOf(account) : "" });

  return (
    <Modal
      title={title}
      onClose={busy ? () => undefined : onClose}
      footer={
        <>
          <button type="button" className="btn" onClick={onClose} disabled={busy}>
            {t("app.cancel")}
          </button>
          <button type="submit" form="account-form" className="btn btn-primary" disabled={busy}>
            {busy ? <Spinner /> : null}
            {busy
              ? mode === "add"
                ? t("accounts.addWorking")
                : t("settings.working")
              : mode === "add"
                ? t("accounts.addSubmit")
                : t("app.save")}
          </button>
        </>
      }
    >
      <form id="account-form" className="flex flex-col gap-4" onSubmit={handleSubmit}>
        {error ? <Notice kind="error">{error}</Notice> : null}
        {mode === "add" ? (
          <div className="field">
            <label className="field-label" htmlFor="account-token">
              {t("accounts.token")}
            </label>
            <textarea
              id="account-token"
              className="textarea font-mono"
              value={token}
              onChange={(event) => {
                setToken(event.target.value);
                if (fieldError) {
                  setFieldError(null);
                }
              }}
              placeholder={t("accounts.tokenPlaceholder")}
              autoComplete="off"
              spellCheck={false}
              aria-invalid={fieldError ? true : undefined}
              aria-describedby="account-token-hint"
              autoFocus
              required={mode === "add"}
            />
            {fieldError ? (
              <p className="field-error" role="alert">
                {fieldError}
              </p>
            ) : null}
            <p id="account-token-hint" className="field-hint">
              {t("accounts.tokenHint")}
            </p>
          </div>
        ) : null}

        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
          <div className="field">
            <label className="field-label" htmlFor="account-alias">
              {t("accounts.alias")}
            </label>
            <input
              id="account-alias"
              className="input"
              value={alias}
              onChange={(event) => setAlias(event.target.value)}
              placeholder={t("accounts.aliasPlaceholder")}
              maxLength={120}
              autoComplete="off"
            />
          </div>
          <div className="field">
            <label className="field-label" htmlFor="account-group">
              {t("accounts.group")}
            </label>
            <input
              id="account-group"
              className="input"
              value={group}
              onChange={(event) => setGroup(event.target.value)}
              placeholder={t("accounts.groupPlaceholder")}
              list={groupListId}
              maxLength={60}
              autoComplete="off"
            />
            <datalist id={groupListId}>
              {existingGroups.map((name) => (
                <option key={name} value={name} />
              ))}
            </datalist>
          </div>
        </div>

        <div className="field">
          <label className="field-label" htmlFor="account-description">
            {t("accounts.description")}
          </label>
          <textarea
            id="account-description"
            className="textarea"
            value={description}
            onChange={(event) => setDescription(event.target.value)}
            placeholder={t("accounts.descriptionPlaceholder")}
            maxLength={500}
          />
        </div>
      </form>
    </Modal>
  );
}

interface LaunchTargetModalProps {
  account: AccountSummary;
  library: GameLibraryData;
  onClose: () => void;
  onLibraryChange: (library: GameLibraryData) => void;
  onLaunch: (request: LaunchRequest) => void;
}

function gameKey(game: LibraryGame): string {
  return `${game.universeId}:${game.placeId}:${game.name}`;
}

export function LaunchTargetModal({
  account,
  library,
  onClose,
  onLibraryChange,
  onLaunch,
}: LaunchTargetModalProps) {
  const { t } = useT();
  const formId = useId();
  const [mode, setMode] = useState<"place" | "private">("place");
  const [placeId, setPlaceId] = useState("");
  const [jobId, setJobId] = useState("");
  const [link, setLink] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const savedGames = useMemo(() => {
    const seen = new Set<string>();
    const combined = [...library.favorites, ...library.recent];
    return combined.filter((game) => {
      const key = game.universeId > 0 ? `u:${game.universeId}` : `p:${game.placeId}`;
      if (seen.has(key)) {
        return false;
      }
      seen.add(key);
      return true;
    });
  }, [library]);

  const matchedSavedGame = useMemo(
    () => savedGames.find((game) => String(game.placeId) === placeId.trim()),
    [savedGames, placeId],
  );

  function rememberPlace(id: number) {
    bridge
      .savePlace(id)
      .then(onLibraryChange)
      .catch(() => undefined);
  }

  async function removeSaved(place: SavedPlace) {
    try {
      onLibraryChange(await bridge.removeSavedPlace(place.placeId));
    } catch (caught) {
      setError(describeError(caught, t));
    }
  }

  function joinSaved(place: SavedPlace) {
    onLaunch({
      userId: account.userId,
      target: { kind: "place", placeId: place.placeId, jobId: null },
      game: { universeId: 0, placeId: place.placeId, name: place.name },
    });
    onClose();
  }

  async function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setError(null);

    if (mode === "place") {
      const trimmed = placeId.trim();
      if (!/^\d+$/.test(trimmed)) {
        setError(t("accounts.invalidPlace"));
        return;
      }
      const parsed = Number(trimmed);
      if (!Number.isSafeInteger(parsed) || parsed <= 0) {
        setError(t("accounts.invalidPlace"));
        return;
      }
      const job = jobId.trim();
      const matched = savedGames.find((game) => game.placeId === parsed);
      onLaunch({
        userId: account.userId,
        target: { kind: "place", placeId: parsed, jobId: job ? job : null },
        game: matched,
      });
      rememberPlace(parsed);
      onClose();
      return;
    }

    if (!link.trim()) {
      setError(t("accounts.privateLinkRequired"));
      return;
    }
    setBusy(true);
    let launched = false;
    try {
      const target = await bridge.resolvePrivateLink(account.userId, link.trim());
      onLaunch({
        userId: account.userId,
        target: { kind: "private", placeId: target.placeId, linkCode: target.linkCode },
        label: t("accounts.privateServerLabel"),
      });
      launched = true;
      onClose();
    } catch (caught) {
      setError(describeError(caught, t));
    } finally {
      if (!launched) {
        setBusy(false);
      }
    }
  }

  return (
    <Modal
      title={t("accounts.launchTitle", { name: displayNameOf(account) })}
      onClose={busy ? () => undefined : onClose}
      footer={
        <>
          <button type="button" className="btn" onClick={onClose} disabled={busy}>
            {t("app.cancel")}
          </button>
          <button type="submit" form={formId} className="btn btn-primary" disabled={busy}>
            {busy ? <Spinner /> : null}
            {busy ? t("accounts.launchWorking") : t("accounts.launchSubmit")}
          </button>
        </>
      }
    >
      <form id={formId} className="flex flex-col gap-4" onSubmit={handleSubmit}>
        {error ? <Notice kind="error">{error}</Notice> : null}

        <fieldset className="flex flex-col gap-1.5">
          <legend className="field-label mb-1">{t("accounts.launchMode")}</legend>
          <div className="grid grid-cols-2 gap-2">
            <label className="choice-row">
              <input
                type="radio"
                name="launch-mode"
                checked={mode === "place"}
                onChange={() => {
                  setMode("place");
                  setError(null);
                }}
              />
              <span>{t("accounts.launchModePlace")}</span>
            </label>
            <label className="choice-row">
              <input
                type="radio"
                name="launch-mode"
                checked={mode === "private"}
                onChange={() => {
                  setMode("private");
                  setError(null);
                }}
              />
              <span>{t("accounts.launchModePrivate")}</span>
            </label>
          </div>
        </fieldset>

        {mode === "place" ? (
          <>
            {library.savedPlaces.length > 0 ? (
              <div className="field">
                <span className="field-label">{t("accounts.savedPlaces")}</span>
                <ul className="grid max-h-52 grid-cols-1 gap-1.5 overflow-y-auto sm:grid-cols-2">
                  {library.savedPlaces.map((place) => (
                    <li
                      key={place.placeId}
                      className="flex items-center gap-1.5 rounded-lg border border-line px-2 py-1.5"
                    >
                      <button
                        type="button"
                        className="flex min-w-0 flex-1 items-center gap-2 text-left"
                        onClick={() => {
                          setPlaceId(String(place.placeId));
                          setError(null);
                        }}
                        aria-label={t("accounts.savedPlaceUse", { name: place.name })}
                      >
                        {place.icon ? (
                          <img
                            src={place.icon}
                            alt=""
                            className="h-8 w-8 shrink-0 rounded object-cover"
                          />
                        ) : (
                          <span className="game-thumb h-8 w-8 text-xs" aria-hidden="true">
                            {place.name.slice(0, 1) || "?"}
                          </span>
                        )}
                        <span className="min-w-0 flex-1">
                          <span className="block truncate text-sm font-medium">
                            {place.name}
                          </span>
                          <span className="block truncate text-xs text-muted">
                            {place.placeId}
                          </span>
                        </span>
                      </button>
                      <button
                        type="button"
                        className="btn btn-sm btn-primary"
                        onClick={() => joinSaved(place)}
                        aria-label={t("accounts.savedPlaceJoin", { name: place.name })}
                      >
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
              </div>
            ) : null}
            {savedGames.length > 0 ? (
              <div className="field">
                <label className="field-label" htmlFor="launch-saved-game">
                  {t("accounts.launchSavedGame")}
                </label>
                <select
                  id="launch-saved-game"
                  className="select"
                  value={matchedSavedGame ? gameKey(matchedSavedGame) : ""}
                  onChange={(event) => {
                    const next = savedGames.find((game) => gameKey(game) === event.target.value);
                    setPlaceId(next ? String(next.placeId) : "");
                  }}
                >
                  <option value="">{t("accounts.launchSavedGameNone")}</option>
                  {savedGames.map((game) => (
                    <option key={gameKey(game)} value={gameKey(game)}>
                      {game.name}
                    </option>
                  ))}
                </select>
              </div>
            ) : null}
            <div className="field">
              <label className="field-label" htmlFor="launch-place-id">
                {t("accounts.launchPlace")}
              </label>
              <input
                id="launch-place-id"
                className="input"
                inputMode="numeric"
                value={placeId}
                onChange={(event) => setPlaceId(event.target.value)}
                placeholder={t("accounts.launchPlacePlaceholder")}
                autoComplete="off"
                autoFocus
              />
            </div>
            <details className="more-panel">
              <summary>{t("accounts.advanced")}</summary>
              <div className="more-panel-body">
                <div className="field">
                  <label className="field-label" htmlFor="launch-job-id">
                    {t("accounts.launchJob")}
                  </label>
                  <input
                    id="launch-job-id"
                    className="input font-mono"
                    value={jobId}
                    onChange={(event) => setJobId(event.target.value)}
                    placeholder={t("accounts.launchJobPlaceholder")}
                    autoComplete="off"
                    spellCheck={false}
                  />
                </div>
              </div>
            </details>
          </>
        ) : (
          <div className="field">
            <label className="field-label" htmlFor="launch-private-link">
              {t("accounts.launchPrivate")}
            </label>
            <textarea
              id="launch-private-link"
              className="textarea font-mono"
              value={link}
              onChange={(event) => setLink(event.target.value)}
              placeholder={t("accounts.launchPrivatePlaceholder")}
              autoComplete="off"
              spellCheck={false}
              autoFocus
            />
          </div>
        )}
      </form>
    </Modal>
  );
}

interface AccountPickerModalProps {
  title: string;
  accounts: AccountSummary[];
  onClose: () => void;
  onSelect: (account: AccountSummary) => void;
}

export function AccountPickerModal({ title, accounts, onClose, onSelect }: AccountPickerModalProps) {
  const { t } = useT();
  const [query, setQuery] = useState("");
  const deferredQuery = useDeferredValue(query);

  const filtered = useMemo(() => {
    const needle = deferredQuery.trim().toLowerCase();
    if (!needle) {
      return accounts;
    }
    return accounts.filter((account) =>
      [account.alias, account.username, account.displayName, account.group]
        .join(" ")
        .toLowerCase()
        .includes(needle),
    );
  }, [accounts, deferredQuery]);

  return (
    <Modal
      title={title}
      onClose={onClose}
      footer={
        <button type="button" className="btn" onClick={onClose}>
          {t("app.cancel")}
        </button>
      }
    >
      <div className="flex flex-col gap-3">
        <div className="search-box">
          <IconSearch size={16} />
          <input
            className="input"
            value={query}
            onChange={(event) => setQuery(event.target.value)}
            placeholder={t("accounts.chooseAccountSearch")}
            aria-label={t("accounts.chooseAccountSearch")}
            autoFocus
          />
        </div>
        {accounts.length === 0 ? (
          <Notice kind="warning">{t("accounts.chooseAccountEmpty")}</Notice>
        ) : filtered.length === 0 ? (
          <p className="py-4 text-center text-sm text-muted">{t("accounts.empty")}</p>
        ) : (
          <ul className="flex max-h-80 flex-col gap-1 overflow-y-auto">
            {filtered.map((account) => (
              <li key={account.userId}>
                <button
                  type="button"
                  className="flex w-full items-center gap-3 rounded-lg border border-transparent px-2 py-2 text-left hover:border-line hover:bg-surface-2"
                  onClick={() => onSelect(account)}
                >
                  <span className="avatar">{initialsOf(account)}</span>
                  <span className="min-w-0 flex-1">
                    <span className="block truncate text-sm font-medium text-ink">
                      {displayNameOf(account)}
                    </span>
                    <span className="block truncate text-xs text-muted">
                      @{account.username}
                      {account.group ? ` · ${account.group}` : ""}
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
    </Modal>
  );
}
