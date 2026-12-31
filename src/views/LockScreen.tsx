import { useEffect, useState, type FormEvent } from "react";

import { bridge } from "../bridge";
import { IconArrowLeft, IconEye, IconEyeOff, IconLock, IconShield } from "../components/icons";
import { Notice, Spinner, StrengthMeter } from "../components/ui";
import { describeError, useT } from "../i18n";
import { checkPassword } from "../passwordPolicy";
import { questionLabelKey } from "../securityQuestions";
import type { AccountSummary, RecoveryStatus } from "../types";

interface LockScreenProps {
  vaultExists: boolean;
  busy: boolean;
  error: string | null;
  /** Wrong passphrase tries that the backend rejected. */
  failedAttempts?: number;
  /** True when the vault file is damaged and the backup copy may help. */
  corrupt?: boolean;
  onSubmit: (password: string) => void;
  onRecoverFromBackup?: (password: string) => void;
  onRecovered: (accounts: AccountSummary[]) => void;
  onSafety: () => void;
}

interface CorruptPanelProps {
  busy: boolean;
  error: string | null;
  onRecover: (password: string) => void;
  onForgot: () => void;
}

/** Shown when the vault file is damaged; never deletes the broken file. */
function CorruptPanel({ busy, error, onRecover, onForgot }: CorruptPanelProps) {
  const { t } = useT();
  const [password, setPassword] = useState("");
  const [folderError, setFolderError] = useState<string | null>(null);

  async function openFolder() {
    setFolderError(null);
    try {
      await bridge.openDataFolder();
    } catch (caught) {
      setFolderError(describeError(caught, t));
    }
  }

  function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!password || busy) {
      return;
    }
    onRecover(password);
  }

  return (
    <div>
      <h1 className="lock-title">{t("recovery.corruptTitle")}</h1>
      <p className="lock-subtitle">{t("recovery.corruptBody")}</p>
      <form className="mt-5 flex flex-col gap-4" onSubmit={handleSubmit} noValidate>
        {error ? <Notice kind="error">{error}</Notice> : null}
        <Notice kind="info">{t("recovery.corruptHint")}</Notice>
        <div className="field">
          <label className="field-label" htmlFor="corrupt-password">
            {t("lock.password")}
          </label>
          <input
            id="corrupt-password"
            className="input"
            type="password"
            value={password}
            onChange={(event) => setPassword(event.target.value)}
            autoComplete="current-password"
            autoFocus
          />
        </div>
        {folderError ? <Notice kind="error">{folderError}</Notice> : null}
        <button type="submit" className="btn btn-primary w-full" disabled={busy || !password}>
          {busy ? <Spinner /> : <IconShield size={16} />}
          {t("recovery.tryBackup")}
        </button>
      </form>
      <div className="mt-3 flex flex-wrap gap-2">
        <button type="button" className="btn btn-sm" onClick={() => void openFolder()}>
          {t("recovery.openFolder")}
        </button>
        <button type="button" className="btn btn-sm" onClick={onForgot}>
          <IconShield size={14} />
          {t("lock.forgot")}
        </button>
      </div>
    </div>
  );
}

const MAX_LOCKOUT_MS = 10_000;

function shuffle<T>(items: T[]): T[] {
  const result = [...items];
  for (let index = result.length - 1; index > 0; index -= 1) {
    const swapIndex = Math.floor(Math.random() * (index + 1));
    [result[index], result[swapIndex]] = [result[swapIndex]!, result[index]!];
  }
  return result;
}

interface RecoveryPanelProps {
  onBack: () => void;
  onRecovered: (accounts: AccountSummary[]) => void;
}

