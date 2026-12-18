import { useState, type FormEvent } from "react";

import { IconLock } from "../components/icons";
import { Notice, Spinner } from "../components/ui";
import { useT } from "../i18n";

interface LockScreenProps {
  vaultExists: boolean;
  busy: boolean;
  error: string | null;
  onSubmit: (password: string) => void;
}

export function LockScreen({ vaultExists, busy, error, onSubmit }: LockScreenProps) {
  const { t } = useT();
  const [password, setPassword] = useState("");
  const [confirm, setConfirm] = useState("");
  const [localError, setLocalError] = useState<string | null>(null);

  function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (vaultExists) {
      if (!password) {
        setLocalError(t("lock.tooShort"));
        return;
      }
    } else {
      if (password.length < 8) {
        setLocalError(t("lock.tooShort"));
        return;
      }
      if (password !== confirm) {
        setLocalError(t("lock.mismatch"));
        return;
      }
    }
    setLocalError(null);
    onSubmit(password);
  }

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

        <h1 className="mt-3 text-lg font-semibold tracking-tight">
          {vaultExists ? t("lock.titleUnlock") : t("lock.titleCreate")}
        </h1>
        <p className="mt-1 text-sm text-muted">
          {vaultExists ? t("lock.subtitleUnlock") : t("lock.subtitleCreate")}
        </p>

        <form className="mt-5 flex flex-col gap-4" onSubmit={handleSubmit} noValidate>
          {error ? <Notice kind="error">{error}</Notice> : null}

          <div className="field">
            <label className="field-label" htmlFor="vault-password">
              {t("lock.password")}
            </label>
            <input
              id="vault-password"
              className="input"
              type="password"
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
          </div>

          {!vaultExists ? (
            <div className="field">
              <label className="field-label" htmlFor="vault-password-confirm">
                {t("lock.confirmPassword")}
              </label>
              <input
                id="vault-password-confirm"
                className="input"
                type="password"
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

          <button type="submit" className="btn btn-primary w-full" disabled={busy}>
            {busy ? <Spinner /> : <IconLock size={16} />}
            {busy ? t("lock.working") : vaultExists ? t("lock.unlock") : t("lock.create")}
          </button>
        </form>

        <p className="mt-4 text-xs leading-relaxed text-muted">{t("lock.localNote")}</p>
      </div>
    </div>
  );
}
