import { useEffect, useState, type FormEvent, type ReactNode } from "react";

import { bridge } from "../bridge";
import { IconArrowLeft, IconLock, IconShield } from "../components/icons";
import { RecoveryKeyModal, RecoveryKeySetupModal } from "../components/RecoveryKeyModal";
import { SecurityQuestionsModal } from "../components/SecurityQuestionsModal";
import { Modal, Notice, Spinner } from "../components/ui";
import { describeError, useT } from "../i18n";
import { checkPassword } from "../passwordPolicy";
import type { AppSettings, CapabilityReport, RecoveryStatus } from "../types";

interface SafetyViewProps {
  settings: AppSettings;
  capabilities: CapabilityReport | null;
  onSettingsChange: (settings: AppSettings) => void;
  onNotify: (kind: "success" | "error" | "info", message: string) => void;
  /** Rendered from the lock screen instead of inside the workspace. */
  standalone?: boolean;
  onBack?: () => void;
}

interface ChangePassphraseModalProps {
  /** Pre-focus the upgrade flow when the vault uses older KDF settings. */
  upgrade: boolean;
  /** One-time change without the current passphrase while no questions exist. */
  allowWithoutCurrent: boolean;
  onClose: () => void;
  onDone: (newPassword?: string) => void;
}

function ChangePassphraseModal({
  upgrade,
  allowWithoutCurrent,
  onClose,
  onDone,
}: ChangePassphraseModalProps) {
  const { t } = useT();
  const [current, setCurrent] = useState("");
  const [next, setNext] = useState("");
  const [confirm, setConfirm] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setError(null);
    if (!allowWithoutCurrent && !current) {
      setError(t("lock.passwordRequired"));
      return;
    }
    const replacement = next.trim();
    if (allowWithoutCurrent && !replacement) {
      setError(t("lock.passwordRequired"));
      return;
    }
    if (replacement) {
      const issue = checkPassword(replacement);
      if (issue === "tooShort" || issue === "whitespace" || issue === "empty") {
        setError(t("lock.tooShort"));
        return;
      }
      if (issue === "tooLong") {
        setError(t("lock.tooLong"));
        return;
      }
      if (issue === "tooCommon") {
        setError(t("lock.tooCommon"));
        return;
      }
      if (replacement !== confirm) {
        setError(t("lock.mismatch"));
        return;
      }
    }
    setBusy(true);
    try {
      if (allowWithoutCurrent) {
        await bridge.changeVaultPassphraseOnce(replacement);
      } else {
        await bridge.changeVaultPassphrase(current, replacement ? replacement : null);
      }
      onDone(allowWithoutCurrent ? replacement : undefined);
      onClose();
    } catch (caught) {
      setError(describeError(caught, t));
    } finally {
      setBusy(false);
    }
  }

  return (
    <Modal
      title={t("safety.changePassphrase")}
      onClose={busy ? () => undefined : onClose}
      footer={
        <>
          <button type="button" className="btn" onClick={onClose} disabled={busy}>
            {t("app.cancel")}
          </button>
          <button type="submit" form="change-passphrase-form" className="btn btn-primary" disabled={busy}>
            {busy ? <Spinner /> : null}
            {t("safety.changeSubmit")}
          </button>
        </>
      }
    >
      <form id="change-passphrase-form" className="flex flex-col gap-4" onSubmit={handleSubmit}>
        {error ? <Notice kind="error">{error}</Notice> : null}
        {upgrade ? <Notice kind="info">{t("safety.strengthBody")}</Notice> : null}
        {allowWithoutCurrent ? <Notice kind="info">{t("safety.changeOnceHint")}</Notice> : null}
        <p className="text-xs text-muted">{t("safety.changePassphraseHint")}</p>

        {!allowWithoutCurrent ? (
          <div className="field">
            <label className="field-label" htmlFor="passphrase-current">
              {t("safety.currentPassword")}
            </label>
            <input
              id="passphrase-current"
              className="input"
              type="password"
              value={current}
              onChange={(event) => setCurrent(event.target.value)}
              autoComplete="current-password"
              autoFocus
            />
          </div>
        ) : null}

        <div className="field">
          <label className="field-label" htmlFor="passphrase-new">
            {allowWithoutCurrent ? t("safety.changeOnceNewPassword") : t("safety.newPassword")}
          </label>
          <input
            id="passphrase-new"
            className="input"
            type="password"
            value={next}
            onChange={(event) => setNext(event.target.value)}
            autoComplete="new-password"
            autoFocus={allowWithoutCurrent}
          />
          {!allowWithoutCurrent ? (
            <p className="field-hint">{t("safety.newPasswordHint")}</p>
          ) : null}
        </div>

        {next.trim() ? (
          <div className="field">
            <label className="field-label" htmlFor="passphrase-confirm">
              {t("safety.confirmNewPassword")}
            </label>
            <input
              id="passphrase-confirm"
              className="input"
              type="password"
              value={confirm}
              onChange={(event) => setConfirm(event.target.value)}
              autoComplete="new-password"
            />
          </div>
        ) : null}
      </form>
    </Modal>
  );
}