/** Security-question passphrase reset shown from the lock screen. */
function RecoveryPanel({ onBack, onRecovered }: RecoveryPanelProps) {
  const { t } = useT();
  const [status, setStatus] = useState<RecoveryStatus | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [questions, setQuestions] = useState<string[]>([]);
  const [answers, setAnswers] = useState<Record<string, string>>({});
  const [password, setPassword] = useState("");
  const [confirm, setConfirm] = useState("");
  const [visible, setVisible] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [failures, setFailures] = useState(0);
  const [lockout, setLockout] = useState<{ until: number } | null>(null);
  const [mode, setMode] = useState<"questions" | "code">("questions");
  const [recoveryCode, setRecoveryCode] = useState("");

  const questionsAvailable = status?.configured ?? false;
  const codeAvailable = status?.recoveryKeyConfigured ?? false;
  const activeMode: "questions" | "code" =
    mode === "code"
      ? codeAvailable
        ? "code"
        : "questions"
      : questionsAvailable
        ? "questions"
        : "code";

  useEffect(() => {
    let cancelled = false;
    bridge
      .getRecoveryStatus()
      .then((result) => {
        if (cancelled) {
          return;
        }
        setStatus(result);
        // Show the three questions in a random order on every attempt.
        setQuestions(shuffle(result.questionIds));
      })
      .catch((caught) => {
        if (!cancelled) {
          setLoadError(describeError(caught, t));
        }
      });
    return () => {
      cancelled = true;
    };
  }, [t]);

  // Re-render once the lockout expires so the form re-enables.
  useEffect(() => {
    if (lockout === null) {
      return;
    }
    const remaining = Math.max(0, lockout.until - Date.now());
    const timer = window.setTimeout(() => setLockout(null), remaining + 50);
    return () => window.clearTimeout(timer);
  }, [lockout]);

  function newPasswordIssue(): string | null {
    const issue = checkPassword(password);
    if (issue === "empty" || issue === "tooShort" || issue === "whitespace") {
      return t("lock.tooShort");
    }
    if (issue === "tooLong") {
      return t("lock.tooLong");
    }
    if (issue === "tooCommon") {
      return t("lock.tooCommon");
    }
    if (password !== confirm) {
      return t("lock.mismatch");
    }
    return null;
  }

  function recordFailure() {
    const next = failures + 1;
    setFailures(next);
    if (next >= 3) {
      setLockout({ until: Date.now() + Math.min(2_000 * (next - 2), MAX_LOCKOUT_MS) });
    }
  }

  async function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (busy || lockout !== null) {
      return;
    }
    setError(null);
    if (questions.some((id) => !(answers[id] ?? "").trim())) {
      setError(t("lock.recoveryQuestionsRequired"));
      return;
    }
    const passwordIssue = newPasswordIssue();
    if (passwordIssue) {
      setError(passwordIssue);
      return;
    }
    setBusy(true);
    try {
      const accounts = await bridge.resetPassphraseWithAnswers(
        questions.map((questionId) => ({ questionId, answer: answers[questionId] ?? "" })),
        password,
      );
      onRecovered(accounts);
    } catch (caught) {
      setError(describeError(caught, t));
      recordFailure();
    } finally {
      setBusy(false);
    }
  }

  async function handleCodeSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (busy || lockout !== null) {
      return;
    }
    setError(null);
    if (!recoveryCode.trim()) {
      setError(t("recoveryKey.codeRequired"));
      return;
    }
    const passwordIssue = newPasswordIssue();
    if (passwordIssue) {
      setError(passwordIssue);
      return;
    }
    setBusy(true);
    try {
      const accounts = await bridge.resetPassphraseWithRecoveryKey(recoveryCode.trim(), password);
      onRecovered(accounts);
    } catch (caught) {
      setError(describeError(caught, t));
      recordFailure();
    } finally {
      setBusy(false);
    }
  }

  return (
    <div>
      <button type="button" className="btn btn-ghost btn-sm mb-2" onClick={onBack}>
        <IconArrowLeft size={15} />
        {t("lock.recoveryBack")}
      </button>
      <h1 className="lock-title">{t("lock.recoveryTitle")}</h1>
      <p className="lock-subtitle">{t("lock.recoverySubtitle")}</p>

      {loadError ? (
        <div className="mt-4">
          <Notice kind="error">{loadError}</Notice>
        </div>
      ) : null}
      {status === null && !loadError ? (
        <div className="mt-4">
          <Spinner label={t("lock.recoveryLoading")} />
        </div>
      ) : null}
      {status && !questionsAvailable && !codeAvailable ? (
        <div className="mt-4">
          <Notice kind="info">{t("lock.recoveryNotConfigured")}</Notice>
        </div>
      ) : null}

      {status && questionsAvailable && codeAvailable ? (
        <div className="mt-5 flex flex-wrap gap-2" role="group" aria-label={t("lock.recoveryTitle")}>
          <button
            type="button"
            className={`btn btn-sm ${activeMode === "questions" ? "btn-primary" : ""}`}
            aria-pressed={activeMode === "questions"}
            onClick={() => {
              setError(null);
              setMode("questions");
            }}
          >
            {t("recoveryKey.useQuestions")}
          </button>
          <button
            type="button"
            className={`btn btn-sm ${activeMode === "code" ? "btn-primary" : ""}`}
            aria-pressed={activeMode === "code"}
            onClick={() => {
              setError(null);
              setMode("code");
            }}
          >
            {t("recoveryKey.using")}
          </button>
        </div>
      ) : null}

      {activeMode === "questions" && questionsAvailable ? (
        <form className="mt-5 flex flex-col gap-4" onSubmit={handleSubmit} noValidate>
          {error ? <Notice kind="error">{error}</Notice> : null}
          {lockout !== null ? <Notice kind="info">{t("lock.waitMoment")}</Notice> : null}
          {questions.map((id, index) => (
            <div className="field" key={id}>
              <label className="field-label" htmlFor={`recovery-answer-${id}`}>
                {index + 1}. {t(questionLabelKey(id))}
              </label>
              <input
                id={`recovery-answer-${id}`}
                className="input"
                value={answers[id] ?? ""}
                onChange={(event) => {
                  const value = event.target.value;
                  setAnswers((previous) => ({ ...previous, [id]: value }));
                  if (error) {
                    setError(null);
                  }
                }}
                autoComplete="off"
                spellCheck={false}
                disabled={busy || lockout !== null}
              />
            </div>
          ))}

          <div className="field">
            <label className="field-label" htmlFor="recovery-password">
              {t("lock.password")}
            </label>
            <div className="relative">
              <input
                id="recovery-password"
                className="input pr-11"
                type={visible ? "text" : "password"}
                value={password}
                onChange={(event) => {
                  setPassword(event.target.value);
                  if (error) {
                    setError(null);
                  }
                }}
                autoComplete="new-password"
                disabled={busy || lockout !== null}
              />
              <button
                type="button"
                className="btn btn-ghost btn-icon btn-sm absolute right-1 top-1/2 -translate-y-1/2"
                onClick={() => setVisible((value) => !value)}
                aria-label={visible ? t("lock.hidePassword") : t("lock.showPassword")}
                aria-pressed={visible}
              >
                {visible ? <IconEyeOff size={16} /> : <IconEye size={16} />}
              </button>
            </div>
            <StrengthMeter password={password} />
          </div>

          <div className="field">
            <label className="field-label" htmlFor="recovery-password-confirm">
              {t("lock.confirmPassword")}
            </label>
            <input
              id="recovery-password-confirm"
              className="input"
              type={visible ? "text" : "password"}
              value={confirm}
              onChange={(event) => {
                setConfirm(event.target.value);
                if (error) {
                  setError(null);
                }
              }}
              autoComplete="new-password"
              disabled={busy || lockout !== null}
            />
          </div>

          <button
            type="submit"
            className="btn btn-primary w-full"
            disabled={busy || lockout !== null}
          >
            {busy ? <Spinner /> : <IconShield size={16} />}
            {busy ? t("lock.working") : t("lock.recoverySubmit")}
          </button>
        </form>
      ) : null}

      {activeMode === "code" && codeAvailable ? (
        <form className="mt-5 flex flex-col gap-4" onSubmit={handleCodeSubmit} noValidate>
          {error ? <Notice kind="error">{error}</Notice> : null}
          {lockout !== null ? <Notice kind="info">{t("lock.waitMoment")}</Notice> : null}
          <div className="field">
            <label className="field-label" htmlFor="recovery-code-input">
              {t("recoveryKey.codeInput")}
            </label>
            <input
              id="recovery-code-input"
              className="input font-mono"
              value={recoveryCode}
              onChange={(event) => {
                setRecoveryCode(event.target.value);
                if (error) {
                  setError(null);
                }
              }}
              placeholder="XXXX-XXXX-XXXX-XXXX-XXXX-XXXX-XXXX-XXXX"
              autoComplete="off"
              spellCheck={false}
              disabled={busy || lockout !== null}
            />
          </div>

          <div className="field">
            <label className="field-label" htmlFor="recovery-password">
              {t("lock.password")}
            </label>
            <div className="relative">
              <input
                id="recovery-password"
                className="input pr-11"
                type={visible ? "text" : "password"}
                value={password}
                onChange={(event) => {
                  setPassword(event.target.value);
                  if (error) {
                    setError(null);
                  }
                }}
                autoComplete="new-password"
                disabled={busy || lockout !== null}
              />
              <button
                type="button"
                className="btn btn-ghost btn-icon btn-sm absolute right-1 top-1/2 -translate-y-1/2"
                onClick={() => setVisible((value) => !value)}
                aria-label={visible ? t("lock.hidePassword") : t("lock.showPassword")}
                aria-pressed={visible}
              >
                {visible ? <IconEyeOff size={16} /> : <IconEye size={16} />}
              </button>
            </div>
            <StrengthMeter password={password} />
          </div>

          <div className="field">
            <label className="field-label" htmlFor="recovery-password-confirm">
              {t("lock.confirmPassword")}
            </label>
            <input
              id="recovery-password-confirm"
              className="input"
              type={visible ? "text" : "password"}
              value={confirm}
              onChange={(event) => {
                setConfirm(event.target.value);
                if (error) {
                  setError(null);
                }
              }}
              autoComplete="new-password"
              disabled={busy || lockout !== null}
            />
          </div>

          <button
            type="submit"
            className="btn btn-primary w-full"
            disabled={busy || lockout !== null}
          >
            {busy ? <Spinner /> : <IconShield size={16} />}
            {busy ? t("lock.working") : t("lock.recoverySubmit")}
          </button>
        </form>
      ) : null}
    </div>
  );
}

