import { useState, type FormEvent } from "react";

import { bridge } from "../bridge";
import { Notice, Spinner } from "../components/ui";
import { describeError, useT } from "../i18n";
import type { AppSettings, ThemePreference } from "../types";

type NotifyKind = "success" | "error" | "info";

interface SettingsViewProps {
  settings: AppSettings;
  onSaved: (settings: AppSettings) => void;
  onNotify: (kind: NotifyKind, message: string) => void;
}

export function SettingsView({ settings, onSaved, onNotify }: SettingsViewProps) {
  const { t } = useT();
  const [theme, setTheme] = useState<ThemePreference>(settings.theme);
  const [language, setLanguage] = useState(settings.language);
  const [launcherCommand, setLauncherCommand] = useState(settings.launcherCommand);
  const [confirmBeforeLaunch, setConfirmBeforeLaunch] = useState(settings.confirmBeforeLaunch);
  const [reducedMotion, setReducedMotion] = useState(settings.reducedMotion);
  const [refreshInput, setRefreshInput] = useState(String(settings.clientRefreshSeconds));
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setError(null);
    const trimmedRefresh = refreshInput.trim();
    const seconds = Number.parseInt(trimmedRefresh, 10);
    if (!/^\d+$/.test(trimmedRefresh) || seconds < 1 || seconds > 60) {
      setError(t("settings.refreshInvalid"));
      return;
    }
    setBusy(true);
    try {
      const saved = await bridge.updateSettings({
        theme,
        language,
        launcherCommand: launcherCommand.trim(),
        confirmBeforeLaunch,
        reducedMotion,
        clientRefreshSeconds: seconds,
      });
      setTheme(saved.theme);
      setLanguage(saved.language);
      setLauncherCommand(saved.launcherCommand);
      setConfirmBeforeLaunch(saved.confirmBeforeLaunch);
      setReducedMotion(saved.reducedMotion);
      setRefreshInput(String(saved.clientRefreshSeconds));
      onSaved(saved);
      onNotify("success", t("settings.saved"));
    } catch (caught) {
      setError(describeError(caught, t));
    } finally {
      setBusy(false);
    }
  }

  return (
    <form className="flex max-w-2xl flex-col gap-4" onSubmit={handleSubmit} noValidate>
      {error ? <Notice kind="error">{error}</Notice> : null}

      <section className="panel" aria-labelledby="settings-appearance-heading">
        <div className="panel-header">
          <h2 id="settings-appearance-heading" className="panel-title">
            {t("settings.appearance")}
          </h2>
        </div>
        <div className="flex flex-col gap-4 p-4">
          <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
            <div className="field">
              <label className="field-label" htmlFor="settings-theme">
                {t("settings.theme")}
              </label>
              <select
                id="settings-theme"
                className="select"
                value={theme}
                onChange={(event) => setTheme(event.target.value as ThemePreference)}
              >
                <option value="system">{t("settings.themeSystem")}</option>
                <option value="dark">{t("settings.themeDark")}</option>
                <option value="light">{t("settings.themeLight")}</option>
              </select>
            </div>
            <div className="field">
              <label className="field-label" htmlFor="settings-language">
                {t("settings.language")}
              </label>
              <select
                id="settings-language"
                className="select"
                value={language}
                onChange={(event) => setLanguage(event.target.value)}
              >
                <option value="en">{t("settings.languageEn")}</option>
                <option value="de">{t("settings.languageDe")}</option>
              </select>
            </div>
          </div>
          <label className="checkbox-row">
            <input
              type="checkbox"
              checked={reducedMotion}
              onChange={(event) => setReducedMotion(event.target.checked)}
            />
            <span>
              <span className="block text-sm font-medium">{t("settings.motion")}</span>
              <span className="block text-xs text-muted">{t("settings.motionHint")}</span>
            </span>
          </label>
        </div>
      </section>

      <section className="panel" aria-labelledby="settings-launcher-heading">
        <div className="panel-header">
          <h2 id="settings-launcher-heading" className="panel-title">
            {t("settings.launcher")}
          </h2>
        </div>
        <div className="flex flex-col gap-4 p-4">
          <div className="field">
            <label className="field-label" htmlFor="settings-launcher-path">
              {t("settings.launcherCommand")}
            </label>
            <input
              id="settings-launcher-path"
              className="input font-mono"
              value={launcherCommand}
              onChange={(event) => setLauncherCommand(event.target.value)}
              autoComplete="off"
              spellCheck={false}
            />
            <p className="field-hint">{t("settings.launcherHint")}</p>
          </div>
          <label className="checkbox-row">
            <input
              type="checkbox"
              checked={confirmBeforeLaunch}
              onChange={(event) => setConfirmBeforeLaunch(event.target.checked)}
            />
            <span>
              <span className="block text-sm font-medium">{t("settings.confirmLaunch")}</span>
              <span className="block text-xs text-muted">{t("settings.confirmLaunchHint")}</span>
            </span>
          </label>
        </div>
      </section>

      <section className="panel" aria-labelledby="settings-monitoring-heading">
        <div className="panel-header">
          <h2 id="settings-monitoring-heading" className="panel-title">
            {t("settings.monitoring")}
          </h2>
        </div>
        <div className="flex flex-col gap-2 p-4">
          <div className="field max-w-[200px]">
            <label className="field-label" htmlFor="settings-refresh">
              {t("settings.refreshInterval")}
            </label>
            <input
              id="settings-refresh"
              className="input"
              type="number"
              min={1}
              max={60}
              step={1}
              value={refreshInput}
              onChange={(event) => setRefreshInput(event.target.value)}
            />
          </div>
          <p className="field-hint">{t("settings.refreshHint")}</p>
        </div>
      </section>

      <div>
        <button type="submit" className="btn btn-primary" disabled={busy}>
          {busy ? <Spinner /> : null}
          {busy ? t("settings.working") : t("settings.save")}
        </button>
      </div>
    </form>
  );
}