function SafetyCard({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="panel">
      <div className="flex flex-col gap-1.5 p-4">
        <h2 className="text-sm font-semibold">{title}</h2>
        <p className="text-sm leading-relaxed text-muted">{children}</p>
      </div>
    </section>
  );
}

export function SafetyView({
  settings,
  capabilities,
  onSettingsChange,
  onNotify,
  standalone = false,
  onBack,
}: SafetyViewProps) {
  const { t } = useT();
  const [changeModal, setChangeModal] = useState<"change" | "upgrade" | null>(null);
  const [saving, setSaving] = useState(false);
  const [securityStatus, setSecurityStatus] = useState<RecoveryStatus | null>(null);
  const [securityModal, setSecurityModal] = useState(false);
  // Passed to the questions modal after the one-time change so it is not asked again.
  const [securityPassword, setSecurityPassword] = useState<string | undefined>(undefined);
  const [recoverySetupOpen, setRecoverySetupOpen] = useState(false);
  const [recoveryCode, setRecoveryCode] = useState<string | null>(null);

  useEffect(() => {
    if (standalone) {
      return;
    }
    let cancelled = false;
    bridge
      .getRecoveryStatus()
      .then((result) => {
        if (!cancelled) {
          setSecurityStatus(result);
        }
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [standalone]);

  async function saveSettings(patch: Partial<AppSettings>) {
    setSaving(true);
    try {
      const saved = await bridge.updateSettings({ ...settings, ...patch });
      onSettingsChange(saved);
    } catch (caught) {
      onNotify("error", describeError(caught, t));
    } finally {
      setSaving(false);
    }
  }

  const allowOneTimeChange =
    !standalone &&
    securityStatus !== null &&
    !securityStatus.configured &&
    securityStatus.oneTimePassphraseChangeAvailable === true;

  function handlePassphraseChanged(newPassword?: string) {
    onNotify("success", t("safety.changed"));
    if (!newPassword) {
      return;
    }
    setSecurityStatus((previous) =>
      previous
        ? { ...previous, oneTimePassphraseChangeAvailable: false }
        : previous,
    );
    setSecurityPassword(newPassword);
    setSecurityModal(true);
  }

  const body = (
    <div className="flex flex-col gap-4">
      <SafetyCard title={t("safety.neverPasswordTitle")}>
        {t("safety.neverPasswordBody")}
      </SafetyCard>
      <SafetyCard title={t("safety.keyTitle")}>{t("safety.keyBody")}</SafetyCard>
      <SafetyCard title={t("safety.localTitle")}>{t("safety.localBody")}</SafetyCard>
      <SafetyCard title={t("safety.networkTitle")}>{t("safety.networkBody")}</SafetyCard>
      <SafetyCard title={t("safety.forgetTitle")}>{t("safety.forgetBody")}</SafetyCard>

      <section className="panel" aria-labelledby="safety-lock-heading">
        <div className="panel-header">
          <h2 id="safety-lock-heading" className="panel-title">
            {t("safety.autoLockTitle")}
          </h2>
          <span className="action-icon" aria-hidden="true">
            <IconLock size={18} />
          </span>
        </div>
        <div className="flex flex-col gap-4 p-4">
          <p className="text-xs text-muted">{t("safety.autoLockHint")}</p>
          <div className="field max-w-[260px]">
            <label className="field-label" htmlFor="safety-auto-lock">
              {t("safety.autoLockTitle")}
            </label>
            <select
              id="safety-auto-lock"
              className="select"
              value={settings.autoLockMinutes}
              disabled={saving}
              onChange={(event) =>
                void saveSettings({ autoLockMinutes: Number(event.target.value) })
              }
            >
              <option value={0}>{t("safety.autoLockOff")}</option>
              <option value={5}>{t("safety.autoLockMinutes", { minutes: 5 })}</option>
              <option value={15}>{t("safety.autoLockMinutes", { minutes: 15 })}</option>
              <option value={30}>{t("safety.autoLockMinutes", { minutes: 30 })}</option>
            </select>
          </div>
          <label className="checkbox-row">
            <input
              type="checkbox"
              checked={settings.lockOnMinimize}
              disabled={saving}
              onChange={(event) => void saveSettings({ lockOnMinimize: event.target.checked })}
            />
            <span>
              <span className="block text-sm font-medium">{t("safety.lockOnMinimize")}</span>
              <span className="block text-xs text-muted">{t("safety.lockOnMinimizeHint")}</span>
            </span>
          </label>
        </div>
      </section>

      {!standalone ? (
        <section className="panel" aria-labelledby="safety-recovery-key-heading">
          <div className="panel-header">
            <h2 id="safety-recovery-key-heading" className="panel-title">
              {t("recoveryKey.panelTitle")}
            </h2>
            <span className="action-icon" aria-hidden="true">
              <IconShield size={18} />
            </span>
          </div>
          <div className="flex flex-col gap-4 p-4">
            <p className="text-xs text-muted">{t("recoveryKey.panelHint")}</p>
            <p className="text-sm">
              {securityStatus?.recoveryKeyConfigured
                ? t("recoveryKey.configured")
                : t("recoveryKey.notConfigured")}
            </p>
            <div>
              <button type="button" className="btn" onClick={() => setRecoverySetupOpen(true)}>
                {securityStatus?.recoveryKeyConfigured
                  ? t("recoveryKey.regenerate")
                  : t("recoveryKey.create")}
              </button>
            </div>
          </div>
        </section>
      ) : null}

      {!standalone ? (
        <section className="panel" aria-labelledby="safety-security-heading">
          <div className="panel-header">
            <h2 id="safety-security-heading" className="panel-title">
              {t("security.title")}
            </h2>
            <span className="action-icon" aria-hidden="true">
              <IconShield size={18} />
            </span>
          </div>
          <div className="flex flex-col gap-4 p-4">
            <p className="text-xs text-muted">{t("security.panelHint")}</p>
            <p className="text-sm">
              {securityStatus?.configured ? t("security.configured") : t("security.notConfigured")}
            </p>
            <div>
              <button type="button" className="btn" onClick={() => setSecurityModal(true)}>
                {securityStatus?.configured ? t("security.change") : t("security.setup")}
              </button>
            </div>
          </div>
        </section>
      ) : null}

      <section className="panel" aria-labelledby="safety-passphrase-heading">
        <div className="panel-header">
          <h2 id="safety-passphrase-heading" className="panel-title">
            {t("safety.changePassphrase")}
          </h2>
          <span className="action-icon" aria-hidden="true">
            <IconShield size={18} />
          </span>
        </div>
        <div className="flex flex-col gap-4 p-4">
          {capabilities?.vaultUpgradeAvailable ? (
            <div className="notice notice-warning">
              <div className="min-w-0 flex-1">
                <p className="text-sm font-semibold">{t("safety.strengthTitle")}</p>
                <p className="text-xs leading-relaxed">{t("safety.strengthBody")}</p>
                <button
                  type="button"
                  className="btn btn-sm mt-2"
                  onClick={() => setChangeModal("upgrade")}
                >
                  {t("safety.strengthAction")}
                </button>
              </div>
            </div>
          ) : null}
          <p className="text-xs text-muted">{t("safety.changePassphraseHint")}</p>
          {allowOneTimeChange ? (
            <Notice kind="info">{t("safety.changeOnceHint")}</Notice>
          ) : null}
          <div>
            <button type="button" className="btn" onClick={() => setChangeModal("change")}>
              {t("safety.changePassphrase")}
            </button>
          </div>
        </div>
      </section>
    </div>
  );

  if (standalone) {
    return (
      <div className="lock-screen">
        <div className="lock-card max-w-2xl">
          <div className="mb-4 flex items-center gap-2">
            {onBack ? (
              <button type="button" className="btn btn-ghost btn-sm" onClick={onBack}>
                <IconArrowLeft size={15} />
                {t("play.back")}
              </button>
            ) : null}
            <h1 className="lock-title">{t("safety.title")}</h1>
          </div>
          {body}
          {changeModal ? (
            <ChangePassphraseModal
              upgrade={changeModal === "upgrade"}
              allowWithoutCurrent={false}
              onClose={() => setChangeModal(null)}
              onDone={() => onNotify("success", t("safety.changed"))}
            />
          ) : null}
        </div>
      </div>
    );
  }

  return (
    <div className="flex flex-col gap-4">
      <div className="hero-card">
        <span className="hero-icon">
          <IconShield size={28} />
        </span>
        <div>
          <h2 className="hero-title">{t("safety.title")}</h2>
          <p className="hero-text">{t("view.safety.subtitle")}</p>
        </div>
      </div>
      {body}
      {changeModal ? (
        <ChangePassphraseModal
          upgrade={changeModal === "upgrade"}
          allowWithoutCurrent={allowOneTimeChange && changeModal === "change"}
          onClose={() => setChangeModal(null)}
          onDone={handlePassphraseChanged}
        />
      ) : null}
      {securityModal ? (
        <SecurityQuestionsModal
          configured={securityStatus?.configured ?? false}
          password={securityPassword}
          onClose={() => {
            setSecurityModal(false);
            setSecurityPassword(undefined);
          }}
          onDone={() => {
            setSecurityStatus((previous) => ({
              configured: true,
              questionIds: previous?.questionIds ?? ["first_pet", "first_job", "favorite_food"],
              recoveryKeyConfigured: previous?.recoveryKeyConfigured ?? false,
              oneTimePassphraseChangeAvailable: false,
            }));
            onNotify("success", t("security.saved"));
          }}
        />
      ) : null}
      {recoverySetupOpen ? (
        <RecoveryKeySetupModal
          onClose={() => setRecoverySetupOpen(false)}
          onCreated={(code) => {
            setRecoverySetupOpen(false);
            setRecoveryCode(code);
            setSecurityStatus((previous) =>
              previous ? { ...previous, recoveryKeyConfigured: true } : previous,
            );
            onNotify("success", t("recoveryKey.created"));
          }}
        />
      ) : null}
      {recoveryCode ? (
        <RecoveryKeyModal code={recoveryCode} onClose={() => setRecoveryCode(null)} />
      ) : null}
    </div>
  );
}

