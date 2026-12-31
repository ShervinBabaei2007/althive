import { useEffect, useState, type FormEvent } from "react";

import { bridge } from "../bridge";
import { chooseBackupFolder } from "../dialogs";
import { IconDownload, IconRefresh } from "../components/icons";
import { UpdateInstallModal } from "../components/UpdateModals";
import { KeyCombo, Notice, Spinner } from "../components/ui";
import { describeError, useT, type TranslationKey } from "../i18n";
import {
  DEFAULT_KEYBINDINGS,
  comboFromEvent,
  findDuplicateBinding,
} from "../shortcuts";
import type {
  AppSettings,
  AutoClickerStatus,
  AutoClickerTarget,
  Keybindings,
  ThemePreference,
  UpdateCheck,
} from "../types";

const SHORTCUT_ROWS: {
  action: keyof Keybindings;
  labelKey: TranslationKey;
  scope: "inApp" | "global";
}[] = [
  { action: "commandPalette", labelKey: "shortcuts.jump", scope: "inApp" },
  { action: "searchAccounts", labelKey: "shortcuts.search", scope: "inApp" },
  { action: "lockVault", labelKey: "shortcuts.lock", scope: "inApp" },
  { action: "showShortcuts", labelKey: "shortcuts.help", scope: "inApp" },
  { action: "toggleAutoClicker", labelKey: "shortcuts.autoClicker", scope: "global" },
];