export function LockScreen({
  vaultExists,
  busy,
  error,
  failedAttempts = 0,
  corrupt = false,
  onSubmit,
  onRecoverFromBackup,
  onRecovered,
  onSafety,
}: LockScreenProps) {
  const { t } = useT();
  const [password, setPassword] = useState("");
  const [confirm, setConfirm] = useState("");
  const [visible, setVisible] = useState(false);
  const [localError, setLocalError] = useState<string | null>(null);
  const [attempts, setAttempts] = useState(0);
  const [lockout, setLockout] = useState<{ until: number } | null>(null);
  const [recoveryOpen, setRecoveryOpen] = useState(false);
  const [recoveryDismissedAt, setRecoveryDismissedAt] = useState<number | null>(null);

  const locked = lockout !== null;
  // After three wrong passphrases, move straight to the security questions.
  const autoRecovery =
    vaultExists && failedAttempts >= 3 && failedAttempts !== recoveryDismissedAt;
  const showRecovery = recoveryOpen || autoRecovery;

  // Re-render once the lockout expires so the form re-enables.
  useEffect(() => {
    if (lockout === null) {
      return;
    }
    const remaining = Math.max(0, lockout.until - Date.now());
    const timer = window.setTimeout(() => setLockout(null), remaining + 50);
    return () => window.clearTimeout(timer);
  }, [lockout]);

  function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (locked) {
      return;
    }
    if (!password) {
      setLocalError(t("lock.passwordRequired"));
      return;
    }

    if (vaultExists) {
      // Gentle slowdown after repeated wrong guesses; the real defense is the
      // passphrase plus Argon2id, not this timer.
      const next = attempts + 1;
      setAttempts(next);
      if (next >= 3) {
        setLockout({ until: Date.now() + Math.min(2_000 * (next - 2), MAX_LOCKOUT_MS) });
      }
      setLocalError(null);
      onSubmit(password);
      return;
    }

    const issue = checkPassword(password);
    if (issue === "empty" || issue === "tooShort" || issue === "whitespace") {
      setLocalError(t("lock.tooShort"));
      return;
    }
    if (issue === "tooLong") {
      setLocalError(t("lock.tooLong"));
      return;
    }
    if (issue === "tooCommon") {
      setLocalError(t("lock.tooCommon"));
      return;
    }
    if (password !== confirm) {
      setLocalError(t("lock.mismatch"));
      return;
    }
    setLocalError(null);
    onSubmit(password);
  }

  const submitDisabled = busy || (vaultExists && locked);

  return (
    <div className="lock-screen">
      <div className="lock-card">
        <div className="brand">
          <span className="brand-mark">
            <IconLock size={18} />
          </span>
          <div>
            <div className="brand-name">AltHive</div>
            <div className="brand-tagline">{t("app.tagline")}</div>
          </div>
        </div>

        {corrupt && vaultExists && !recoveryOpen ? (
          <CorruptPanel
            busy={busy}
            error={error}
            onRecover={(value) => onRecoverFromBackup?.(value)}
            onForgot={() => setRecoveryOpen(true)}
          />
        ) : showRecovery ? (
          <RecoveryPanel
            onBack={() => {
              setRecoveryOpen(false);
              setRecoveryDismissedAt(failedAttempts);
            }}
            onRecovered={onRecovered}
          />
        ) : (
          <>
            <h1 className="lock-title">
              {vaultExists ? t("lock.titleUnlock") : t("lock.titleCreate")}
            </h1>
            <p className="lock-subtitle">
              {vaultExists ? t("lock.subtitleUnlock") : t("lock.subtitleCreate")}
            </p>

            <form className="mt-5 flex flex-col gap-4" onSubmit={handleSubmit} noValidate>
              {error ? <Notice kind="error">{error}</Notice> : null}
              {vaultExists && locked ? (
                <Notice kind="info">{t("lock.waitMoment")}</Notice>
              ) : null}

              <div className="field">
                <label className="field-label" htmlFor="vault-password">
                  {t("lock.password")}
                </label>
                <div className="relative">
                  <input
                    id="vault-password"
                    className="input pr-11"
                    type={visible ? "text" : "password"}
                    value={password}
                    onChange={(event) => {
                      setPassword(event.target.value);
                      if (localError) {
                        setLocalError(null);
                      }
                    }}
                    autoComplete={vaultExists ? "current-password" : "new-password"}
                    autoFocus
                  />
                  <button
                    type="button"
                    className="btn btn-ghost btn-icon btn-sm absolute right-1 top-1/2 -translate-y-1/2"
                    onClick={() => setVisible((value) => !value)}
                    aria-label={visible ? t("lock.hidePassword") : t("lock.showPassword")}
                    aria-pressed={visible}
                  >
                    {visible ? <IconEyeOff size={16} /> : <IconEye size={16} />}
                  </button>
                </div>
                {!vaultExists ? <StrengthMeter password={password} /> : null}
              </div>

              {!vaultExists ? (
                <div className="field">
                  <label className="field-label" htmlFor="vault-password-confirm">
                    {t("lock.confirmPassword")}
                  </label>
                  <input
                    id="vault-password-confirm"
                    className="input"
                    type={visible ? "text" : "password"}
                    value={confirm}
                    onChange={(event) => {
                      setConfirm(event.target.value);
                      if (localError) {
                        setLocalError(null);
                      }
                    }}
                    autoComplete="new-password"
                  />
                </div>
              ) : null}

              {localError ? (
                <p className="field-error" role="alert">
                  {localError}
                </p>
              ) : null}

              <button type="submit" className="btn btn-primary w-full" disabled={submitDisabled}>
                {busy ? <Spinner /> : <IconLock size={16} />}
                {busy ? t("lock.working") : vaultExists ? t("lock.unlock") : t("lock.create")}
              </button>
            </form>

            {vaultExists ? (
              <div className="mt-3 flex flex-col items-stretch gap-2">
                {failedAttempts >= 2 || attempts >= 2 ? (
                  <Notice kind="info">{t("lock.forgotAfterAttempts")}</Notice>
                ) : null}
                <button
                  type="button"
                  className="btn btn-sm self-start"
                  onClick={() => setRecoveryOpen(true)}
                >
                  <IconShield size={14} />
                  {t("lock.forgot")}
                </button>
              </div>
            ) : null}

            {!vaultExists ? (
              <p className="mt-3 text-xs text-muted">{t("lock.wordsHint")}</p>
            ) : null}
            <p className="lock-note">{t("lock.localNote")}</p>
            {!vaultExists ? (
              <p className="mt-1 text-xs text-faint">{t("lock.cannotRecover")}</p>
            ) : null}

            <div className="mt-4 flex flex-col items-center gap-1.5">
              <p className="text-xs text-muted">{t("lock.neverPassword")}</p>
              <button type="button" className="btn btn-ghost btn-sm" onClick={onSafety}>
                <IconShield size={14} />
                {t("lock.isThisSafe")}
              </button>
            </div>
          </>
        )}
      </div>
    </div>
  );
}
