import { useEffect, useState, type FormEvent } from "react";

import { IconEye, IconEyeOff, IconLock, IconShield } from "../components/icons";
import { Notice, Spinner, StrengthMeter } from "../components/ui";
import { useT } from "../i18n";
import { checkPassword } from "../passwordPolicy";

interface LockScreenProps {
  vaultExists: boolean;
  busy: boolean;
  error: string | null;
  onSubmit: (password: string) => void;
  onSafety: () => void;
}

const MAX_LOCKOUT_MS = 10_000;

export function LockScreen({ vaultExists, busy, error, onSubmit, onSafety }: LockScreenProps) {
  const { t } = useT();
  const [password, setPassword] = useState("");
  const [confirm, setConfirm] = useState("");
  const [visible, setVisible] = useState(false);
  const [localError, setLocalError] = useState<string | null>(null);
  const [attempts, setAttempts] = useState(0);
  const [lockout, setLockout] = useState<{ until: number } | null>(null);

  const locked = lockout !== null;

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
      </div>
    </div>
  );
}