import { useId, useState, type FormEvent } from "react";

import { bridge } from "../bridge";
import { displayNameOf } from "../format";
import { describeError, useT } from "../i18n";
import type { AccountSummary } from "../types";
import { Modal, Notice, Spinner } from "./ui";

type AddStep = "choice" | "key" | "done";

interface AccountFormModalProps {
  mode: "add" | "edit";
  account?: AccountSummary;
  existingGroups: string[];
  simpleMode: boolean;
  onClose: () => void;
  onSaved: (account: AccountSummary, mode: "add" | "edit") => void;
  /** No-login path chosen from the add helper. */
  onOpenInRoblox: () => void;
}

/** The four-step walkthrough shown while an account key is being entered. */
function KeyStepsPanel() {
  const { t } = useT();
  return (
    <div className="flex flex-col gap-2">
      <ol className="list-decimal space-y-1 pl-5 text-xs leading-relaxed text-muted">
        <li>{t("accounts.helperStep1")}</li>
        <li>{t("accounts.helperStep2")}</li>
        <li>{t("accounts.helperStep3")}</li>
        <li>{t("accounts.helperStep4")}</li>
      </ol>
      <details className="more-panel">
        <summary>{t("accounts.helperWhy")}</summary>
        <div className="more-panel-body text-xs leading-relaxed text-muted">
          {t("accounts.helperWhyBody")}
        </div>
      </details>
      <details className="more-panel">
        <summary>{t("accounts.helperAskGrownUp")}</summary>
        <div className="more-panel-body text-xs leading-relaxed text-muted">
          {t("accounts.helperAskGrownUpBody")}
        </div>
      </details>
      <p className="text-xs text-faint">{t("accounts.robloxCallsIt")}</p>
    </div>
  );
}

export function AccountFormModal({
  mode,
  account,
  existingGroups,
  simpleMode,
  onClose,
  onSaved,
  onOpenInRoblox,
}: AccountFormModalProps) {
  const { t } = useT();
  const groupListId = useId();
  const [step, setStep] = useState<AddStep>(mode === "add" ? "choice" : "key");
  const [token, setToken] = useState("");
  const [alias, setAlias] = useState(account?.alias ?? "");
  const [group, setGroup] = useState(account?.group ?? "");
  const [description, setDescription] = useState(account?.description ?? "");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [fieldError, setFieldError] = useState<string | null>(null);
  const [clipboardCleared, setClipboardCleared] = useState(false);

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
        saved = await bridge.addAccount({
          securityToken: token.trim(),
          alias,
          group,
          description,
        });
        onSaved(saved, "add");
        setStep("done");
      } else if (account) {
        saved = await bridge.updateAccount(account.userId, { alias, group, description });
        onSaved(saved, "edit");
        onClose();
      } else {
        throw new Error("Missing account");
      }
    } catch (caught) {
      setError(describeError(caught, t));
    } finally {
      setBusy(false);
    }
  }

  async function clearClipboard() {
    try {
      await navigator.clipboard.writeText("");
      setClipboardCleared(true);
    } catch {
      setClipboardCleared(false);
    }
  }

  const title =
    mode === "add"
      ? t("accounts.addTitle")
      : t("accounts.editTitle", { name: account ? displayNameOf(account) : "" });

  if (mode === "add" && step === "choice") {
    return (
      <Modal title={title} onClose={onClose}>
        <div className="flex flex-col gap-3">
          <button
            type="button"
            className="choice-card"
            onClick={() => {
              onOpenInRoblox();
              onClose();
            }}
          >
            <span className="choice-card-title">{t("accounts.helperOpenTitle")}</span>
            <span className="choice-card-hint">{t("accounts.helperOpenHint")}</span>
          </button>
          <button
            type="button"
            className="choice-card"
            onClick={() => setStep("key")}
          >
            <span className="choice-card-title">{t("accounts.helperKeyTitle")}</span>
            <span className="choice-card-hint">{t("accounts.helperKeyHint")}</span>
          </button>
        </div>
      </Modal>
    );
  }

  if (mode === "add" && step === "done") {
    return (
      <Modal title={t("accounts.addTitle")} onClose={onClose}>
        <div className="flex flex-col gap-4">
          <Notice kind="success">{t("accounts.saved")}</Notice>
          <p className="text-xs text-muted">{t("accounts.clipboardHint")}</p>
          <div className="flex flex-wrap gap-2">
            <button type="button" className="btn" onClick={() => void clearClipboard()}>
              {t("accounts.clearClipboard")}
            </button>
            {clipboardCleared ? (
              <span className="self-center text-xs text-success" role="status">
                {t("accounts.clipboardCleared")}
              </span>
            ) : null}
            <button type="button" className="btn btn-primary ml-auto" onClick={onClose}>
              {t("app.close")}
            </button>
          </div>
        </div>
      </Modal>
    );
  }

  return (
    <Modal
      title={title}
      onClose={busy ? () => undefined : onClose}
      footer={
        mode === "add" ? (
          <>
            <button
              type="button"
              className="btn"
              onClick={() => setStep("choice")}
              disabled={busy}
            >
              {t("play.back")}
            </button>
            <button type="submit" form="account-form" className="btn btn-primary" disabled={busy}>
              {busy ? <Spinner /> : null}
              {busy ? t("accounts.addWorking") : t("accounts.addSubmit")}
            </button>
          </>
        ) : (
          <>
            <button type="button" className="btn" onClick={onClose} disabled={busy}>
              {t("app.cancel")}
            </button>
            <button type="submit" form="account-form" className="btn btn-primary" disabled={busy}>
              {busy ? <Spinner /> : null}
              {busy ? t("settings.working") : t("app.save")}
            </button>
          </>
        )
      }
    >
      <form id="account-form" className="flex flex-col gap-4" onSubmit={handleSubmit} noValidate>
        {error ? <Notice kind="error">{error}</Notice> : null}
        {mode === "add" ? (
          <>
            <KeyStepsPanel />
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
                required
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
          </>
        ) : null}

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

        {!simpleMode ? (
          <details className="more-panel">
            <summary>{t("accounts.advanced")}</summary>
            <div className="more-panel-body flex flex-col gap-4">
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
            </div>
          </details>
        ) : null}
      </form>
    </Modal>
  );
}