const MODIFIER_EVENT_KEYS = ["Control", "Alt", "Shift", "Meta", "OS"];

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
  const [accent, setAccent] = useState(settings.accent);
  const [density, setDensity] = useState(settings.density);
  const [textSize, setTextSize] = useState(settings.textSize);
  const [highContrast, setHighContrast] = useState(settings.highContrast);
  const [autoInterval, setAutoInterval] = useState(String(settings.autoclickerIntervalMs));
  const [autoTarget, setAutoTarget] = useState<AutoClickerTarget>(settings.autoclickerTarget);
  const [autoPointX, setAutoPointX] = useState(String(settings.autoclickerPointX));
  const [autoPointY, setAutoPointY] = useState(String(settings.autoclickerPointY));
  const [autoDuration, setAutoDuration] = useState(String(settings.autoclickerDurationSeconds));
  const [autoStatus, setAutoStatus] = useState<AutoClickerStatus | null>(null);
  const [autoBusy, setAutoBusy] = useState(false);
  const [shortcuts, setShortcuts] = useState<Keybindings>(
    settings.shortcuts ?? DEFAULT_KEYBINDINGS,
  );
  const [recording, setRecording] = useState<keyof Keybindings | null>(null);
  const [shortcutError, setShortcutError] = useState<string | null>(null);
  const [clearClipboard, setClearClipboard] = useState(
    Boolean(settings.clearClipboardAfterSave),
  );
  const [autoBackupEnabled, setAutoBackupEnabled] = useState(
    Boolean(settings.autoBackupEnabled),
  );
  const [autoBackupFolder, setAutoBackupFolder] = useState(settings.autoBackupFolder ?? "");
  const [autoBackupKeep, setAutoBackupKeep] = useState(String(settings.autoBackupKeep ?? 10));
  const [trayEnabled, setTrayEnabled] = useState(Boolean(settings.trayEnabled));
  const [startMinimized, setStartMinimized] = useState(Boolean(settings.startMinimized));
  const [avatarBusy, setAvatarBusy] = useState(false);
  const [checkUpdates, setCheckUpdates] = useState(settings.checkUpdates);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const [updateState, setUpdateState] = useState<UpdateState>("idle");
  const [updateInfo, setUpdateInfo] = useState<UpdateCheck | null>(null);
  const [updateBusy, setUpdateBusy] = useState(false);
  const [installPrompt, setInstallPrompt] = useState<UpdateCheck | null>(null);

  useEffect(() => {
    let cancelled = false;
    bridge
      .getAutoClickerStatus()
      .then((status) => {
        if (!cancelled) {
          setAutoStatus(status);
        }
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, []);

  // Capture the next key press while a shortcut is being recorded.
  useEffect(() => {
    if (!recording) {
      return;
    }
    const action = recording;
    function onKeyDown(event: KeyboardEvent) {
      event.preventDefault();
      event.stopPropagation();
      if (event.key === "Escape") {
        setRecording(null);
        setShortcutError(null);
        return;
      }
      if (MODIFIER_EVENT_KEYS.includes(event.key)) {
        return;
      }
      const scope = action === "toggleAutoClicker" ? "global" : "inApp";
      const combo = comboFromEvent(event, scope);
      if (!combo) {
        setShortcutError(
          t(scope === "global" ? "shortcuts.globalInvalid" : "shortcuts.invalid"),
        );
        return;
      }
      const candidate = { ...shortcuts, [action]: combo };
      if (findDuplicateBinding(candidate, scope)) {
        setShortcutError(t("shortcuts.duplicate"));
        return;
      }
      setShortcuts(candidate);
      setRecording(null);
      setShortcutError(null);
    }
    window.addEventListener("keydown", onKeyDown, true);
    return () => window.removeEventListener("keydown", onKeyDown, true);
  }, [recording, shortcuts, t]);

  const autoHotkey = autoStatus?.hotkey ?? shortcuts.toggleAutoClicker;
  const autoPointLimit = autoTarget === "roblox_windows_point" ? 100 : 16_384;

  function parseWhole(value: string, fallback: number): number {
    const trimmed = value.trim();
    const parsed = Number.parseInt(trimmed, 10);
    return /^\d+$/.test(trimmed) ? parsed : fallback;
  }

  async function toggleAutoClicker() {
    if (!autoStatus) {
      return;
    }
    const milliseconds = Number.parseInt(autoInterval.trim(), 10);
    const interval =
      /^\d+$/.test(autoInterval.trim()) && milliseconds >= 1 && milliseconds <= 5000
        ? milliseconds
        : settings.autoclickerIntervalMs;
    const pointX = parseWhole(autoPointX, settings.autoclickerPointX);
    const pointY = parseWhole(autoPointY, settings.autoclickerPointY);
    const duration = parseWhole(autoDuration, settings.autoclickerDurationSeconds);
    setAutoBusy(true);
    try {
      // Read the live state first because the global hotkey can toggle the clicker behind this view.
      let current = autoStatus;
      try {
        current = await bridge.getAutoClickerStatus();
      } catch {
        // Keep the last known state when the status refresh fails.
      }
      const status = await bridge.setAutoClicker(
        !current.running,
        interval,
        autoTarget,
        pointX,
        pointY,
        duration,
      );
      setAutoStatus(status);
      onNotify("info", t(status.running ? "auto.running" : "auto.stopped"));
    } catch (caught) {
      onNotify("error", describeError(caught, t));
    } finally {
      setAutoBusy(false);
    }
  }

  async function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setError(null);
    const trimmedRefresh = refreshInput.trim();
    const seconds = Number.parseInt(trimmedRefresh, 10);
    if (!/^\d+$/.test(trimmedRefresh) || seconds < 1 || seconds > 60) {
      setError(t("settings.refreshInvalid"));
      return;
    }
    const trimmedInterval = autoInterval.trim();
    const milliseconds = Number.parseInt(trimmedInterval, 10);
    if (!/^\d+$/.test(trimmedInterval) || milliseconds < 1 || milliseconds > 5000) {
      setError(t("auto.intervalInvalid"));
      return;
    }
    const pointX = parseWhole(autoPointX, -1);
    const pointY = parseWhole(autoPointY, -1);
    if (pointX < 0 || pointY < 0 || pointX > autoPointLimit || pointY > autoPointLimit) {
      setError(t("auto.pointInvalid", { max: autoPointLimit }));
      return;
    }
    const trimmedDuration = autoDuration.trim();
    const durationSeconds = Number.parseInt(trimmedDuration, 10);
    if (!/^\d+$/.test(trimmedDuration) || durationSeconds > 3600) {
      setError(t("auto.durationInvalid"));
      return;
    }
    const keep = Number.parseInt(autoBackupKeep.trim(), 10);
    if (!/^\d+$/.test(autoBackupKeep.trim()) || keep < 1 || keep > 50) {
      setError(t("backup.keepInvalid"));
      return;
    }
    if (autoBackupEnabled && !autoBackupFolder.trim()) {
      setError(t("backup.folderRequired"));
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
        accent,
        density,
        textSize,
        highContrast,
        autoclickerIntervalMs: milliseconds,
        autoclickerTarget: autoTarget,
        autoclickerPointX: pointX,
        autoclickerPointY: pointY,
        autoclickerDurationSeconds: durationSeconds,
        shortcuts,
        clearClipboardAfterSave: clearClipboard,
        autoBackupEnabled,
        autoBackupFolder: autoBackupFolder.trim(),
        autoBackupKeep: keep,
        trayEnabled,
        startMinimized,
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
      setAccent(saved.accent);
      setDensity(saved.density);
      setTextSize(saved.textSize);
      setHighContrast(saved.highContrast);
      setAutoInterval(String(saved.autoclickerIntervalMs));
      setAutoTarget(saved.autoclickerTarget);
      setAutoPointX(String(saved.autoclickerPointX));
      setAutoPointY(String(saved.autoclickerPointY));
      setAutoDuration(String(saved.autoclickerDurationSeconds));
      setShortcuts(saved.shortcuts ?? DEFAULT_KEYBINDINGS);
      setClearClipboard(Boolean(saved.clearClipboardAfterSave));
      setAutoBackupEnabled(Boolean(saved.autoBackupEnabled));
      setAutoBackupFolder(saved.autoBackupFolder ?? "");
      setAutoBackupKeep(String(saved.autoBackupKeep ?? 10));
      setTrayEnabled(Boolean(saved.trayEnabled));
      setStartMinimized(Boolean(saved.startMinimized));
      if (autoStatus?.running) {
        try {
          setAutoStatus(
            await bridge.setAutoClicker(
              true,
              saved.autoclickerIntervalMs,
              saved.autoclickerTarget,
              saved.autoclickerPointX,
              saved.autoclickerPointY,
              saved.autoclickerDurationSeconds,
            ),
          );
        } catch {
          // A live auto clicker change is best effort; the saved settings still apply later.
        }
      }
      try {
        setAutoStatus(await bridge.getAutoClickerStatus());
      } catch {
        // The saved hotkey still applies on the next start.
      }
      onSaved(saved);
      onNotify("success", t("settings.saved"));
    } catch (caught) {
      setError(describeError(caught, t));
    } finally {
      setBusy(false);
    }
  }

  async function pickBackupFolder() {
    try {
      const folder = await chooseBackupFolder();
      if (folder) {
        setAutoBackupFolder(folder);
      }
    } catch (caught) {
      onNotify("error", describeError(caught, t));
    }
  }

  async function clearAvatarCache() {
    setAvatarBusy(true);
    try {
      await bridge.clearAvatarCache();
      onNotify("success", t("settings.avatarCacheCleared"));
    } catch (caught) {
      onNotify("error", describeError(caught, t));
    } finally {
      setAvatarBusy(false);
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
    if (!installPrompt?.downloadUrl) {
      return;
    }
    try {
      await bridge.openExternalLink(installPrompt.downloadUrl);
      setInstallPrompt(null);
    } catch (caught) {
      onNotify("error", describeError(caught, t));
    }
  }

  return (
    <div className="mx-auto flex w-full max-w-2xl flex-col gap-4">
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
                  <option value="es">{t("settings.languageEs")}</option>
                  <option value="pt">{t("settings.languagePt")}</option>
                  <option value="fr">{t("settings.languageFr")}</option>
                </select>
              </div>
            </div>
            <div className="grid grid-cols-1 gap-4 sm:grid-cols-3">
              <div className="field">
                <label className="field-label" htmlFor="settings-accent">
                  {t("settings.accent")}
                </label>
                <select
                  id="settings-accent"
                  className="select"
                  value={accent}
                  onChange={(event) => setAccent(event.target.value)}
                >
                  <option value="amber">{t("settings.accentAmber")}</option>
                  <option value="blue">{t("settings.accentBlue")}</option>
                  <option value="green">{t("settings.accentGreen")}</option>
                  <option value="violet">{t("settings.accentViolet")}</option>
                </select>
              </div>
              <div className="field">
                <label className="field-label" htmlFor="settings-density">
                  {t("settings.density")}
                </label>
                <select
                  id="settings-density"
                  className="select"
                  value={density}
                  onChange={(event) => setDensity(event.target.value)}
                >
                  <option value="comfortable">{t("settings.densityComfortable")}</option>
                  <option value="compact">{t("settings.densityCompact")}</option>
                </select>
              </div>
              <div className="field">
                <label className="field-label" htmlFor="settings-text-size">
                  {t("settings.textSize")}
                </label>
                <select
                  id="settings-text-size"
                  className="select"
                  value={textSize}
                  onChange={(event) => setTextSize(event.target.value)}
                >
                  <option value="normal">{t("settings.textSizeNormal")}</option>
                  <option value="large">{t("settings.textSizeLarge")}</option>
                </select>
              </div>
            </div>
            <label className="checkbox-row">
              <input
                type="checkbox"
                checked={highContrast}
                onChange={(event) => setHighContrast(event.target.checked)}
              />
              <span>
                <span className="block text-sm font-medium">{t("settings.highContrast")}</span>
                <span className="block text-xs text-muted">
                  {t("settings.highContrastHint")}
                </span>
              </span>
            </label>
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
          <div className="flex flex-col gap-4 p-4">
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

        <section className="panel" aria-labelledby="settings-auto-heading">
          <div className="panel-header">
            <h2 id="settings-auto-heading" className="panel-title">
              {t("auto.title")}
            </h2>
          </div>
          <div className="flex flex-col gap-4 p-4">
            <div className="auto-howto">
              <p className="auto-howto-title">{t("auto.howTitle")}</p>
              <div className="auto-step">
                <span className="auto-step-num">1</span>
                <span>{t("auto.step1")}</span>
              </div>
              <div className="auto-step">
                <span className="auto-step-num">2</span>
                <span>{t("auto.step2")}</span>
              </div>
              <div className="auto-keycallout">
                <span className="auto-keycallout-label">{t("auto.toggleKey")}</span>
                <KeyCombo combo={autoHotkey} platform={platform} size="lg" />
              </div>
              <div className="auto-step">
                <span className="auto-step-num">3</span>
                <span>{t("auto.step3")}</span>
              </div>
            </div>
            {autoStatus && !autoStatus.available ? (
              <Notice kind="info">{t("auto.unavailable")}</Notice>
            ) : null}
            {autoStatus?.available && !autoStatus.hotkeyRegistered ? (
              <Notice kind="warning">{t("auto.hotkeyUnavailable")}</Notice>
            ) : null}
            <div className="flex flex-wrap items-center gap-2">
              <button
                type="button"
                className={`btn ${autoStatus?.running ? "btn-danger" : "btn-primary"}`}
                onClick={() => void toggleAutoClicker()}
                disabled={autoBusy || !autoStatus?.available}
                aria-pressed={autoStatus?.running ?? false}
              >
                {autoBusy ? <Spinner /> : null}
                {autoStatus?.running ? t("auto.turnOff") : t("auto.turnOn")}
              </button>
              <span className={`badge ${autoStatus?.running ? "badge-healthy" : "badge-neutral"}`}>
                {autoStatus?.running ? t("auto.running") : t("auto.stopped")}
              </span>
            </div>
            <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
              <div className="field">
                <label className="field-label" htmlFor="settings-auto-target">
                  {t("auto.target")}
                </label>
                <select
                  id="settings-auto-target"
                  className="select"
                  value={autoTarget}
                  onChange={(event) => setAutoTarget(event.target.value as AutoClickerTarget)}
                >
                  <option value="roblox_windows">{t("auto.targetWindows")}</option>
                  <option value="roblox_windows_point">{t("auto.targetWindowsPoint")}</option>
                  <option value="screen_center">{t("auto.targetScreen")}</option>
                  <option value="screen_point">{t("auto.targetScreenPoint")}</option>
                </select>
              </div>
              <div className="field">
                <label className="field-label" htmlFor="settings-auto-interval">
                  {t("auto.interval")}
                </label>
                <input
                  id="settings-auto-interval"
                  className="input"
                  type="number"
                  min={1}
                  max={5000}
                  step={1}
                  value={autoInterval}
                  onChange={(event) => setAutoInterval(event.target.value)}
                />
                <p className="field-hint">{t("auto.intervalHint")}</p>
              </div>
              <div className="field">
                <label className="field-label" htmlFor="settings-auto-duration">
                  {t("auto.duration")}
                </label>
                <input
                  id="settings-auto-duration"
                  className="input"
                  type="number"
                  min={0}
                  max={3600}
                  step={5}
                  value={autoDuration}
                  onChange={(event) => setAutoDuration(event.target.value)}
                />
                <p className="field-hint">{t("auto.durationHint")}</p>
              </div>
            </div>
            {autoTarget === "roblox_windows_point" || autoTarget === "screen_point" ? (
              <div className="flex flex-col gap-2">
                <div className="grid grid-cols-2 gap-4">
                  <div className="field">
                    <label className="field-label" htmlFor="settings-auto-point-x">
                      {t(autoTarget === "roblox_windows_point" ? "auto.pointXPercent" : "auto.pointXPixels")}
                    </label>
                    <input
                      id="settings-auto-point-x"
                      className="input"
                      type="number"
                      min={0}
                      max={autoPointLimit}
                      value={autoPointX}
                      onChange={(event) => setAutoPointX(event.target.value)}
                    />
                  </div>
                  <div className="field">
                    <label className="field-label" htmlFor="settings-auto-point-y">
                      {t(autoTarget === "roblox_windows_point" ? "auto.pointYPercent" : "auto.pointYPixels")}
                    </label>
                    <input
                      id="settings-auto-point-y"
                      className="input"
                      type="number"
                      min={0}
                      max={autoPointLimit}
                      value={autoPointY}
                      onChange={(event) => setAutoPointY(event.target.value)}
                    />
                  </div>
                </div>
                <p className="field-hint">
                  {t(autoTarget === "roblox_windows_point" ? "auto.pointHintWindow" : "auto.pointHintScreen")}
                </p>
              </div>
            ) : null}
          </div>
        </section>

        <section className="panel" aria-labelledby="settings-accounts-heading">
          <div className="panel-header">
            <h2 id="settings-accounts-heading" className="panel-title">
              {t("settings.privacy")}
            </h2>
          </div>
          <div className="flex flex-col gap-4 p-4">
            <label className="checkbox-row">
              <input
                type="checkbox"
                checked={clearClipboard}
                onChange={(event) => setClearClipboard(event.target.checked)}
              />
              <span>
                <span className="block text-sm font-medium">{t("settings.clearClipboard")}</span>
                <span className="block text-xs text-muted">
                  {t("settings.clearClipboardHint")}
                </span>
              </span>
            </label>
            <div className="flex flex-wrap items-center gap-2">
              <button
                type="button"
                className="btn btn-sm"
                onClick={() => void clearAvatarCache()}
                disabled={avatarBusy}
              >
                {avatarBusy ? <Spinner /> : null}
                {t("settings.clearAvatarCache")}
              </button>
              <span className="text-xs text-muted">{t("settings.clearAvatarCacheHint")}</span>
            </div>
          </div>
        </section>

        <section className="panel" aria-labelledby="settings-backup-heading">
          <div className="panel-header">
            <h2 id="settings-backup-heading" className="panel-title">
              {t("backup.autoTitle")}
            </h2>
          </div>
          <div className="flex flex-col gap-4 p-4">
            <label className="checkbox-row">
              <input
                type="checkbox"
                checked={autoBackupEnabled}
                onChange={(event) => setAutoBackupEnabled(event.target.checked)}
              />
              <span>
                <span className="block text-sm font-medium">{t("backup.autoEnable")}</span>
                <span className="block text-xs text-muted">{t("backup.autoEnableHint")}</span>
              </span>
            </label>
            <div className="field">
              <label className="field-label" htmlFor="settings-backup-folder">
                {t("backup.autoFolder")}
              </label>
              <div className="flex flex-wrap items-center gap-2">
                <input
                  id="settings-backup-folder"
                  className="input font-mono"
                  value={autoBackupFolder}
                  onChange={(event) => setAutoBackupFolder(event.target.value)}
                  autoComplete="off"
                  spellCheck={false}
                />
                <button type="button" className="btn btn-sm" onClick={() => void pickBackupFolder()}>
                  {t("backup.chooseFolder")}
                </button>
              </div>
              <p className="field-hint">{t("backup.autoFolderHint")}</p>
            </div>
            <div className="field max-w-[200px]">
              <label className="field-label" htmlFor="settings-backup-keep">
                {t("backup.autoKeep")}
              </label>
              <input
                id="settings-backup-keep"
                className="input"
                type="number"
                min={1}
                max={50}
                step={1}
                value={autoBackupKeep}
                onChange={(event) => setAutoBackupKeep(event.target.value)}
              />
              <p className="field-hint">{t("backup.autoKeepHint")}</p>
            </div>
          </div>
        </section>

        <section className="panel" aria-labelledby="settings-desktop-heading">
          <div className="panel-header">
            <h2 id="settings-desktop-heading" className="panel-title">
              {t("settings.desktop")}
            </h2>
          </div>
          <div className="flex flex-col gap-4 p-4">
            <label className="checkbox-row">
              <input
                type="checkbox"
                checked={trayEnabled}
                onChange={(event) => setTrayEnabled(event.target.checked)}
              />
              <span>
                <span className="block text-sm font-medium">{t("settings.tray")}</span>
                <span className="block text-xs text-muted">{t("settings.trayHint")}</span>
              </span>
            </label>
            <label className="checkbox-row">
              <input
                type="checkbox"
                checked={startMinimized}
                disabled={!trayEnabled}
                onChange={(event) => setStartMinimized(event.target.checked)}
              />
              <span>
                <span className="block text-sm font-medium">{t("settings.startMinimized")}</span>
                <span className="block text-xs text-muted">
                  {t("settings.startMinimizedHint")}
                </span>
              </span>
            </label>
          </div>
        </section>

        <section className="panel" aria-labelledby="settings-shortcuts-heading">
          <div className="panel-header">
            <h2 id="settings-shortcuts-heading" className="panel-title">
              {t("shortcuts.section")}
            </h2>
          </div>
          <div className="flex flex-col gap-4 p-4">
            <p className="text-xs text-muted">{t("shortcuts.sectionHint")}</p>
            {shortcutError ? <Notice kind="error">{shortcutError}</Notice> : null}
            <ul className="shortcut-list">
              {SHORTCUT_ROWS.map(({ action, labelKey, scope }) => (
                <li key={action} className="shortcut-row">
                  <div className="min-w-0">
                    <span className="shortcut-label">{t(labelKey)}</span>
                    {scope === "global" ? (
                      <span className="shortcut-note">{t("shortcuts.autoClickerNote")}</span>
                    ) : null}
                  </div>
                  <div className="shortcut-controls">
                    {recording === action ? (
                      <span className="shortcut-recording" role="status">
                        {t("shortcuts.recording")}
                      </span>
                    ) : (
                      <KeyCombo combo={shortcuts[action]} platform={platform} size="md" />
                    )}
                    <button
                      type="button"
                      className="btn btn-sm"
                      onClick={() => {
                        setShortcutError(null);
                        setRecording(recording === action ? null : action);
                      }}
                    >
                      {recording === action ? t("app.cancel") : t("shortcuts.change")}
                    </button>
                  </div>
                </li>
              ))}
            </ul>
            {recording ? <p className="field-hint">{t("shortcuts.recordingHint")}</p> : null}
            <div>
              <button
                type="button"
                className="btn btn-sm"
                onClick={() => {
                  setShortcuts(DEFAULT_KEYBINDINGS);
                  setRecording(null);
                  setShortcutError(null);
                }}
              >
                {t("shortcuts.reset")}
              </button>
            </div>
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
        <div className="flex flex-col gap-4 p-4">
          <p className="text-xs text-muted">
            {t("updates.installed")}: {appVersion}
          </p>
          <p className="text-xs text-muted">{t("settings.updatesHint")}</p>

          <label className="checkbox-row">
            <input
              type="checkbox"
              checked={checkUpdates}
              onChange={(event) => {
                const next = event.target.checked;
                setCheckUpdates(next);
                void (async () => {
                  try {
                    const saved = await bridge.updateSettings({
                      ...settings,
                      checkUpdates: next,
                    });
                    onSaved(saved);
                  } catch (caught) {
                    setCheckUpdates(!next);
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
                  <button type="button" className="btn btn-sm btn-primary" onClick={() => setInstallPrompt(updateInfo)}>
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

      {installPrompt ? (
        <UpdateInstallModal
          currentVersion={installPrompt.currentVersion}
          latestVersion={installPrompt.latestVersion ?? ""}
          notes={installPrompt.releaseNotes}
          onConfirm={() => void openDownload()}
          onClose={() => setInstallPrompt(null)}
        />
      ) : null}
    </div>
  );
}