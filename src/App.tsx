import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type ComponentType,
  type CSSProperties,
} from "react";

import { BridgeError, bridge } from "./bridge";
import {
  IconAccounts,
  IconBackup,
  IconCheck,
  IconClients,
  IconDashboard,
  IconDiagnostics,
  IconGames,
  IconInfo,
  IconLock,
  IconSettings,
  IconShield,
  IconUpdates,
  IconX,
  type IconProps,
} from "./components/icons";
import { CommandPalette, ShortcutsModal } from "./components/CommandPalette";
import { NotificationBell, type DisconnectNotice } from "./components/NotificationBell";
import { OnboardingModal } from "./components/OnboardingModal";
import { UpdateInstallModal, WhatsNewModal } from "./components/UpdateModals";
import { RecoveryKeyModal } from "./components/RecoveryKeyModal";
import { SecurityQuestionsModal } from "./components/SecurityQuestionsModal";
import { UpdateKeyModal } from "./components/modals";
import { PlaySheet } from "./components/PlaySheet";
import { ConfirmModal, KeyCombo, Notice, Spinner } from "./components/ui";
import { displayNameOf } from "./format";
import {
  DEFAULT_KEYBINDINGS,
  bindingHasCommandModifier,
  matchesBinding,
} from "./shortcuts";
import {
  I18nProvider,
  describeError,
  normalizeLanguage,
  useT,
  type Language,
  type TranslationKey,
} from "./i18n";
import type {
  AccountSummary,
  AppSettings,
  AutoClickerStatus,
  CapabilityReport,
  GameLibraryData,
  LaunchRequest,
  LibraryGame,
  UpdateCheck,
  ViewKey,
} from "./types";
import { AccountsView } from "./views/AccountsView";
import { BackupView } from "./views/BackupView";
import { ClientsView } from "./views/ClientsView";
import { DashboardView } from "./views/DashboardView";
import { DiagnosticsView } from "./views/DiagnosticsView";
import { GamesView } from "./views/GamesView";
import { LockScreen } from "./views/LockScreen";
import { SafetyView } from "./views/SafetyView";
import { SettingsView } from "./views/SettingsView";
import { UpdatesView } from "./views/UpdatesView";
import { usePresence } from "./usePresence";

const DEFAULT_SETTINGS: AppSettings = {
  theme: "system",
  language: "en",
  launcherCommand: "",
  confirmBeforeLaunch: true,
  reducedMotion: false,
  clientRefreshSeconds: 2,
  multiInstance: false,
  lowEndMode: false,
  simpleMode: true,
  autoLockMinutes: 15,
  lockOnMinimize: false,
  checkUpdates: true,
  skippedUpdateVersion: "",
  lastSeenVersion: "",
  noLoginPlayed: false,
  lastPlayedGame: null,
  accent: "amber",
  density: "comfortable",
  textSize: "normal",
  highContrast: false,
  autoclickerIntervalMs: 1,
  autoclickerTarget: "roblox_windows",
  autoclickerPointX: 50,
  autoclickerPointY: 50,
  autoclickerDurationSeconds: 0,
  shortcuts: DEFAULT_KEYBINDINGS,
  clearClipboardAfterSave: false,
  autoBackupEnabled: false,
  autoBackupFolder: "",
  autoBackupKeep: 10,
  trayEnabled: false,
  startMinimized: false,
};

const EMPTY_LIBRARY: GameLibraryData = {
  favorites: [],
  recent: [],
  savedPlaces: [],
  favoriteServers: [],
  lastServers: [],
};

interface NavItem {
  key: ViewKey;
  labelKey: TranslationKey;
  subtitleKey: TranslationKey;
  Icon: ComponentType<IconProps>;
  accent: string;
}

const PRIMARY_NAV_ITEMS: NavItem[] = [
  {
    key: "dashboard",
    labelKey: "nav.dashboard",
    subtitleKey: "view.dashboard.subtitle",
    Icon: IconDashboard,
    accent: "#f59e0b",
  },
  {
    key: "accounts",
    labelKey: "nav.accounts",
    subtitleKey: "view.accounts.subtitle",
    Icon: IconAccounts,
    accent: "#3b82f6",
  },
  {
    key: "games",
    labelKey: "nav.games",
    subtitleKey: "view.games.subtitle",
    Icon: IconGames,
    accent: "#22c55e",
  },
  {
    key: "clients",
    labelKey: "nav.clients",
    subtitleKey: "view.clients.subtitle",
    Icon: IconClients,
    accent: "#a855f7",
  },
];

const MORE_NAV_ITEMS: NavItem[] = [
  {
    key: "backup",
    labelKey: "nav.backup",
    subtitleKey: "view.backup.subtitle",
    Icon: IconBackup,
    accent: "#14b8a6",
  },
  {
    key: "settings",
    labelKey: "nav.settings",
    subtitleKey: "view.settings.subtitle",
    Icon: IconSettings,
    accent: "#94a3b8",
  },
  {
    key: "safety",
    labelKey: "nav.safety",
    subtitleKey: "view.safety.subtitle",
    Icon: IconShield,
    accent: "#fb923c",
  },
  {
    key: "updates",
    labelKey: "nav.updates",
    subtitleKey: "view.updates.subtitle",
    Icon: IconUpdates,
    accent: "#38bdf8",
  },
  {
    key: "diagnostics",
    labelKey: "nav.diagnostics",
    subtitleKey: "view.diagnostics.subtitle",
    Icon: IconDiagnostics,
    accent: "#ec4899",
  },
];