interface UpdateKeyModalProps {
  account: AccountSummary;
  onClose: () => void;
  onSaved: (account: AccountSummary) => void;
}

/** Replaces an expired or stale account key; the backend verifies it first. */
export function UpdateKeyModal({ account, onClose, onSaved }: UpdateKeyModalProps) {
  const { t } = useT();
  const [token, setToken] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [fieldError, setFieldError] = useState<string | null>(null);

  async function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!token.trim()) {
      setFieldError(t("accounts.tokenRequired"));
      return;
    }
    setFieldError(null);
    setError(null);
    setBusy(true);
    try {
      const saved = await bridge.updateAccountKey(account.userId, token.trim());
      onSaved(saved);
      onClose();
    } catch (caught) {
      setError(describeError(caught, t));
    } finally {
      setBusy(false);
    }
  }

  return (
    <Modal
      title={t("accounts.keyUpdateTitle", { name: displayNameOf(account) })}
      onClose={busy ? () => undefined : onClose}
      footer={
        <>
          <button type="button" className="btn" onClick={onClose} disabled={busy}>
            {t("app.cancel")}
          </button>
          <button type="submit" form="update-key-form" className="btn btn-primary" disabled={busy}>
            {busy ? <Spinner /> : null}
            {busy ? t("accounts.addWorking") : t("accounts.menuUpdateKey")}
          </button>
        </>
      }
    >
      <form id="update-key-form" className="flex flex-col gap-4" onSubmit={handleSubmit} noValidate>
        {error ? <Notice kind="error">{error}</Notice> : null}
        <p className="text-xs leading-relaxed text-muted">{t("accounts.keyUpdateHint")}</p>

        <div className="field">
          <label className="field-label" htmlFor="update-account-key">
            {t("accounts.token")}
          </label>
          <textarea
            id="update-account-key"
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
            aria-describedby="update-account-key-hint"
            autoFocus
            required
          />
          {fieldError ? (
            <p className="field-error" role="alert">
              {fieldError}
            </p>
          ) : null}
          <p id="update-account-key-hint" className="field-hint">
            {t("accounts.tokenHint")}
          </p>
        </div>

        <KeyStepsPanel />
      </form>
    </Modal>
  );
}