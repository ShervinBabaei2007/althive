import { useState, type FormEvent } from "react";

import { bridge } from "../bridge";
import { IconDownload, IconRefresh } from "../components/icons";
import { Notice, Spinner } from "../components/ui";
import { describeError, useT } from "../i18n";
import type { AppSettings, ThemePreference, UpdateCheck } from "../types";

type NotifyKind = "success" | "error" | "info";

interface SettingsViewProps {
  settings: AppSettings;
  platform: string;
  appVersion: string;
  onSaved: (settings: AppSettings) => void;
  onNotify: (kind: NotifyKind, message: string) => void;
}

type UpdateState = "idle" | "checking" | "upToDate" | "available" | "error";

export function SettingsView({
  settings,
  platform,
  appVersion,
  onSaved,
  onNotify,
}: SettingsViewProps) {
  const { t } = useT();
  const [theme, setTheme] = useState<ThemePreference>(settings.theme);
  const [language, setLanguage] = useState(settings.language);
  const [launcherCommand, setLauncherCommand] = useState(settings.launcherCommand);
  const [confirmBeforeLaunch, setConfirmBeforeLaunch] = useState(settings.confirmBeforeLaunch);
  const [reducedMotion, setReducedMotion] = useState(settings.reducedMotion);
  const [refreshInput, setRefreshInput] = useState(String(settings.clientRefreshSeconds));
  const [multiInstance, setMultiInstance] = useState(settings.multiInstance);
  const [lowEndMode, setLowEndMode] = useState(settings.lowEndMode);
  const [simpleMode, setSimpleMode] = useState(settings.simpleMode);
  const [checkUpdates, setCheckUpdates] = useState(settings.checkUpdates);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const [updateState, setUpdateState] = useState<UpdateState>("idle");
  const [updateInfo, setUpdateInfo] = useState<UpdateCheck | null>(null);
  const [updateBusy, setUpdateBusy] = useState(false);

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
        ...settings,
        theme,
        language,
        launcherCommand: launcherCommand.trim(),
        confirmBeforeLaunch,
        reducedMotion,
        clientRefreshSeconds: seconds,
        multiInstance,
        lowEndMode,
        simpleMode,
        checkUpdates,
      });
      setTheme(saved.theme);
      setLanguage(saved.language);
      setLauncherCommand(saved.launcherCommand);
      setConfirmBeforeLaunch(saved.confirmBeforeLaunch);
      setReducedMotion(saved.reducedMotion);
      setRefreshInput(String(saved.clientRefreshSeconds));
      setMultiInstance(saved.multiInstance);
      setLowEndMode(saved.lowEndMode);
      setSimpleMode(saved.simpleMode);
      setCheckUpdates(saved.checkUpdates);
      onSaved(saved);
      onNotify("success", t("settings.saved"));
    } catch (caught) {
      setError(describeError(caught, t));
    } finally {
      setBusy(false);
    }
  }

  async function checkForUpdates() {
    setUpdateState("checking");
    try {
      const result = await bridge.checkForUpdates();
      setUpdateInfo(result);
      setUpdateState(result.updateAvailable ? "available" : "upToDate");
    } catch {
      setUpdateState("error");
    }
  }

  async function skipVersion() {
    if (!updateInfo?.latestVersion) {
      return;
    }
    setUpdateBusy(true);
    try {
      const skipped = updateInfo.latestVersion;
      const saved = await bridge.updateSettings({
        ...settings,
        skippedUpdateVersion: skipped,
      });
      onSaved(saved);
      setUpdateState("idle");
      onNotify("success", t("updates.skippedNotice", { version: skipped }));
    } catch (caught) {
      onNotify("error", describeError(caught, t));
    } finally {
      setUpdateBusy(false);
    }
  }

  async function openDownload() {
    if (!updateInfo?.downloadUrl) {
      return;
    }
    try {
      await bridge.openExternalLink(updateInfo.downloadUrl);
    } catch (caught) {
      onNotify("error", describeError(caught, t));
    }
  }

  return (
    <div className="flex max-w-2xl flex-col gap-4">
      <form className="flex flex-col gap-4" onSubmit={handleSubmit} noValidate>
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
                checked={simpleMode}
                onChange={(event) => setSimpleMode(event.target.checked)}
              />
              <span>
                <span className="block text-sm font-medium">{t("settings.simpleMode")}</span>
                <span className="block text-xs text-muted">{t("settings.simpleModeHint")}</span>
              </span>
            </label>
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
          <div className="flex flex-col gap-3 p-4">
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

            {platform === "windows" ? (
              <label className="checkbox-row">
                <input
                  type="checkbox"
                  checked={multiInstance}
                  onChange={(event) => setMultiInstance(event.target.checked)}
                />
                <span>
                  <span className="block text-sm font-medium">
                    {t("settings.multiInstance")}
                  </span>
                  <span className="block text-xs text-muted">
                    {t("settings.multiInstanceHint")}
                  </span>
                </span>
              </label>
            ) : null}

            {platform === "windows" ? (
              <label className="checkbox-row">
                <input
                  type="checkbox"
                  checked={lowEndMode}
                  onChange={(event) => setLowEndMode(event.target.checked)}
                />
                <span>
                  <span className="block text-sm font-medium">
                    {t("settings.lowEndMode")}
                  </span>
                  <span className="block text-xs text-muted">
                    {t("settings.lowEndModeHint")}
                  </span>
                </span>
              </label>
            ) : null}

            <details className="more-panel">
              <summary>{t("accounts.advanced")}</summary>
              <div className="more-panel-body">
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
                <div className="field max-w-[260px]">
                  <label className="field-label" htmlFor="settings-refresh">
                    {t("settings.monitoring")}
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
                  <p className="field-hint">{t("settings.refreshHint")}</p>
                </div>
              </div>
            </details>
          </div>
        </section>

        <div>
          <button type="submit" className="btn btn-primary" disabled={busy}>
            {busy ? <Spinner /> : null}
            {busy ? t("settings.working") : t("settings.save")}
          </button>
        </div>
      </form>

      <section className="panel" aria-labelledby="settings-updates-heading">
        <div className="panel-header">
          <h2 id="settings-updates-heading" className="panel-title">
            {t("settings.updates")}
          </h2>
          <span className="action-icon" aria-hidden="true">
            <IconRefresh size={18} />
          </span>
        </div>
        <div className="flex flex-col gap-3 p-4">
          <p className="text-xs text-muted">
            {t("updates.installed")}: {appVersion}
          </p>
          <p className="text-xs text-muted">{t("settings.updatesHint")}</p>

          <label className="checkbox-row">
            <input
              type="checkbox"
              checked={checkUpdates}
              onChange={(event) => {
                setCheckUpdates(event.target.checked);
                void (async () => {
                  try {
                    const saved = await bridge.updateSettings({
                      ...settings,
                      checkUpdates: event.target.checked,
                    });
                    onSaved(saved);
                  } catch (caught) {
                    onNotify("error", describeError(caught, t));
                  }
                })();
              }}
            />
            <span>
              <span className="block text-sm font-medium">{t("updates.autoCheck")}</span>
              <span className="block text-xs text-muted">{t("updates.autoCheckHint")}</span>
            </span>
          </label>

          <div className="flex flex-wrap items-center gap-2">
            <button
              type="button"
              className="btn"
              onClick={() => void checkForUpdates()}
              disabled={updateState === "checking"}
            >
              {updateState === "checking" ? <Spinner /> : <IconRefresh size={14} />}
              {updateState === "checking" ? t("updates.checking") : t("updates.check")}
            </button>
            {updateState === "upToDate" ? (
              <span className="text-xs text-success" role="status">
                {t("updates.upToDate")}
              </span>
            ) : null}
            {updateState === "error" ? (
              <span className="text-xs text-danger" role="alert">
                {t("updates.checkFailed")}
              </span>
            ) : null}
          </div>

          {updateState === "available" && updateInfo ? (
            <div className="notice notice-info">
              <div className="min-w-0 flex-1">
                <p className="text-sm">
                  {t("updates.available", {
                    latest: updateInfo.latestVersion ?? "",
                    current: updateInfo.currentVersion,
                  })}
                </p>
                <div className="mt-2 flex flex-wrap gap-2">
                  <button type="button" className="btn btn-sm btn-primary" onClick={() => void openDownload()}>
                    <IconDownload size={14} />
                    {t("updates.getUpdate")}
                  </button>
                  <button
                    type="button"
                    className="btn btn-sm"
                    onClick={() => void skipVersion()}
                    disabled={updateBusy}
                  >
                    {t("updates.skipVersion")}
                  </button>
                </div>
              </div>
            </div>
          ) : null}
        </div>
      </section>
    </div>
  );
}