const NAV_ITEMS = [...PRIMARY_NAV_ITEMS, ...MORE_NAV_ITEMS];

type Phase = "loading" | "fatal" | "lock" | "ready";

type ToastKind = "success" | "error" | "info";

interface ToastItem {
  id: number;
  kind: ToastKind;
  message: string;
}

interface AppContentProps {
  onLanguageChange: (language: Language) => void;
}

const ONBOARDING_STORAGE_KEY = "althive.onboarding.v1";

function hasSeenOnboarding(): boolean {
  try {
    return window.localStorage.getItem(ONBOARDING_STORAGE_KEY) === "1";
  } catch {
    return false;
  }
}

/** Compares version tags without caring about a leading `v`. */
function normalizeVersion(version: string): string {
  return version.trim().replace(/^v/i, "");
}

interface PlaySheetState {
  game: LibraryGame | null;
  account: AccountSummary | null;
}

function AppContent({ onLanguageChange }: AppContentProps) {
  const { t } = useT();
  const [phase, setPhase] = useState<Phase>("loading");
  const [reloadToken, setReloadToken] = useState(0);
  const [bootstrapError, setBootstrapError] = useState<unknown>(null);
  const [vaultExists, setVaultExists] = useState(false);
  const [vaultBusy, setVaultBusy] = useState(false);
  const [vaultError, setVaultError] = useState<unknown>(null);
  const [unlockFailures, setUnlockFailures] = useState(0);
  // Holds the just-entered passphrase only until the setup modal closes.
  const [securitySetup, setSecuritySetup] = useState<{ password: string; created: boolean } | null>(
    null,
  );
  // One-time recovery code shown after creation; the security prompt follows it.
  const [recoverySetup, setRecoverySetup] = useState<{ code: string; onboarding: boolean } | null>(
    null,
  );
  const pendingSecuritySetup = useRef<{ password: string; created: boolean } | null>(null);
  const [autoStatus, setAutoStatus] = useState<AutoClickerStatus | null>(null);
  const [safetyOpen, setSafetyOpen] = useState(false);

  const [settings, setSettings] = useState<AppSettings>(DEFAULT_SETTINGS);
  const [capabilities, setCapabilities] = useState<CapabilityReport | null>(null);
  const [accounts, setAccounts] = useState<AccountSummary[]>([]);
  const [library, setLibrary] = useState<GameLibraryData>(EMPTY_LIBRARY);
  const [activeView, setActiveView] = useState<ViewKey>("dashboard");
  const [addAccountSignal, setAddAccountSignal] = useState(0);
  const [focusSearchSignal, setFocusSearchSignal] = useState(0);
  const [showShortcuts, setShowShortcuts] = useState(false);
  const [showPalette, setShowPalette] = useState(false);
  const [onboardingSeen, setOnboardingSeen] = useState(hasSeenOnboarding);
  const [onboardingOpen, setOnboardingOpen] = useState(false);
  const [onboardingDismissed, setOnboardingDismissed] = useState(false);

  const [toasts, setToasts] = useState<ToastItem[]>([]);
  const toastSequence = useRef(0);
  const toastTimers = useRef<number[]>([]);
  const [notifications, setNotifications] = useState<DisconnectNotice[]>([]);
  const noticeSequence = useRef(0);
  const [launchConfirm, setLaunchConfirm] = useState<LaunchRequest | null>(null);
  const [launching, setLaunching] = useState(false);

  const [playSheet, setPlaySheet] = useState<PlaySheetState | null>(null);
  const [keyAccount, setKeyAccount] = useState<AccountSummary | null>(null);
  const [updateInfo, setUpdateInfo] = useState<UpdateCheck | null>(null);
  const [updateDismissed, setUpdateDismissed] = useState(false);
  const [installPrompt, setInstallPrompt] = useState<UpdateCheck | null>(null);
  const [whatsNew, setWhatsNew] = useState<{
    version: string;
    previousVersion: string;
    notes: string | null;
  } | null>(null);

  // Latest settings for event handlers that must not resubscribe on every change.
  const settingsRef = useRef(settings);
  useEffect(() => {
    settingsRef.current = settings;
  }, [settings]);

  // Resolve "system" to a real theme in JavaScript so the CSS has one light palette.
  useEffect(() => {
    const root = document.documentElement;
    if (settings.theme !== "system") {
      root.dataset.theme = settings.theme;
      return;
    }
    const media = window.matchMedia?.("(prefers-color-scheme: light)");
    const apply = () => {
      root.dataset.theme = media?.matches ? "light" : "dark";
    };
    apply();
    if (!media) {
      return;
    }
    media.addEventListener?.("change", apply);
    return () => media.removeEventListener?.("change", apply);
  }, [settings.theme]);

  useEffect(() => {
    const root = document.documentElement;
    root.dataset.reducedMotion = settings.reducedMotion ? "true" : "false";
    root.dataset.accent = settings.accent;
    root.dataset.density = settings.density;
    root.dataset.textSize = settings.textSize;
    root.dataset.contrast = settings.highContrast ? "high" : "normal";
    root.lang = normalizeLanguage(settings.language);
  }, [settings]);

  useEffect(() => {
    const timers = toastTimers.current;
    return () => {
      for (const timer of timers) {
        window.clearTimeout(timer);
      }
    };
  }, []);

  useEffect(() => {
    let cancelled = false;

    async function load() {
      try {
        const state = await bridge.bootstrap();
        if (cancelled) {
          return;
        }
        setSettings(state.settings);
        onLanguageChange(normalizeLanguage(state.settings.language));
        setCapabilities(state.capabilities);
        setVaultExists(state.vaultExists);
        // A new app version records itself and shows a short summary once.
        const previousVersion = (state.settings.lastSeenVersion ?? "").trim();
        const currentVersion = state.capabilities.appVersion;
        if (normalizeVersion(previousVersion) !== normalizeVersion(currentVersion)) {
          // Existing vaults have no saved version yet; new installs stay quiet.
          if (previousVersion !== "" || state.vaultExists) {
            setWhatsNew({ version: currentVersion, previousVersion, notes: null });
          }
          void bridge
            .updateSettings({ ...state.settings, lastSeenVersion: currentVersion })
            .then((saved) => {
              if (!cancelled) {
                setSettings((current) => ({
                  ...current,
                  lastSeenVersion: saved.lastSeenVersion,
                }));
              }
            })
            .catch(() => undefined);
          if (state.settings.checkUpdates) {
            void bridge
              .checkForUpdates()
              .then((result) => {
                if (
                  !cancelled &&
                  result.releaseNotes &&
                  result.latestVersion &&
                  normalizeVersion(result.latestVersion) === normalizeVersion(currentVersion)
                ) {
                  setWhatsNew((existing) =>
                    existing && existing.version === currentVersion
                      ? { ...existing, notes: result.releaseNotes }
                      : existing,
                  );
                }
              })
              .catch(() => undefined);
          }
        }
        if (state.unlocked) {
          const [nextAccounts, nextLibrary] = await Promise.all([
            bridge.listAccounts(),
            bridge.getLibrary(),
          ]);
          if (cancelled) {
            return;
          }
          setAccounts(nextAccounts);
          setLibrary(nextLibrary);
          setPhase("ready");
        } else {
          setPhase("lock");
        }
      } catch (caught) {
        if (!cancelled) {
          setBootstrapError(caught);
          setPhase("fatal");
        }
      }
    }

    void load();
    return () => {
      cancelled = true;
    };
  }, [onLanguageChange, reloadToken]);

  const notify = useCallback((kind: ToastKind, message: string) => {
    const id = ++toastSequence.current;
    setToasts((previous) => [...previous, { id, kind, message }]);
    const timer = window.setTimeout(() => {
      setToasts((previous) => previous.filter((toast) => toast.id !== id));
    }, 4500);
    toastTimers.current.push(timer);
  }, []);

  const dismissToast = useCallback((id: number) => {
    setToasts((previous) => previous.filter((toast) => toast.id !== id));
  }, []);

  const handleDisconnect = useCallback((account: AccountSummary) => {
    const id = ++noticeSequence.current;
    setNotifications((previous) =>
      [
        {
          id,
          userId: account.userId,
          name: displayNameOf(account),
          username: account.username,
          at: Date.now(),
          read: false,
        },
        ...previous,
      ].slice(0, 30),
    );
  }, []);

  // One shared presence poll feeds My accounts, Home, and the disconnect bell.
  const presence = usePresence(accounts, handleDisconnect);

  const promptSecurityQuestions = useCallback(async (password: string, created: boolean) => {
    if (created) {
      // A new vault never has questions yet, so always show the setup right away.
      setSecuritySetup({ password, created: true });
      return;
    }
    try {
      const status = await bridge.getRecoveryStatus();
      if (!status.configured) {
        setSecuritySetup({ password, created: false });
      }
    } catch {
      // The prompt is a convenience; unlock must not fail if the status cannot load.
    }
  }, []);

  const handleVaultSubmit = useCallback(
    async (password: string) => {
      setVaultBusy(true);
      setVaultError(null);
      const creating = !vaultExists;
      try {
        let nextAccounts: AccountSummary[];
        let recoveryCode: string | null = null;
        if (creating) {
          const created = await bridge.createVault(password);
          nextAccounts = created.accounts;
          recoveryCode = created.recoveryCode;
        } else {
          nextAccounts = await bridge.unlockVault(password);
        }
        let nextLibrary = EMPTY_LIBRARY;
        try {
          nextLibrary = await bridge.getLibrary();
        } catch {
          nextLibrary = EMPTY_LIBRARY;
        }
        setAccounts(nextAccounts);
        setLibrary(nextLibrary);
        setVaultExists(true);
        setActiveView("dashboard");
        setUnlockFailures(0);
        setPhase("ready");
        if (recoveryCode) {
          pendingSecuritySetup.current = { password, created: true };
          setRecoverySetup({ code: recoveryCode, onboarding: true });
        } else {
          void promptSecurityQuestions(password, creating);
        }
      } catch (caught) {
        setVaultError(caught);
        if (!creating) {
          setUnlockFailures((count) => count + 1);
        }
      } finally {
        setVaultBusy(false);
      }
    },
    [promptSecurityQuestions, vaultExists],
  );

  const handleVaultRecovered = useCallback(async (recovered: AccountSummary[]) => {
    let nextLibrary = EMPTY_LIBRARY;
    try {
      nextLibrary = await bridge.getLibrary();
    } catch {
      // The library is optional; keep the empty one if it fails to load.
    }
    setAccounts(recovered);
    setLibrary(nextLibrary);
    setVaultExists(true);
    setVaultError(null);
    setUnlockFailures(0);
    setActiveView("dashboard");
    setPhase("ready");
  }, []);

  const lockVault = useCallback(async () => {
    try {
      await bridge.lockVault();
      setAccounts([]);
      setLibrary(EMPTY_LIBRARY);
      setLaunchConfirm(null);
      setVaultError(null);
      setPlaySheet(null);
      setKeyAccount(null);
      setOnboardingOpen(false);
      setNotifications([]);
      setSafetyOpen(false);
      setSecuritySetup(null);
      setRecoverySetup(null);
      pendingSecuritySetup.current = null;
      setUnlockFailures(0);
      setActiveView("dashboard");
      setPhase("lock");
    } catch (caught) {
      notify("error", describeError(caught, t));
    }
  }, [notify, t]);

  // The tray menu can lock the vault from the backend; mirror it in the UI.
  useEffect(() => {
    if (phase !== "ready" || !("__TAURI_INTERNALS__" in window)) {
      return;
    }
    let cancelled = false;
    let unlisten: (() => void) | undefined;
    void import("@tauri-apps/api/event")
      .then(({ listen }) => listen("vault-locked", () => void lockVault()))
      .then((stop) => {
        if (cancelled) {
          stop();
        } else {
          unlisten = stop;
        }
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, [phase, lockVault]);

  const handleRecoverFromBackup = useCallback(
    async (password: string) => {
      setVaultBusy(true);
      setVaultError(null);
      try {
        const recovered = await bridge.recoverVaultFromBackup(password);
        await handleVaultRecovered(recovered);
      } catch (caught) {
        setVaultError(caught);
      } finally {
        setVaultBusy(false);
      }
    },
    [handleVaultRecovered],
  );

  // Idle auto-lock; the passphrase plus Argon2id remain the real defense.
  useEffect(() => {
    if (phase !== "ready" || settings.autoLockMinutes <= 0) {
      return;
    }
    let timer: number | undefined;
    const schedule = () => {
      if (timer !== undefined) {
        window.clearTimeout(timer);
      }
      timer = window.setTimeout(() => void lockVault(), settings.autoLockMinutes * 60_000);
    };
    window.addEventListener("pointerdown", schedule);
    window.addEventListener("keydown", schedule);
    schedule();
    return () => {
      if (timer !== undefined) {
        window.clearTimeout(timer);
      }
      window.removeEventListener("pointerdown", schedule);
      window.removeEventListener("keydown", schedule);
    };
  }, [phase, settings.autoLockMinutes, lockVault]);

  // Lock on minimize or screen lock where the webview reports hidden.
  // True OS sleep detection needs a platform hook; visibility changes are
  // the portable best effort and the idle timer remains the fallback.
  useEffect(() => {
    if (phase !== "ready") {
      return;
    }
    const onVisibility = () => {
      if (document.hidden && settingsRef.current.lockOnMinimize) {
        void lockVault();
      }
    };
    document.addEventListener("visibilitychange", onVisibility);
    return () => {
      document.removeEventListener("visibilitychange", onVisibility);
    };
  }, [phase, lockVault]);

  // The global hotkey can toggle the clicker while AltHive is in the background.
  useEffect(() => {
    if (phase !== "ready") {
      return;
    }
    let cancelled = false;
    const load = () => {
      bridge
        .getAutoClickerStatus()
        .then((status) => {
          if (!cancelled) {
            setAutoStatus(status);
          }
        })
        .catch(() => undefined);
    };
    load();
    const timer = window.setInterval(load, 1000);
    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, [phase]);

  // One explicit update check per session when the user allows it.
  useEffect(() => {
    if (phase !== "ready" || !settings.checkUpdates) {
      return;
    }
    let cancelled = false;
    bridge
      .checkForUpdates()
      .then((result) => {
        if (!cancelled && result.updateAvailable) {
          setUpdateInfo(result);
        }
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [phase, settings.checkUpdates]);

  const handleSettingsSaved = useCallback(
    (next: AppSettings) => {
      setSettings(next);
      onLanguageChange(normalizeLanguage(next.language));
    },
    [onLanguageChange],
  );

  // In-app keyboard shortcuts; global OS shortcuts stay limited to the auto clicker.
  useEffect(() => {
    if (phase !== "ready") {
      return;
    }
    function onKeyDown(event: KeyboardEvent) {
      const bindings = settingsRef.current.shortcuts ?? DEFAULT_KEYBINDINGS;
      const target = event.target as HTMLElement | null;
      const tag = target?.tagName?.toLowerCase();
      const typing =
        tag === "input" ||
        tag === "textarea" ||
        tag === "select" ||
        target?.isContentEditable === true;
      const dialogOpen = document.querySelector("dialog[open]") !== null;
      const trigger = (binding: string, action: () => void): boolean => {
        if (!matchesBinding(binding, event)) {
          return false;
        }
        if (!bindingHasCommandModifier(binding) && (typing || dialogOpen)) {
          return false;
        }
        event.preventDefault();
        action();
        return true;
      };
      if (trigger(bindings.commandPalette, () => setShowPalette(true))) {
        return;
      }
      if (
        trigger(bindings.searchAccounts, () => {
          setActiveView("accounts");
          setFocusSearchSignal((value) => value + 1);
        })
      ) {
        return;
      }
      if (trigger(bindings.lockVault, () => void lockVault())) {
        return;
      }
      trigger(bindings.showShortcuts, () => setShowShortcuts(true));
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [phase, lockVault]);

  const openAddAccount = useCallback(() => {
    setActiveView("accounts");
    setAddAccountSignal((value) => value + 1);
  }, []);

  const navigateTo = useCallback((view: ViewKey) => {
    if (view === "accounts") {
      setAddAccountSignal(0);
    }
    setActiveView(view);
  }, []);

  const openPlaySheet = useCallback((game: LibraryGame | null, account: AccountSummary | null) => {
    setPlaySheet({ game, account });
  }, []);

  const handleOpenInRoblox = useCallback(
    async (placeId: number | null) => {
      try {
        await bridge.openInRoblox(placeId);
        notify("success", t("play.opened"));
        try {
          setSettings(await bridge.getSettings());
        } catch {
          // The onboarding flag is cosmetic; a failed refresh must not hide success.
        }
      } catch (caught) {
        notify("error", describeError(caught, t));
      }
    },
    [notify, t],
  );

  const executeLaunch = useCallback(
    async (request: LaunchRequest) => {
      if (launching) {
        return;
      }
      setLaunching(true);
      try {
        const result = await bridge.launchGame(request.userId, request.target);
        setAccounts((previous) =>
          previous.map((account) =>
            account.userId === result.account.userId ? result.account : account,
          ),
        );
        if (result.warning) {
          notify("info", t("accounts.lowEndWarning"));
        }
        if (request.game) {
          try {
            await bridge.recordRecent(request.game);
            setLibrary(await bridge.getLibrary());
          } catch {
            // Recent-game bookkeeping must not hide a successful launch.
          }
          try {
            await bridge.recordLastPlayed(request.userId, request.game);
            setSettings(await bridge.getSettings());
          } catch {
            // Play-again bookkeeping is best effort.
          }
        }
        notify("success", t("accounts.launched", { name: displayNameOf(result.account) }));
      } catch (caught) {
        notify("error", describeError(caught, t));
      } finally {
        setLaunching(false);
        setLaunchConfirm(null);
      }
    },
    [launching, notify, t],
  );

  const requestLaunch = useCallback(
    (request: LaunchRequest) => {
      if (settings.confirmBeforeLaunch && !request.skipConfirm) {
        setLaunchConfirm(request);
      } else {
        void executeLaunch(request);
      }
    },
    [executeLaunch, settings.confirmBeforeLaunch],
  );

  const handlePlayAgain = useCallback(() => {
    const last = settings.lastPlayedGame;
    if (!last) {
      return;
    }
    const game: LibraryGame = {
      universeId: last.universeId,
      placeId: last.placeId,
      name: last.name,
    };
    const account = accounts.find((entry) => entry.userId === last.userId);
    if (!account) {
      openPlaySheet(game, null);
      return;
    }
    if (account.health === "expired") {
      setKeyAccount(account);
      return;
    }
    void executeLaunch({
      userId: account.userId,
      target: { kind: "place", placeId: last.placeId, jobId: null },
      game,
      skipConfirm: true,
    });
  }, [settings.lastPlayedGame, accounts, executeLaunch, openPlaySheet]);

  const handleKeySaved = useCallback(
    (saved: AccountSummary) => {
      setAccounts((previous) =>
        previous.map((account) => (account.userId === saved.userId ? saved : account)),
      );
      notify("success", t("accounts.keyUpdated"));
    },
    [notify, t],
  );

  const showUpdateBanner =
    updateInfo !== null &&
    updateInfo.updateAvailable &&
    !updateDismissed &&
    updateInfo.latestVersion !== settings.skippedUpdateVersion;
  const clickerSecondsLeft =
    autoStatus?.running && autoStatus.remainingMs !== null
      ? Math.ceil(autoStatus.remainingMs / 1000)
      : null;

  async function confirmUpdateInstall() {
    if (!installPrompt?.downloadUrl) {
      return;
    }
    try {
      await bridge.openExternalLink(installPrompt.downloadUrl);
      setInstallPrompt(null);
    } catch (caught) {
      notify("error", describeError(caught, t));
    }
  }

  async function skipUpdateVersion() {
    if (!updateInfo?.latestVersion) {
      return;
    }
    try {
      const saved = await bridge.updateSettings({
        ...settings,
        skippedUpdateVersion: updateInfo.latestVersion,
      });
      handleSettingsSaved(saved);
    } catch (caught) {
      notify("error", describeError(caught, t));
    }
  }

  if (phase === "loading") {
    return (
      <div className="lock-screen">
        <div className="flex flex-col items-center gap-3">
          <span className="brand-mark">
            <IconShield size={19} />
          </span>
          <Spinner label={t("app.loading")} />
        </div>
      </div>
    );
  }

  if (phase === "fatal") {
    return (
      <div className="lock-screen">
        <div className="lock-card">
          <h1 className="text-lg font-semibold">{t("app.errorTitle")}</h1>
          <div className="mt-3">
            <Notice kind="error">{describeError(bootstrapError, t)}</Notice>
          </div>
          <button
            type="button"
            className="btn btn-primary mt-4 w-full"
            onClick={() => {
              setBootstrapError(null);
              setPhase("loading");
              setReloadToken((value) => value + 1);
            }}
          >
            {t("app.retry")}
          </button>
        </div>
      </div>
    );
  }

  if (phase === "lock") {
    if (safetyOpen) {
      return (
        <SafetyView
          standalone
          settings={settings}
          capabilities={capabilities}
          onSettingsChange={handleSettingsSaved}
          onNotify={notify}
          onBack={() => setSafetyOpen(false)}
        />
      );
    }
    return (
      <LockScreen
        vaultExists={vaultExists}
        busy={vaultBusy}
        error={vaultError ? describeError(vaultError, t) : null}
        failedAttempts={unlockFailures}
        corrupt={vaultError instanceof BridgeError && vaultError.code === "VAULT_CORRUPT"}
        onSubmit={(password) => void handleVaultSubmit(password)}
        onRecoverFromBackup={(password) => void handleRecoverFromBackup(password)}
        onRecovered={(recovered) => void handleVaultRecovered(recovered)}
        onSafety={() => setSafetyOpen(true)}
      />
    );
  }

  if (!capabilities) {
    return null;
  }
  const closeOnboarding = () => {
    setOnboardingOpen(false);
    setOnboardingDismissed(true);
    setOnboardingSeen(true);
    try {
      window.localStorage.setItem(ONBOARDING_STORAGE_KEY, "1");
    } catch {
      // A full or blocked storage must not keep the guide open.
    }
  };
  // New users see the guide once, after the first unlock and setup prompts.
  const onboardingVisible =
    onboardingOpen ||
    (phase === "ready" &&
      !onboardingSeen &&
      !onboardingDismissed &&
      accounts.length === 0 &&
      recoverySetup === null &&
      securitySetup === null);
  const safeCapabilities: CapabilityReport = capabilities;
  const activeItem = NAV_ITEMS.find((item) => item.key === activeView) ?? NAV_ITEMS[0]!;

  function renderView() {
    switch (activeView) {
      case "dashboard":
        return (
          <DashboardView
            accounts={accounts}
            presence={presence}
            library={library}
            capabilities={safeCapabilities}
            settings={settings}
            onNavigate={navigateTo}
            onOpenPlaySheet={() => openPlaySheet(null, null)}
            onPlayGame={(game) => openPlaySheet(game, null)}
            onPlayAgain={handlePlayAgain}
            onOpenInRoblox={(placeId) => void handleOpenInRoblox(placeId)}
            onAddAccount={openAddAccount}
            onOpenKeyDialog={setKeyAccount}
          />
        );
      case "accounts":
        return (
          <AccountsView
            accounts={accounts}
            presence={presence}
            simpleMode={settings.simpleMode}
            autoClearClipboard={settings.clearClipboardAfterSave}
            openAddSignal={addAccountSignal}
            focusSearchSignal={focusSearchSignal}
            onAccountsChange={setAccounts}
            onNotify={notify}
            onPlayAccount={(account) => openPlaySheet(null, account)}
            onOpenKeyDialog={setKeyAccount}
            onOpenInRoblox={(placeId) => void handleOpenInRoblox(placeId)}
          />
        );
      case "games":
        return (
          <GamesView
            accounts={accounts}
            library={library}
            onLibraryChange={setLibrary}
            onNotify={notify}
            onPlayGame={(game) => openPlaySheet(game, null)}
            onOpenInRoblox={(placeId) => void handleOpenInRoblox(placeId)}
            onLaunch={requestLaunch}
          />
        );
      case "clients":
        return (
          <ClientsView capabilities={safeCapabilities} settings={settings} onNotify={notify} />
        );
      case "backup":
        return <BackupView accounts={accounts} onAccountsChange={setAccounts} onNotify={notify} />;
      case "settings":
        return (
          <SettingsView
            settings={settings}
            platform={safeCapabilities.platform}
            appVersion={safeCapabilities.appVersion}
            onSaved={handleSettingsSaved}
            onNotify={notify}
          />
        );
      case "safety":
        return (
          <SafetyView
            settings={settings}
            capabilities={safeCapabilities}
            onSettingsChange={handleSettingsSaved}
            onNotify={notify}
          />
        );
      case "updates":
        return <UpdatesView currentVersion={safeCapabilities.appVersion} />;
      case "diagnostics":
        return (
          <DiagnosticsView
            capabilities={safeCapabilities}
            simpleMode={settings.simpleMode}
            onCapabilitiesChange={setCapabilities}
            onNotify={notify}
          />
        );
      default:
        return null;
    }
  }

  const confirmAccount = launchConfirm
    ? accounts.find((account) => account.userId === launchConfirm.userId)
    : null;
  const confirmAccountName = confirmAccount
    ? displayNameOf(confirmAccount)
    : `#${launchConfirm?.userId ?? ""}`;
  const confirmGameName = launchConfirm
    ? launchConfirm.label ??
      launchConfirm.game?.name ??
      (launchConfirm.target.kind === "place"
        ? t("accounts.placeLabel", { placeId: launchConfirm.target.placeId })
        : t("accounts.privateServerLabel"))
    : "";

  return (
    <>
      <a className="skip-link" href="#main-content">
        {t("app.skipToContent")}
      </a>
      <div className="app-shell">
        <aside className="sidebar">
          <div className="brand">
            <span className="brand-mark">
              <IconShield size={18} />
            </span>
            <div>
              <div className="brand-name">AltHive</div>
              <div className="brand-tagline">{t("app.tagline")}</div>
            </div>
          </div>
          <nav aria-label={t("nav.workspace")}>
            <div className="nav-section-label">{t("nav.workspace")}</div>
            <ul className="nav-list">
              {PRIMARY_NAV_ITEMS.map(({ key, labelKey, Icon, accent }) => (
                <li key={key}>
                  <button
                    type="button"
                    className="nav-item"
                    aria-current={activeView === key ? "page" : undefined}
                    onClick={() => navigateTo(key)}
                    style={{ "--nav-accent": accent } as CSSProperties}
                  >
                    <Icon size={18} />
                    <span>{t(labelKey)}</span>
                  </button>
                </li>
              ))}
            </ul>
            <div className="nav-divider" aria-hidden="true" />
            <div className="nav-section-label">{t("nav.more")}</div>
            <ul className="nav-list">
              {MORE_NAV_ITEMS.map(({ key, labelKey, Icon, accent }) => (
                <li key={key}>
                  <button
                    type="button"
                    className="nav-item"
                    aria-current={activeView === key ? "page" : undefined}
                    onClick={() => navigateTo(key)}
                    style={{ "--nav-accent": accent } as CSSProperties}
                  >
                    <Icon size={18} />
                    <span>{t(labelKey)}</span>
                  </button>
                </li>
              ))}
            </ul>
          </nav>
          <div className="sidebar-footer">
            <button
              type="button"
              className="sidebar-shortcuts"
              onClick={() => setShowShortcuts(true)}
            >
              <span>{t("shortcuts.title")}</span>
              <KeyCombo
                combo={(settings.shortcuts ?? DEFAULT_KEYBINDINGS).showShortcuts}
                platform={safeCapabilities.platform}
                size="sm"
              />
            </button>
            <div className="vault-state">
              <span className="status-dot" aria-hidden="true" />
              <span>{t("app.vaultUnlocked")}</span>
            </div>
          </div>
        </aside>

        <div className="main-area">
          <header className="topbar">
            <div className="min-w-0">
              <h1 className="topbar-title truncate">{t(activeItem.labelKey)}</h1>
              <p className="topbar-subtitle truncate">{t(activeItem.subtitleKey)}</p>
            </div>
            <div className="topbar-actions">
              <button
                type="button"
                className="btn btn-sm btn-icon"
                aria-label={t("onboarding.open")}
                title={t("onboarding.open")}
                onClick={() => setOnboardingOpen(true)}
              >
                <IconInfo size={16} />
              </button>
              <NotificationBell
                items={notifications}
                onMarkAllRead={() =>
                  setNotifications((previous) =>
                    previous.map((item) => (item.read ? item : { ...item, read: true })),
                  )
                }
                onClear={() => setNotifications([])}
                onOpenAccounts={() => navigateTo("accounts")}
              />
              <button type="button" className="btn btn-sm" onClick={() => void lockVault()}>
                <IconLock size={15} />
                {t("app.lock")}
              </button>
            </div>
          </header>
          {onboardingVisible ? (
            <OnboardingModal onClose={closeOnboarding} onNavigate={navigateTo} />
          ) : null}
          <main id="main-content" tabIndex={-1} className="content">
            {showUpdateBanner && updateInfo ? (
              <div className="update-banner" role="status">
                <IconInfo size={16} />
                <span className="min-w-0 flex-1 text-sm">
                  {t("updates.available", {
                    latest: updateInfo.latestVersion ?? "",
                    current: updateInfo.currentVersion,
                  })}
                </span>
                <button
                  type="button"
                  className="btn btn-sm btn-primary"
                  onClick={() => setInstallPrompt(updateInfo)}
                >
                  {t("updates.getUpdate")}
                </button>
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={() => void skipUpdateVersion()}
                >
                  {t("updates.skipVersion")}
                </button>
                <button
                  type="button"
                  className="btn btn-ghost btn-icon btn-sm"
                  onClick={() => setUpdateDismissed(true)}
                  aria-label={t("app.close")}
                >
                  <IconX size={14} />
                </button>
              </div>
            ) : null}
            {renderView()}
          </main>
        </div>
      </div>

      {playSheet ? (
        <PlaySheet
          accounts={accounts}
          library={library}
          initialGame={playSheet.game}
          initialAccount={playSheet.account}
          onClose={() => setPlaySheet(null)}
          onLibraryChange={setLibrary}
          onLaunch={requestLaunch}
          onOpenInRoblox={(placeId) => {
            void handleOpenInRoblox(placeId);
            setPlaySheet(null);
          }}
          onAddAccount={() => {
            setPlaySheet(null);
            openAddAccount();
          }}
        />
      ) : null}

      {keyAccount ? (
        <UpdateKeyModal
          account={keyAccount}
          autoClearClipboard={settings.clearClipboardAfterSave}
          onClose={() => setKeyAccount(null)}
          onSaved={handleKeySaved}
        />
      ) : null}

      {launchConfirm ? (
        <ConfirmModal
          title={t("accounts.launchConfirmTitle")}
          body={t("accounts.launchConfirmBody", {
            game: confirmGameName,
            account: confirmAccountName,
          })}
          confirmLabel={t("accounts.launchSubmit")}
          busy={launching}
          onConfirm={() => void executeLaunch(launchConfirm)}
          onClose={() => setLaunchConfirm(null)}
        />
      ) : null}

      {autoStatus?.running ? (
        <div className="autoclicker-pill" role="status" aria-live="polite">
          <span className="autoclicker-pill-dot" aria-hidden="true" />
          <span className="text-sm font-medium">{t("auto.clickerOn")}</span>
          {clickerSecondsLeft !== null ? (
            <span className="text-xs text-muted">
              {t("auto.timeLeft", { seconds: clickerSecondsLeft })}
            </span>
          ) : null}
          <KeyCombo combo={autoStatus.hotkey} platform={safeCapabilities.platform} size="sm" />
        </div>
      ) : null}

      {recoverySetup ? (
        <RecoveryKeyModal
          code={recoverySetup.code}
          onboarding={recoverySetup.onboarding}
          onClose={() => {
            setRecoverySetup(null);
            const pending = pendingSecuritySetup.current;
            pendingSecuritySetup.current = null;
            if (pending) {
              void promptSecurityQuestions(pending.password, pending.created);
            }
          }}
        />
      ) : null}

      {securitySetup ? (
        <SecurityQuestionsModal
          configured={false}
          password={securitySetup.password}
          onboarding
          onClose={() => setSecuritySetup(null)}
          onDone={() => {
            setSecuritySetup(null);
            notify("success", t("security.saved"));
          }}
        />
      ) : null}

      {installPrompt ? (
        <UpdateInstallModal
          currentVersion={installPrompt.currentVersion}
          latestVersion={installPrompt.latestVersion ?? ""}
          notes={installPrompt.releaseNotes}
          onConfirm={() => void confirmUpdateInstall()}
          onClose={() => setInstallPrompt(null)}
        />
      ) : null}

      {whatsNew ? (
        <WhatsNewModal
          version={whatsNew.version}
          previousVersion={whatsNew.previousVersion}
          notes={whatsNew.notes}
          onClose={() => setWhatsNew(null)}
        />
      ) : null}

      {showShortcuts ? (
        <ShortcutsModal
          bindings={settings.shortcuts ?? DEFAULT_KEYBINDINGS}
          platform={safeCapabilities.platform}
          onOpenSettings={() => {
            setShowShortcuts(false);
            navigateTo("settings");
          }}
          onClose={() => setShowShortcuts(false)}
        />
      ) : null}

      {showPalette ? (
        <CommandPalette
          pages={NAV_ITEMS.map((item) => ({ key: item.key, label: t(item.labelKey) }))}
          accounts={accounts}
          onNavigate={navigateTo}
          onOpenAccounts={() => navigateTo("accounts")}
          onShowShortcuts={() => setShowShortcuts(true)}
          onOpenAutoClicker={() => navigateTo("settings")}
          onClose={() => setShowPalette(false)}
        />
      ) : null}

      <div className="toast-stack" aria-live="polite">
        {toasts.map((toast) => {
          const Icon = toast.kind === "success" ? IconCheck : IconInfo;
          return (
            <div
              key={toast.id}
              className={`toast toast-${toast.kind}`}
              role={toast.kind === "error" ? "alert" : "status"}
            >
              <Icon size={16} />
              <span className="min-w-0 flex-1">{toast.message}</span>
              <button
                type="button"
                className="btn btn-ghost btn-icon btn-sm"
                onClick={() => dismissToast(toast.id)}
                aria-label={t("app.close")}
              >
                <IconX size={14} />
              </button>
            </div>
          );
        })}
      </div>
    </>
  );
}

export default function App() {
  const [language, setLanguage] = useState<Language>("en");
  return (
    <I18nProvider language={language}>
      <AppContent onLanguageChange={setLanguage} />
    </I18nProvider>
  );
}