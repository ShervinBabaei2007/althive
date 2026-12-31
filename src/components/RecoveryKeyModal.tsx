import { useState, type FormEvent } from "react";

import { bridge } from "../bridge";
import { describeError, useT } from "../i18n";
import { Modal, Notice, Spinner } from "./ui";

interface RecoveryKeyModalProps {
  code: string;
  /** Shown automatically right after a vault is created. */
  onboarding?: boolean;
  /** Overrides the title, for example when exporting a backup. */
  title?: string;
  onClose: () => void;
}

/** Shows a one-time offline recovery code with copy, print, and save confirmation. */
export function RecoveryKeyModal({
  code,
  onboarding = false,
  title,
  onClose,
}: RecoveryKeyModalProps) {
  const { t } = useT();
  const [copied, setCopied] = useState(false);
  const [copyFailed, setCopyFailed] = useState(false);
  const [confirmed, setConfirmed] = useState(false);

  async function copyCode() {
    try {
      await navigator.clipboard.writeText(code);
      setCopied(true);
      setCopyFailed(false);
    } catch {
      setCopyFailed(true);
    }
  }

  return (
    <Modal
      title={title ?? t("recoveryKey.modalTitle")}
      onClose={onClose}
      footer={
        <>
          {onboarding ? (
            <button type="button" className="btn" onClick={onClose}>
              {t("recoveryKey.skip")}
            </button>
          ) : null}
          <button type="button" className="btn btn-primary" disabled={!confirmed} onClick={onClose}>
            {t("recoveryKey.done")}
          </button>
        </>
      }
    >
      <div className="flex flex-col gap-4">
        <Notice kind="warning">{t("recoveryKey.warning")}</Notice>
        <p className="text-xs text-muted">
          {onboarding ? t("recoveryKey.onboardingHint") : t("recoveryKey.hint")}
        </p>
        <div className="recovery-code-box">
          <code className="recovery-code" aria-label={t("recoveryKey.codeLabel")}>
            {code}
          </code>
        </div>
        <div className="recovery-print-sheet" aria-hidden="true">
          <h1>AltHive</h1>
          <p>{t("recoveryKey.warning")}</p>
          <pre>{code}</pre>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <button type="button" className="btn" onClick={() => void copyCode()}>
            {copied ? t("recoveryKey.copied") : t("recoveryKey.copy")}
          </button>
          <button type="button" className="btn" onClick={() => window.print()}>
            {t("recoveryKey.print")}
          </button>
          {copied ? (
            <span className="text-xs text-success" role="status">
              {t("recoveryKey.copiedHint")}
            </span>
          ) : null}
          {copyFailed ? (
            <span className="text-xs text-warning" role="alert">
              {t("recoveryKey.copyFailed")}
            </span>
          ) : null}
        </div>
        <label className="checkbox-row">
          <input
            type="checkbox"
            checked={confirmed}
            onChange={(event) => setConfirmed(event.target.checked)}
          />
          <span className="text-sm font-medium">{t("recoveryKey.confirm")}</span>
        </label>
      </div>
    </Modal>
  );
}

interface RecoveryKeySetupModalProps {
  onClose: () => void;
  onCreated: (code: string) => void;
}

/** Asks for the current passphrase before making a new recovery code. */
export function RecoveryKeySetupModal({ onClose, onCreated }: RecoveryKeySetupModalProps) {
  const { t } = useT();
  const [current, setCurrent] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setError(null);
    if (!current) {
      setError(t("lock.passwordRequired"));
      return;
    }
    setBusy(true);
    try {
      const code = await bridge.regenerateRecoveryCode(current);
      onCreated(code);
    } catch (caught) {
      setError(describeError(caught, t));
    } finally {
      setBusy(false);
    }
  }

  return (
    <Modal
      title={t("recoveryKey.setupTitle")}
      onClose={busy ? () => undefined : onClose}
      footer={
        <>
          <button type="button" className="btn" onClick={onClose} disabled={busy}>
            {t("app.cancel")}
          </button>
          <button
            type="submit"
            form="recovery-key-form"
            className="btn btn-primary"
            disabled={busy}
          >
            {busy ? <Spinner /> : null}
            {t("recoveryKey.setupSubmit")}
          </button>
        </>
      }
    >
      <form id="recovery-key-form" className="flex flex-col gap-4" onSubmit={handleSubmit} noValidate>
        {error ? <Notice kind="error">{error}</Notice> : null}
        <p className="text-xs text-muted">{t("recoveryKey.setupHint")}</p>
        <div className="field">
          <label className="field-label" htmlFor="recovery-current-password">
            {t("security.currentPassword")}
          </label>
          <input
            id="recovery-current-password"
            className="input"
            type="password"
            value={current}
            onChange={(event) => {
              setCurrent(event.target.value);
              if (error) {
                setError(null);
              }
            }}
            autoComplete="current-password"
            autoFocus
          />
        </div>
      </form>
    </Modal>
  );
}
