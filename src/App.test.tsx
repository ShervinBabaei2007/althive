import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi, type Mock } from "vitest";

import App from "./App";
import { BridgeError, bridge } from "./bridge";
import {
  chooseBackupDestination,
  chooseBackupFolder,
  chooseDiagnosticsDestination,
  chooseImportFile,
} from "./dialogs";
import type {
  AccountSummary,
  AppSettings,
  BootstrapState,
  CapabilityReport,
  GameLibraryData,
  GameSummary,
  LibraryGame,
  ServerInfo,
} from "./types";

vi.mock("./bridge", async (importOriginal) => {
  const actual = await importOriginal<typeof import("./bridge")>();
  return {
    ...actual,
    bridge: {
      bootstrap: vi.fn(),
      createVault: vi.fn(),
      unlockVault: vi.fn(),
      lockVault: vi.fn(),
      changeVaultPassphrase: vi.fn(),
      changeVaultPassphraseOnce: vi.fn(),
      getRecoveryStatus: vi.fn(),
      regenerateRecoveryCode: vi.fn(),
      setSecurityQuestions: vi.fn(),
      resetPassphraseWithAnswers: vi.fn(),
      resetPassphraseWithRecoveryKey: vi.fn(),
      listAccounts: vi.fn(),
      addAccount: vi.fn(),
      updateAccount: vi.fn(),
      updateAccountKey: vi.fn(),
      removeAccount: vi.fn(),
      validateAccounts: vi.fn(),
      importAccounts: vi.fn(),
      exportBackup: vi.fn(),
      searchGames: vi.fn(),
      getServers: vi.fn(),
      resolvePrivateLink: vi.fn(),
      launchGame: vi.fn(),
      openInRoblox: vi.fn(),
      openExternalLink: vi.fn(),
      scanClients: vi.fn(),
      listWindows: vi.fn(),
      focusWindow: vi.fn(),
      getLibrary: vi.fn(),
      toggleFavorite: vi.fn(),
      recordRecent: vi.fn(),
      recordLastPlayed: vi.fn(),
      clearRecent: vi.fn(),
      savePlace: vi.fn(),
      removeSavedPlace: vi.fn(),
      getSettings: vi.fn(),
      updateSettings: vi.fn(),
      getCapabilities: vi.fn(),
      checkForUpdates: vi.fn(),
      getChangelog: vi.fn(),
      getDiagnosticsText: vi.fn(),
      exportDiagnostics: vi.fn(),
      getActivityLog: vi.fn(),
      clearActivityLog: vi.fn(),
      getAutoClickerStatus: vi.fn(),
      setAutoClicker: vi.fn(),
      getPresence: vi.fn(),
      recoverVaultFromBackup: vi.fn(),
      openDataFolder: vi.fn(),
      removeAccounts: vi.fn(),
      bulkUpdateAccounts: vi.fn(),
      previewImport: vi.fn(),
      toggleFavoriteServer: vi.fn(),
      getAvatarThumbnails: vi.fn(),
  getGameIcons: vi.fn(),
      clearAvatarCache: vi.fn(),
      getAutoBackupStatus: vi.fn(),
      runAutoBackupNow: vi.fn(),
    },
  };
});

vi.mock("./dialogs", () => ({
  chooseImportFile: vi.fn(),
  chooseBackupDestination: vi.fn(),
  chooseDiagnosticsDestination: vi.fn(),
  chooseBackupFolder: vi.fn(),
}));

function mockOf<K extends keyof typeof bridge>(key: K): Mock {
  return bridge[key] as unknown as Mock;
}

const api = {
  bootstrap: mockOf("bootstrap"),
  createVault: mockOf("createVault"),
  unlockVault: mockOf("unlockVault"),
  lockVault: mockOf("lockVault"),
  changeVaultPassphrase: mockOf("changeVaultPassphrase"),
  changeVaultPassphraseOnce: mockOf("changeVaultPassphraseOnce"),
  getRecoveryStatus: mockOf("getRecoveryStatus"),
  regenerateRecoveryCode: mockOf("regenerateRecoveryCode"),
  setSecurityQuestions: mockOf("setSecurityQuestions"),
  resetPassphraseWithAnswers: mockOf("resetPassphraseWithAnswers"),
  resetPassphraseWithRecoveryKey: mockOf("resetPassphraseWithRecoveryKey"),
  listAccounts: mockOf("listAccounts"),
  addAccount: mockOf("addAccount"),
  updateAccount: mockOf("updateAccount"),
  updateAccountKey: mockOf("updateAccountKey"),
  removeAccount: mockOf("removeAccount"),
  validateAccounts: mockOf("validateAccounts"),
  importAccounts: mockOf("importAccounts"),
  exportBackup: mockOf("exportBackup"),
  searchGames: mockOf("searchGames"),
  getServers: mockOf("getServers"),
  resolvePrivateLink: mockOf("resolvePrivateLink"),
  launchGame: mockOf("launchGame"),
  openInRoblox: mockOf("openInRoblox"),
  openExternalLink: mockOf("openExternalLink"),
  scanClients: mockOf("scanClients"),
  listWindows: mockOf("listWindows"),
  focusWindow: mockOf("focusWindow"),
  getLibrary: mockOf("getLibrary"),
  toggleFavorite: mockOf("toggleFavorite"),
  recordRecent: mockOf("recordRecent"),
  recordLastPlayed: mockOf("recordLastPlayed"),
  clearRecent: mockOf("clearRecent"),
  savePlace: mockOf("savePlace"),
  removeSavedPlace: mockOf("removeSavedPlace"),
  getSettings: mockOf("getSettings"),
  updateSettings: mockOf("updateSettings"),
  getCapabilities: mockOf("getCapabilities"),
  checkForUpdates: mockOf("checkForUpdates"),
  getChangelog: mockOf("getChangelog"),
  getDiagnosticsText: mockOf("getDiagnosticsText"),
  exportDiagnostics: mockOf("exportDiagnostics"),
  getActivityLog: mockOf("getActivityLog"),
  clearActivityLog: mockOf("clearActivityLog"),
  getAutoClickerStatus: mockOf("getAutoClickerStatus"),
  setAutoClicker: mockOf("setAutoClicker"),
  getPresence: mockOf("getPresence"),
  recoverVaultFromBackup: mockOf("recoverVaultFromBackup"),
  openDataFolder: mockOf("openDataFolder"),
  removeAccounts: mockOf("removeAccounts"),
  bulkUpdateAccounts: mockOf("bulkUpdateAccounts"),
  previewImport: mockOf("previewImport"),
  toggleFavoriteServer: mockOf("toggleFavoriteServer"),
  getAvatarThumbnails: mockOf("getAvatarThumbnails"),
  getGameIcons: mockOf("getGameIcons"),
  clearAvatarCache: mockOf("clearAvatarCache"),
  getAutoBackupStatus: mockOf("getAutoBackupStatus"),
  runAutoBackupNow: mockOf("runAutoBackupNow"),
};

const chooseImportFileMock = vi.mocked(chooseImportFile);
const chooseBackupDestinationMock = vi.mocked(chooseBackupDestination);
const chooseDiagnosticsDestinationMock = vi.mocked(chooseDiagnosticsDestination);
const chooseBackupFolderMock = vi.mocked(chooseBackupFolder);

const defaultSettings: AppSettings = {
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
  lastSeenVersion: "0.13.0",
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
  shortcuts: {
    commandPalette: "Mod+K",
    searchAccounts: "Mod+F",
    lockVault: "Mod+L",
    showShortcuts: "?",
    toggleAutoClicker: "Ctrl+Alt+C",
  },
  clearClipboardAfterSave: false,
  autoBackupEnabled: false,
  autoBackupFolder: "",
  autoBackupKeep: 10,
  trayEnabled: false,
  startMinimized: false,
};

const autoStatusStopped = {
  running: false,
  available: true,
  hotkey: "Ctrl+Alt+C",
  hotkeyRegistered: true,
  intervalMs: 1,
  target: "roblox_windows" as const,
  pointX: 50,
  pointY: 50,
  durationSeconds: 0,
  remainingMs: null,
};

const capabilities: CapabilityReport = {
  appVersion: "0.13.0",
  platform: "linux",
  arch: "x86_64",
  processMonitoring: true,
  windowManagement: true,
  launcherKind: "sober",
  vaultInitialized: true,
  vaultUpgradeAvailable: false,
};

const baseAccount: AccountSummary = {
  userId: 1001,
  username: "fixture_user",
  displayName: "Fixture User",
  alias: "Main",
  description: "",
  group: "Main",
  valid: true,
  health: "healthy",
  lastUsedAt: "2026-01-02T03:04:05Z",
  lastValidatedAt: null,
  stale: false,
  tags: [],
  fields: {},
};

const expiredAccount: AccountSummary = {
  ...baseAccount,
  valid: false,
  health: "expired",
};

const secondAccount: AccountSummary = {
  userId: 2002,
  username: "second_user",
  displayName: "Second User",
  alias: "Second",
  description: "Alt",
  group: "Alts",
  valid: true,
  health: "unchecked",
  lastUsedAt: null,
  lastValidatedAt: null,
  stale: false,
  tags: [],
  fields: {},
};

const emptyLibrary: GameLibraryData = {
  favorites: [],
  recent: [],
  savedPlaces: [],
  favoriteServers: [],
  lastServers: [],
};
const gameLibA: LibraryGame = { universeId: 500, placeId: 201, name: "Alpha Fixture" };
const gameLibB: LibraryGame = { universeId: 501, placeId: 202, name: "Beta Fixture" };
const gameSummaryA: GameSummary = { ...gameLibA, playerCount: 1234, likePercentage: 87 };
const gameSummaryB: GameSummary = { ...gameLibB, playerCount: 2000, likePercentage: null };
const serverFixture: ServerInfo = {
  id: "server-1",
  playing: 5,
  maxPlayers: 20,
  fps: 60,
  ping: 45,
  name: "Fixture Server",
};

function readyState(overrides: Partial<BootstrapState> = {}): BootstrapState {
  return {
    vaultExists: true,
    unlocked: true,
    settings: { ...defaultSettings },
    capabilities: { ...capabilities },
    ...overrides,
  };
}

function openDialog(): HTMLElement {
  const dialog = document.querySelector<HTMLDialogElement>("dialog[open]");
  if (!dialog) {
    throw new Error("Expected an open dialog");
  }
  return dialog;
}

async function renderReady() {
  render(<App />);
  await screen.findByRole("heading", { level: 1, name: "Home" });
}

beforeEach(() => {
  vi.clearAllMocks();
  delete document.documentElement.dataset.theme;
  delete document.documentElement.dataset.reducedMotion;
  document.documentElement.lang = "en";
  Object.defineProperty(document, "hidden", { value: false, configurable: true });

  api.bootstrap.mockResolvedValue(readyState());
  api.createVault.mockResolvedValue({
    accounts: [baseAccount],
    recoveryCode: "ABCD-EFGH-JKMN-PQRS-TVWX-YZ23-4567-89AB",
  });
  api.unlockVault.mockResolvedValue([baseAccount]);
  api.lockVault.mockResolvedValue(undefined);
  api.changeVaultPassphrase.mockResolvedValue(undefined);
  api.changeVaultPassphraseOnce.mockResolvedValue(undefined);
  api.getRecoveryStatus.mockResolvedValue({
    configured: true,
    questionIds: ["favorite_food", "first_job", "first_pet"],
    recoveryKeyConfigured: true,
    oneTimePassphraseChangeAvailable: false,
  });
  api.regenerateRecoveryCode.mockResolvedValue("NEWW-CODE-AAAA-BBBB-CCCC-DDDD-EEEE-FFFF");
  api.setSecurityQuestions.mockResolvedValue(undefined);
  api.resetPassphraseWithAnswers.mockResolvedValue([baseAccount]);
  api.resetPassphraseWithRecoveryKey.mockResolvedValue([baseAccount]);
  api.listAccounts.mockResolvedValue([baseAccount]);
  api.addAccount.mockResolvedValue(secondAccount);
  api.updateAccount.mockResolvedValue(baseAccount);
  api.updateAccountKey.mockResolvedValue(baseAccount);
  api.removeAccount.mockResolvedValue(undefined);
  api.validateAccounts.mockResolvedValue({ accounts: [], failures: [] });
  api.importAccounts.mockResolvedValue({
    accounts: [baseAccount],
    summary: { total: 1, added: 0, replaced: 0, skipped: 0 },
  });
  api.exportBackup.mockResolvedValue({
    recoveryCode: "ABCD-EFGH-JKMN-PQRS-TVWX-YZ23-4567-89AB",
  });
  api.searchGames.mockResolvedValue([]);
  api.getServers.mockResolvedValue({ servers: [], nextPageCursor: null });
  api.resolvePrivateLink.mockResolvedValue({ placeId: 202, linkCode: "code-1" });
  api.launchGame.mockResolvedValue({ pid: 4321, account: baseAccount });
  api.openInRoblox.mockResolvedValue({ pid: 1234, url: "https://www.roblox.com" });
  api.openExternalLink.mockResolvedValue(1234);
  api.scanClients.mockResolvedValue([]);
  api.listWindows.mockResolvedValue([]);
  api.focusWindow.mockResolvedValue(undefined);
  api.getLibrary.mockResolvedValue(emptyLibrary);
  api.toggleFavorite.mockResolvedValue(true);
  api.recordRecent.mockResolvedValue(undefined);
  api.recordLastPlayed.mockResolvedValue(undefined);
  api.clearRecent.mockResolvedValue(undefined);
  api.savePlace.mockResolvedValue(emptyLibrary);
  api.removeSavedPlace.mockResolvedValue(emptyLibrary);
  api.getSettings.mockResolvedValue({ ...defaultSettings });
  api.updateSettings.mockImplementation((settings: AppSettings) =>
    Promise.resolve(settings),
  );
  api.getCapabilities.mockResolvedValue(capabilities);
  api.checkForUpdates.mockResolvedValue({
    currentVersion: "0.13.0",
    latestVersion: null,
    updateAvailable: false,
    downloadUrl: null,
    releaseNotes: null,
  });
  api.getChangelog.mockResolvedValue(
    "# Changelog\n\n## [Unreleased]\n\n### Added\n\n- Work in progress\n\n## [0.13.0] - 2026-12-28\n\n### Added\n\n- Sample change\n",
  );
  api.getDiagnosticsText.mockResolvedValue("AltHive 0.13.0\nPlatform: linux (x86_64)\n");
  api.exportDiagnostics.mockResolvedValue(undefined);
  api.getActivityLog.mockResolvedValue([]);
  api.clearActivityLog.mockResolvedValue(undefined);
  api.getAutoClickerStatus.mockResolvedValue({ ...autoStatusStopped });
  api.setAutoClicker.mockImplementation(
    (_enabled: boolean, intervalMs?: number, target?: string) =>
      Promise.resolve({
        ...autoStatusStopped,
        running: _enabled,
        intervalMs: intervalMs ?? 1,
        target: target ?? "roblox_windows",
      }),
  );
  api.getPresence.mockResolvedValue([]);
  api.recoverVaultFromBackup.mockResolvedValue([baseAccount]);
  api.openDataFolder.mockResolvedValue(undefined);
  api.removeAccounts.mockResolvedValue(undefined);
  api.bulkUpdateAccounts.mockResolvedValue([baseAccount]);
  api.previewImport.mockResolvedValue({
    accounts: [
      {
        userId: 1001,
        username: "fixture_user",
        displayName: "Fixture User",
        alias: "Main",
        group: "Main",
        exists: true,
      },
    ],
    skipped: 0,
  });
  api.toggleFavoriteServer.mockResolvedValue(emptyLibrary);
  api.getAvatarThumbnails.mockResolvedValue({});
  api.getGameIcons.mockResolvedValue({});
  api.clearAvatarCache.mockResolvedValue(undefined);
  api.getAutoBackupStatus.mockResolvedValue({
    folder: "",
    lastBackupAt: null,
    lastFile: null,
    count: 0,
  });
  api.runAutoBackupNow.mockResolvedValue({
    folder: "/tmp/backups",
    lastBackupAt: "2026-03-01T10:00:00Z",
    lastFile: "althive-backup.json",
    count: 1,
  });

  chooseImportFileMock.mockResolvedValue(null);
  chooseBackupFolderMock.mockResolvedValue(null);
  chooseBackupDestinationMock.mockResolvedValue(null);
  chooseDiagnosticsDestinationMock.mockResolvedValue(null);
});

describe("vault access", () => {
  it("creates a vault with local validation and loads accounts", async () => {
    api.bootstrap.mockResolvedValue(
      readyState({ vaultExists: false, unlocked: false }),
    );
    const user = userEvent.setup();
    render(<App />);

    await screen.findByRole("heading", { name: "Welcome to AltHive!" });
    await user.type(screen.getByLabelText("Passphrase"), "short");
    await user.type(screen.getByLabelText("Type passphrase again"), "short");
    await user.click(screen.getByRole("button", { name: "Start using AltHive" }));
    expect(screen.getByText("Use at least 12 characters or four words.")).toBeInTheDocument();
    expect(api.createVault).not.toHaveBeenCalled();

    await user.clear(screen.getByLabelText("Passphrase"));
    await user.type(screen.getByLabelText("Passphrase"), "longpassword");
    await user.clear(screen.getByLabelText("Type passphrase again"));
    await user.type(screen.getByLabelText("Type passphrase again"), "differentpass");
    await user.click(screen.getByRole("button", { name: "Start using AltHive" }));
    expect(screen.getByText("The passphrases are not the same. Try again.")).toBeInTheDocument();
    expect(api.createVault).not.toHaveBeenCalled();

    await user.clear(screen.getByLabelText("Type passphrase again"));
    await user.type(screen.getByLabelText("Type passphrase again"), "longpassword");
    await user.click(screen.getByRole("button", { name: "Start using AltHive" }));
    await screen.findByRole("heading", { level: 1, name: "Home" });
    expect(api.createVault).toHaveBeenCalledWith("longpassword");
  });

  it("reports authentication failures and unlocks on retry", async () => {
    api.bootstrap.mockResolvedValue(
      readyState({ vaultExists: true, unlocked: false }),
    );
    api.unlockVault
      .mockRejectedValueOnce(new BridgeError("VAULT_AUTH_FAILED", "raw failure"))
      .mockResolvedValueOnce([baseAccount]);
    const user = userEvent.setup();
    render(<App />);

    await screen.findByRole("heading", { name: "Welcome back!" });
    await user.click(screen.getByRole("button", { name: "Open my accounts" }));
    expect(screen.getByText("Type your passphrase first.")).toBeInTheDocument();
    expect(api.unlockVault).not.toHaveBeenCalled();

    await user.type(screen.getByLabelText("Passphrase"), "wrong-password");
    await user.click(screen.getByRole("button", { name: "Open my accounts" }));
    await screen.findByText("That passphrase is not right. Try again.");
    expect(api.unlockVault).toHaveBeenNthCalledWith(1, "wrong-password");

    await user.clear(screen.getByLabelText("Passphrase"));
    await user.type(screen.getByLabelText("Passphrase"), "good-password");
    await user.click(screen.getByRole("button", { name: "Open my accounts" }));
    await screen.findByRole("heading", { level: 1, name: "Home" });
    expect(api.unlockVault).toHaveBeenNthCalledWith(2, "good-password");

    await user.click(screen.getByRole("button", { name: "My accounts" }));
    expect(await screen.findByText(/@fixture_user/)).toBeInTheDocument();
  });

  it("shows a fatal bootstrap error and recovers on retry", async () => {
    api.bootstrap
      .mockRejectedValueOnce(new BridgeError("VAULT_CORRUPT", "damaged"))
      .mockResolvedValueOnce(readyState());
    const user = userEvent.setup();
    render(<App />);

    await screen.findByRole("heading", { name: "AltHive could not start" });
    expect(screen.getByText("The saved accounts file is damaged.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Try again" }));
    await screen.findByRole("heading", { level: 1, name: "Home" });
    expect(api.bootstrap).toHaveBeenCalledTimes(2);
  });

  it("locks the vault and clears account data from the interface", async () => {
    const user = userEvent.setup();
    await renderReady();
    await user.click(screen.getByRole("button", { name: "Lock" }));
    await screen.findByRole("heading", { name: "Welcome back!" });
    expect(api.lockVault).toHaveBeenCalledTimes(1);
    expect(screen.queryByText("Main")).not.toBeInTheDocument();
  });

  it("locks when the window is hidden and lock-on-minimize is on", async () => {
    api.bootstrap.mockResolvedValue(
      readyState({ settings: { ...defaultSettings, lockOnMinimize: true } }),
    );
    await renderReady();

    Object.defineProperty(document, "hidden", { value: true, configurable: true });
    fireEvent(document, new Event("visibilitychange"));

    await screen.findByRole("heading", { name: "Welcome back!" });
    expect(api.lockVault).toHaveBeenCalledTimes(1);
  });
});

describe("accounts workspace", () => {
  it("filters, adds, launches, validates, and removes accounts", async () => {
    const user = userEvent.setup();
    await renderReady();
    await user.click(screen.getByRole("button", { name: "My accounts" }));
    expect(await screen.findByText(/@fixture_user/)).toBeInTheDocument();

    const search = screen.getByLabelText("Search my accounts");
    await user.type(search, "missing");
    expect(await screen.findByText("No accounts found")).toBeInTheDocument();
    await user.clear(search);
    expect(await screen.findByText(/@fixture_user/)).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Add account" }));
    const addDialog = openDialog();
    await within(addDialog).findByRole("heading", { name: "Add an account" });
    await user.click(
      within(addDialog).getByRole("button", { name: /Add for later with an account key/ }),
    );
    expect(
      within(addDialog).getByText("Open roblox.com in your browser and sign in."),
    ).toBeInTheDocument();
    await user.type(
      within(addDialog).getByLabelText("Account key"),
      "synthetic-cookie",
    );
    await user.type(within(addDialog).getByLabelText("Nickname (optional)"), "Second");
    await user.click(within(addDialog).getByRole("button", { name: "Add account" }));
    await waitFor(() =>
      expect(api.addAccount).toHaveBeenCalledWith({
        securityToken: "synthetic-cookie",
        alias: "Second",
        group: "",
        description: "",
        tags: [],
        fields: {},
      }),
    );
    await within(addDialog).findByText("Account added");

    const writeText = vi
      .spyOn(navigator.clipboard, "writeText")
      .mockResolvedValue(undefined);
    await user.click(within(addDialog).getByRole("button", { name: "Clear clipboard" }));
    await waitFor(() => expect(writeText).toHaveBeenCalledWith(""));
    expect(await within(addDialog).findByText("Clipboard cleared")).toBeInTheDocument();
    const closeButtons = within(addDialog).getAllByRole("button", { name: "Close" });
    await user.click(closeButtons[closeButtons.length - 1]!);
    expect(await screen.findByText("Second")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Play Main" }));
    const playDialog = openDialog();
    await within(playDialog).findByRole("heading", { name: "Choose a game" });
    await user.click(within(playDialog).getByText("Have a game ID?"));
    await user.type(within(playDialog).getByLabelText("Game ID"), "1818");
    await user.click(within(playDialog).getByRole("button", { name: "Choose game" }));
    await within(playDialog).findByText("You are joining game 1818 as Main.");
    await user.click(within(playDialog).getByRole("button", { name: "Play now" }));
    expect(await screen.findByText("Roblox is opening as Main!")).toBeInTheDocument();
    expect(api.launchGame).toHaveBeenCalledWith(1001, {
      kind: "place",
      placeId: 1818,
      jobId: null,
    });

    api.validateAccounts.mockResolvedValueOnce({
      accounts: [{ ...baseAccount, lastValidatedAt: "2026-02-01T10:05:00Z" }],
      failures: [],
    });
    await user.click(screen.getByRole("button", { name: "More Main" }));
    await user.click(screen.getByRole("menuitem", { name: "Check login" }));
    expect(await screen.findByText("1 ready, 0 need a new login")).toBeInTheDocument();
    expect(api.validateAccounts).toHaveBeenCalledWith([1001]);

    await user.click(screen.getByRole("button", { name: "More Second" }));
    await user.click(screen.getByRole("menuitem", { name: "Remove account" }));
    const removeDialog = openDialog();
    await within(removeDialog).findByRole("heading", { name: "Remove this account?" });
    await user.click(within(removeDialog).getByRole("button", { name: "Remove account" }));
    await waitFor(() => expect(api.removeAccount).toHaveBeenCalledWith(2002));
    await waitFor(() => expect(screen.queryByText("Second")).not.toBeInTheDocument());
    expect(await screen.findByText("Account removed")).toBeInTheDocument();
  });

  it("offers the no-login choice in the add-account helper", async () => {
    const user = userEvent.setup();
    await renderReady();
    await user.click(screen.getByRole("button", { name: "My accounts" }));
    await screen.findByText(/@fixture_user/);

    await user.click(screen.getByRole("button", { name: "Add account" }));
    const addDialog = openDialog();
    await within(addDialog).findByRole("heading", { name: "Add an account" });
    await within(addDialog).findByText("Open in Roblox");
    await within(addDialog).findByText(
      "Play with the account you are already signed in to in Roblox. No key needed.",
    );
    await user.click(within(addDialog).getByRole("button", { name: /Open in Roblox/ }));

    await waitFor(() => expect(api.openInRoblox).toHaveBeenCalledWith(null));
    expect(await screen.findByText("Roblox is opening!")).toBeInTheDocument();
  });

  it("requires an account key before adding", async () => {
    const user = userEvent.setup();
    await renderReady();
    await user.click(screen.getByRole("button", { name: "My accounts" }));
    await screen.findByText(/@fixture_user/);

    await user.click(screen.getByRole("button", { name: "Add account" }));
    const addDialog = openDialog();
    await within(addDialog).findByRole("heading", { name: "Add an account" });
    await user.click(
      within(addDialog).getByRole("button", { name: /Add for later with an account key/ }),
    );
    await user.click(within(addDialog).getByRole("button", { name: "Add account" }));
    expect(await within(addDialog).findByText("Paste your account key first.")).toBeInTheDocument();
    expect(api.addAccount).not.toHaveBeenCalled();
  });

  it("updates an account key from the More menu", async () => {
    api.updateAccountKey.mockResolvedValueOnce({
      ...baseAccount,
      lastValidatedAt: "2026-02-01T10:05:00Z",
    });
    const user = userEvent.setup();
    await renderReady();
    await user.click(screen.getByRole("button", { name: "My accounts" }));
    await screen.findByText(/@fixture_user/);

    await user.click(screen.getByRole("button", { name: "More Main" }));
    await user.click(screen.getByRole("menuitem", { name: "Update account key" }));
    const keyDialog = openDialog();
    await within(keyDialog).findByRole("heading", { name: "Update Main's account key" });
    await user.type(within(keyDialog).getByLabelText("Account key"), "fresh-key-value");
    await user.click(
      within(keyDialog).getByRole("button", { name: "Update account key" }),
    );
    await waitFor(() =>
      expect(api.updateAccountKey).toHaveBeenCalledWith(1001, "fresh-key-value"),
    );
    expect(await screen.findByText("Account key updated")).toBeInTheDocument();
  });

  it("checks all accounts and shows a summary", async () => {
    api.validateAccounts.mockResolvedValueOnce({
      accounts: [{ ...baseAccount, lastValidatedAt: "2026-02-01T10:05:00Z" }],
      failures: [],
    });
    const user = userEvent.setup();
    await renderReady();
    await user.click(screen.getByRole("button", { name: "My accounts" }));
    await screen.findByText(/@fixture_user/);

    await user.click(screen.getByRole("button", { name: "Check all accounts" }));
    expect(await screen.findByText("1 ready, 0 need a new login")).toBeInTheDocument();
    expect(api.validateAccounts).toHaveBeenCalledTimes(1);
  });

  it("saves launched place IDs and joins saved places with one click", async () => {
    const savedPlace = {
      placeId: 1818,
      name: "Crossroads",
      icon: "data:image/png;base64,UE5H",
    };
    api.bootstrap.mockResolvedValue(
      readyState({ settings: { ...defaultSettings, confirmBeforeLaunch: false } }),
    );
    api.getLibrary.mockResolvedValue({
      favorites: [],
      recent: [],
      savedPlaces: [savedPlace],
      favoriteServers: [],
      lastServers: [],
    });
    api.savePlace.mockResolvedValue({
      favorites: [],
      recent: [],
      savedPlaces: [savedPlace],
      favoriteServers: [],
      lastServers: [],
    });
    const user = userEvent.setup();
    await renderReady();
    await user.click(screen.getByRole("button", { name: "My accounts" }));
    await screen.findByText(/@fixture_user/);

    await user.click(screen.getByRole("button", { name: "Play Main" }));
    const playDialog = openDialog();
    await within(playDialog).findByRole("heading", { name: "Choose a game" });
    expect(within(playDialog).getByText("Crossroads")).toBeInTheDocument();

    await user.click(within(playDialog).getByRole("button", { name: "Use Crossroads" }));
    expect(within(playDialog).getByLabelText("Game ID")).toHaveValue("1818");

    await user.click(within(playDialog).getByRole("button", { name: "Play Crossroads" }));
    await waitFor(() =>
      expect(api.launchGame).toHaveBeenCalledWith(1001, {
        kind: "place",
        placeId: 1818,
        jobId: null,
      }),
    );

    await user.click(screen.getByRole("button", { name: "Play Main" }));
    const manualDialog = openDialog();
    await within(manualDialog).findByRole("heading", { name: "Choose a game" });
    await user.click(within(manualDialog).getByText("Have a game ID?"));
    await user.type(within(manualDialog).getByLabelText("Game ID"), "999");
    await user.click(within(manualDialog).getByRole("button", { name: "Choose game" }));
    await waitFor(() => expect(api.savePlace).toHaveBeenCalledWith(999));
    await within(manualDialog).findByText("You are joining game 999 as Main.");
    await user.click(within(manualDialog).getByRole("button", { name: "Play now" }));
    await waitFor(() =>
      expect(api.launchGame).toHaveBeenCalledWith(1001, {
        kind: "place",
        placeId: 999,
        jobId: null,
      }),
    );
  });

  it("updates account health when validation reports an expired cookie", async () => {
    api.validateAccounts.mockResolvedValueOnce({
      accounts: [{ ...baseAccount, valid: false, health: "expired" }],
      failures: [
        { userId: 1001, message: "This account cookie is invalid or has expired" },
      ],
    });
    const user = userEvent.setup();
    await renderReady();
    await user.click(screen.getByRole("button", { name: "My accounts" }));
    expect(await screen.findByText("Ready to play")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "More Main" }));
    await user.click(screen.getByRole("menuitem", { name: "Check login" }));
    expect(
      await screen.findByText(
        "Could not check this account: This account cookie is invalid or has expired",
      ),
    ).toBeInTheDocument();
    expect(await screen.findByText("Login expired")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Fix login Main" })).toBeInTheDocument();
    expect(screen.queryByText("1 ready, 0 need a new login")).not.toBeInTheDocument();
  });

  it("resolves a private server link with the launching account", async () => {
    api.bootstrap.mockResolvedValue(
      readyState({
        settings: { ...defaultSettings, confirmBeforeLaunch: false },
      }),
    );
    const user = userEvent.setup();
    await renderReady();
    await user.click(screen.getByRole("button", { name: "My accounts" }));
    await screen.findByText(/@fixture_user/);

    await user.click(screen.getByRole("button", { name: "Play Main" }));
    const playDialog = openDialog();
    await within(playDialog).findByRole("heading", { name: "Choose a game" });
    await user.click(within(playDialog).getByText("Have a game ID?"));
    await user.type(within(playDialog).getByLabelText("Game ID"), "202");
    await user.click(within(playDialog).getByRole("button", { name: "Choose game" }));
    await user.click(within(playDialog).getByLabelText("Private server"));
    const link = "https://www.roblox.com/share?code=abc123&type=Server";
    await user.type(
      within(playDialog).getByLabelText("Private server link or code"),
      link,
    );
    await user.click(within(playDialog).getByRole("button", { name: "Play now" }));

    await waitFor(() =>
      expect(api.resolvePrivateLink).toHaveBeenCalledWith(1001, link),
    );
    await waitFor(() =>
      expect(api.launchGame).toHaveBeenCalledWith(1001, {
        kind: "private",
        placeId: 202,
        linkCode: "code-1",
      }),
    );
    expect(await screen.findByText("Roblox is opening as Main!")).toBeInTheDocument();
  });

  it("joins a public server by server ID in simple mode", async () => {
    api.bootstrap.mockResolvedValue(
      readyState({ settings: { ...defaultSettings, confirmBeforeLaunch: false } }),
    );
    const user = userEvent.setup();
    await renderReady();
    await user.click(screen.getByRole("button", { name: "My accounts" }));
    await screen.findByText(/@fixture_user/);

    await user.click(screen.getByRole("button", { name: "Play Main" }));
    const playDialog = openDialog();
    await within(playDialog).findByRole("heading", { name: "Choose a game" });
    await user.click(within(playDialog).getByText("Have a game ID?"));
    await user.type(within(playDialog).getByLabelText("Game ID"), "202");
    await user.click(within(playDialog).getByRole("button", { name: "Choose game" }));
    await user.type(within(playDialog).getByLabelText("Server ID (optional)"), "server-1");
    await user.click(within(playDialog).getByRole("button", { name: "Play now" }));

    await waitFor(() =>
      expect(api.launchGame).toHaveBeenCalledWith(1001, {
        kind: "place",
        placeId: 202,
        jobId: "server-1",
      }),
    );
  });
});

describe("games workspace", () => {
  it("searches, launches with an account, and joins a server", async () => {
    api.searchGames.mockImplementation((query: unknown) =>
      Promise.resolve(query === "quest" ? [gameSummaryB] : [gameSummaryA]),
    );
    api.getLibrary
      .mockResolvedValueOnce(emptyLibrary)
      .mockResolvedValue({ favorites: [], recent: [gameLibB], savedPlaces: [], favoriteServers: [], lastServers: [] });
    api.getServers.mockResolvedValue({
      servers: [serverFixture],
      nextPageCursor: null,
    });
    const user = userEvent.setup();
    await renderReady();

    await user.click(screen.getByRole("button", { name: "Play games" }));
    expect(await screen.findByText("Alpha Fixture")).toBeInTheDocument();
    expect(api.searchGames).toHaveBeenCalledWith("");

    await user.type(screen.getByLabelText("Search for a game"), "quest");
    await user.click(screen.getByRole("button", { name: "Search" }));
    expect(await screen.findByText("Beta Fixture")).toBeInTheDocument();
    expect(api.searchGames).toHaveBeenCalledWith("quest");

    await user.click(screen.getByRole("button", { name: "Play Beta Fixture" }));
    const playDialog = openDialog();
    await within(playDialog).findByRole("heading", { name: "Who is playing?" });
    await user.click(within(playDialog).getByRole("button", { name: /Main/ }));
    await within(playDialog).findByText("You are joining Beta Fixture as Main.");
    await user.click(within(playDialog).getByRole("button", { name: "Play now" }));
    expect(await screen.findByText("Roblox is opening as Main!")).toBeInTheDocument();
    expect(api.launchGame).toHaveBeenCalledWith(1001, {
      kind: "place",
      placeId: 202,
      jobId: null,
    });
    expect(api.recordRecent).toHaveBeenCalledWith(gameLibB);

    api.launchGame.mockResolvedValueOnce({ pid: 7777, account: baseAccount });
    await user.click(screen.getByRole("button", { name: "Servers" }));
    const serversDialog = openDialog();
    await within(serversDialog).findByRole("heading", {
      name: "Servers for Beta Fixture",
    });
    expect(await within(serversDialog).findByText("Fixture Server")).toBeInTheDocument();
    await user.click(
      within(serversDialog).getByRole("button", { name: "Join Fixture Server" }),
    );
    const confirmDialog = openDialog();
    await within(confirmDialog).findByRole("heading", { name: "Open Roblox?" });
    expect(
      within(confirmDialog).getByText("Open Beta Fixture as Main?"),
    ).toBeInTheDocument();
    await user.click(within(confirmDialog).getByRole("button", { name: "Play now" }));
    expect(api.launchGame).toHaveBeenLastCalledWith(1001, {
      kind: "place",
      placeId: 202,
      jobId: "server-1",
    });
  });

  it("toggles favorites and refreshes the library", async () => {
    api.searchGames.mockResolvedValue([gameSummaryA]);
    api.getLibrary
      .mockResolvedValueOnce(emptyLibrary)
      .mockResolvedValue({ favorites: [gameLibA], recent: [], savedPlaces: [], favoriteServers: [], lastServers: [] });
    const user = userEvent.setup();
    await renderReady();

    await user.click(screen.getByRole("button", { name: "Play games" }));
    await screen.findByText("Alpha Fixture");
    await user.click(
      screen.getByRole("button", { name: "Add to favorites Alpha Fixture" }),
    );
    await waitFor(() =>
      expect(api.toggleFavorite).toHaveBeenCalledWith(gameLibA),
    );
    expect(await screen.findByText("Favorites updated")).toBeInTheDocument();
    expect(
      screen.getByRole("heading", { name: "Favorite games" }),
    ).toBeInTheDocument();
  });

  it("offers Open in Roblox from the play sheet when there are no accounts", async () => {
    api.listAccounts.mockResolvedValue([]);
    api.searchGames.mockResolvedValue([gameSummaryB]);
    const user = userEvent.setup();
    await renderReady();

    await user.click(screen.getByRole("button", { name: "Play games" }));
    await screen.findByText("Beta Fixture");
    await user.click(screen.getByRole("button", { name: "Play Beta Fixture" }));
    const playDialog = openDialog();
    await within(playDialog).findByRole("heading", { name: "Who is playing?" });
    expect(within(playDialog).getByText(/No accounts yet\./)).toBeInTheDocument();
    await user.click(within(playDialog).getByRole("button", { name: "Open in Roblox" }));

    await waitFor(() => expect(api.openInRoblox).toHaveBeenCalledWith(202));
    expect(await screen.findByText("Roblox is opening!")).toBeInTheDocument();
  });
});

describe("running clients workspace", () => {
  it("lists processes with windows and focuses a window", async () => {
    api.scanClients.mockResolvedValue([
      { pid: 4242, name: "sober", cpuPercent: 5, memoryBytes: 512 * 1024 * 1024 },
    ]);
    api.listWindows.mockResolvedValue([
      { id: "0xabc", pid: 4242, title: "Roblox Fixture" },
    ]);
    const user = userEvent.setup();
    await renderReady();

    await user.click(screen.getByRole("button", { name: "Open games" }));
    expect(await screen.findByText("Roblox Fixture")).toBeInTheDocument();
    await user.click(screen.getByText("More details"));
    expect(screen.getByText("sober")).toBeInTheDocument();
    expect(screen.getByText("5.0%")).toBeInTheDocument();
    expect(screen.getByText("512.0 MiB")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Show Roblox Fixture" }));
    await waitFor(() => expect(api.focusWindow).toHaveBeenCalledWith("0xabc"));
    expect(await screen.findByText("Brought the game window to the front")).toBeInTheDocument();
  });

  it("explains when process monitoring is unsupported", async () => {
    api.bootstrap.mockResolvedValue(
      readyState({
        capabilities: {
          ...capabilities,
          processMonitoring: false,
          windowManagement: false,
        },
      }),
    );
    const user = userEvent.setup();
    await renderReady();
    expect(api.scanClients).not.toHaveBeenCalled();

    await user.click(screen.getByRole("button", { name: "Open games" }));
    expect(
      await screen.findByText(/can only see open games on Linux/),
    ).toBeInTheDocument();
    expect(api.scanClients).not.toHaveBeenCalled();
  });
});

describe("backup and restore workspace", () => {
  it("validates export passwords and exports an encrypted backup", async () => {
    const user = userEvent.setup();
    await renderReady();
    await user.click(screen.getByRole("button", { name: "Save a copy" }));

    await user.type(screen.getByLabelText("Password for this backup"), "short-pass");
    await user.type(screen.getByLabelText("Type the password again"), "other-pass");
    await user.click(screen.getByRole("button", { name: "Save backup" }));
    expect(
      await screen.findByText(
        "Use at least 12 characters or four words for the backup password.",
      ),
    ).toBeInTheDocument();
    expect(api.exportBackup).not.toHaveBeenCalled();

    await user.clear(screen.getByLabelText("Password for this backup"));
    await user.type(screen.getByLabelText("Password for this backup"), "backup-passphrase");
    await user.clear(screen.getByLabelText("Type the password again"));
    await user.type(screen.getByLabelText("Type the password again"), "other-passphrase");
    await user.click(screen.getByRole("button", { name: "Save backup" }));
    expect(
      await screen.findByText("The backup passwords are not the same. Try again."),
    ).toBeInTheDocument();
    expect(api.exportBackup).not.toHaveBeenCalled();

    await user.clear(screen.getByLabelText("Type the password again"));
    await user.type(screen.getByLabelText("Type the password again"), "backup-passphrase");
    chooseBackupDestinationMock.mockResolvedValueOnce("/tmp/althive-backup.json");
    await user.click(screen.getByRole("button", { name: "Save backup" }));
    await waitFor(() =>
      expect(api.exportBackup).toHaveBeenCalledWith(
        "/tmp/althive-backup.json",
        "backup-passphrase",
      ),
    );
    expect(await screen.findByText("Backup saved")).toBeInTheDocument();
  });

  it("rejects legacy RAM-encrypted files with a clear message", async () => {
    chooseImportFileMock.mockResolvedValueOnce("/tmp/accountdata.json");
    api.previewImport.mockRejectedValueOnce(
      new BridgeError("LEGACY_ENCRYPTED_UNSUPPORTED", "raw"),
    );
    const user = userEvent.setup();
    await renderReady();
    await user.click(screen.getByRole("button", { name: "Save a copy" }));

    await user.click(screen.getByRole("button", { name: "Choose file" }));
    expect(await screen.findByText("/tmp/accountdata.json")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Preview accounts" }));
    expect(
      await screen.findByText(/This old locked accounts file cannot be opened/),
    ).toBeInTheDocument();
    expect(api.previewImport).toHaveBeenCalledWith("/tmp/accountdata.json", null, null);
    expect(api.importAccounts).not.toHaveBeenCalled();
  });

  it("previews accounts, confirms a replace import, and shows the summary", async () => {
    chooseImportFileMock.mockResolvedValueOnce("/tmp/accountdata.json");
    api.importAccounts.mockResolvedValueOnce({
      accounts: [baseAccount],
      summary: { total: 3, added: 2, replaced: 0, skipped: 1 },
    });
    const user = userEvent.setup();
    await renderReady();
    await user.click(screen.getByRole("button", { name: "Save a copy" }));

    await user.click(screen.getByRole("button", { name: "Choose file" }));
    await screen.findByText("/tmp/accountdata.json");
    await user.click(screen.getByRole("radio", { name: /Replace all my accounts/ }));
    await user.click(screen.getByRole("button", { name: "Preview accounts" }));
    expect(
      await screen.findByRole("heading", { name: "Accounts found (1)" }),
    ).toBeInTheDocument();
    expect(await screen.findByText("Will replace")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Import selected (1)" }));

    const confirmDialog = openDialog();
    await within(confirmDialog).findByRole("heading", { name: "Replace all your accounts?" });
    expect(api.importAccounts).not.toHaveBeenCalled();
    await user.click(within(confirmDialog).getByRole("button", { name: "Replace accounts" }));
    await waitFor(() =>
      expect(api.importAccounts).toHaveBeenCalledWith(
        "/tmp/accountdata.json",
        null,
        null,
        "replace",
        [1001],
      ),
    );
    expect(
      await screen.findByText("Added 2 new accounts and updated 0. Skipped 1."),
    ).toBeInTheDocument();
    expect(screen.getByText("In the file: 3 · new: 2 · updated: 0 · skipped: 1")).toBeInTheDocument();
  });
});

describe("settings workspace", () => {
  it("validates refresh interval and saves preferences", async () => {
    const updateSettings = api.updateSettings;
    const user = userEvent.setup();
    await renderReady();
    await user.click(screen.getByRole("button", { name: "Settings" }));

    await user.click(screen.getByText("More options"));
    const refresh = screen.getByLabelText("Checking open games");
    await user.clear(refresh);
    await user.type(refresh, "61");
    await user.click(screen.getByRole("button", { name: "Save changes" }));
    expect(
      await screen.findByText("Please pick a number from 1 to 60."),
    ).toBeInTheDocument();
    expect(updateSettings).not.toHaveBeenCalled();

    await user.clear(refresh);
    await user.type(refresh, "30");
    await user.selectOptions(screen.getByLabelText("Colors"), "dark");
    await user.selectOptions(screen.getByLabelText("Language"), "de");
    await user.type(screen.getByLabelText("Roblox location (optional)"), "/usr/bin/sober");
    await user.click(screen.getByRole("checkbox", { name: /Less animation/ }));
    await user.click(screen.getByRole("button", { name: "Save changes" }));

    await waitFor(() =>
      expect(updateSettings).toHaveBeenCalledWith({
        theme: "dark",
        language: "de",
        launcherCommand: "/usr/bin/sober",
        confirmBeforeLaunch: true,
        reducedMotion: true,
        clientRefreshSeconds: 30,
        multiInstance: false,
        lowEndMode: false,
        simpleMode: true,
        autoLockMinutes: 15,
        lockOnMinimize: false,
        checkUpdates: true,
        skippedUpdateVersion: "",
        lastSeenVersion: "0.13.0",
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
        shortcuts: defaultSettings.shortcuts,
        clearClipboardAfterSave: false,
        autoBackupEnabled: false,
        autoBackupFolder: "",
        autoBackupKeep: 10,
        trayEnabled: false,
        startMinimized: false,
      }),
    );
    expect(await screen.findByText("Settings saved")).toBeInTheDocument();
    await screen.findByRole("heading", { level: 1, name: "Einstellungen" });
    expect(document.documentElement.dataset.theme).toBe("dark");
    expect(document.documentElement.dataset.reducedMotion).toBe("true");
    expect(document.documentElement.lang).toBe("de");
  });

  it("offers and saves low-end graphics mode on Windows", async () => {
    api.bootstrap.mockResolvedValue(
      readyState({ capabilities: { ...capabilities, platform: "windows" } }),
    );
    const user = userEvent.setup();
    await renderReady();
    await user.click(screen.getByRole("button", { name: "Settings" }));
    await user.click(screen.getByRole("checkbox", { name: /Low-end mode/ }));
    await user.click(screen.getByRole("button", { name: "Save changes" }));
    await waitFor(() =>
      expect(api.updateSettings).toHaveBeenCalledWith(
        expect.objectContaining({ lowEndMode: true }),
      ),
    );
  });

  it("confirms before installing an update, shows notes, and skips a version", async () => {
    api.checkForUpdates.mockResolvedValue({
      currentVersion: "0.13.0",
      latestVersion: "9.9.9",
      updateAvailable: true,
      downloadUrl: "https://example.invalid/get",
      releaseNotes: "- Faster clicking\n- New guide",
    });
    const user = userEvent.setup();
    await renderReady();

    const banner = await screen.findByRole("status");
    expect(
      within(banner).getByText("AltHive 9.9.9 is available. You are using 0.13.0."),
    ).toBeInTheDocument();

    await user.click(within(banner).getByRole("button", { name: "Get the update" }));
    const dialog = openDialog();
    expect(
      within(dialog).getByText("Update AltHive to 9.9.9?"),
    ).toBeInTheDocument();
    expect(within(dialog).getByText(/Faster clicking/)).toBeInTheDocument();
    expect(within(dialog).getByText(/New guide/)).toBeInTheDocument();
    expect(api.openExternalLink).not.toHaveBeenCalled();
    await user.click(within(dialog).getByRole("button", { name: "Open download page" }));
    await waitFor(() =>
      expect(api.openExternalLink).toHaveBeenCalledWith("https://example.invalid/get"),
    );

    await user.click(within(banner).getByRole("button", { name: "Skip this version" }));
    await waitFor(() =>
      expect(api.updateSettings).toHaveBeenCalledWith(
        expect.objectContaining({ skippedUpdateVersion: "9.9.9" }),
      ),
    );
    await waitFor(() =>
      expect(screen.queryByText(/AltHive 9\.9\.9 is available/)).not.toBeInTheDocument(),
    );
  });

  it("shows a short what's new log after the app updates to a new version", async () => {
    api.bootstrap.mockResolvedValue(
      readyState({
        settings: { ...defaultSettings, lastSeenVersion: "0.12.0" },
        capabilities: { ...capabilities, appVersion: "0.13.0" },
      }),
    );
    api.checkForUpdates.mockResolvedValue({
      currentVersion: "0.13.0",
      latestVersion: "v0.13.0",
      updateAvailable: false,
      downloadUrl: "https://example.invalid/release",
      releaseNotes: "- Faster auto clicker\n- New guide",
    });
    await renderReady();

    const dialog = openDialog();
    expect(within(dialog).getByText("What's new in AltHive 0.13.0")).toBeInTheDocument();
    expect(
      within(dialog).getByText("You updated from 0.12.0 to 0.13.0. Here is a short summary of this update."),
    ).toBeInTheDocument();
    expect(await within(dialog).findByText(/Faster auto clicker/)).toBeInTheDocument();
    await waitFor(() =>
      expect(api.updateSettings).toHaveBeenCalledWith(
        expect.objectContaining({ lastSeenVersion: "0.13.0" }),
      ),
    );
  });

  it("lists every past update on an Updates page below Safety and privacy", async () => {
    const user = userEvent.setup();
    await renderReady();

    const nav = screen.getByRole("navigation");
    const labels = within(nav)
      .getAllByRole("button")
      .map((button) => button.textContent ?? "");
    expect(labels.indexOf("Safety and privacy")).toBeLessThan(labels.indexOf("Updates"));
    expect(labels.indexOf("Updates")).toBeLessThan(labels.indexOf("Help and info"));

    await user.click(within(nav).getByRole("button", { name: "Updates" }));
    expect(await screen.findByText("v0.13.0")).toBeInTheDocument();
    expect(screen.getByText("In development")).toBeInTheDocument();
    expect(screen.getByText("You are on this version")).toBeInTheDocument();
    expect(screen.getByText("Sample change")).toBeInTheDocument();
    expect(screen.getByText("Work in progress")).toBeInTheDocument();
  });
});

describe("safety and privacy", () => {
  it("shows honest safety copy and saves auto-lock settings", async () => {
    const user = userEvent.setup();
    await renderReady();
    await user.click(screen.getByRole("button", { name: "Safety and privacy" }));

    expect(
      await screen.findByText("AltHive never asks for your Roblox password."),
    ).toBeInTheDocument();
    expect(screen.getByText("What stays on this computer")).toBeInTheDocument();
    expect(screen.getByText("What AltHive sends to Roblox")).toBeInTheDocument();
    expect(screen.getByText("If you forget your passphrase")).toBeInTheDocument();

    await user.selectOptions(screen.getByRole("combobox", { name: "Auto-lock" }), "5");
    await waitFor(() =>
      expect(api.updateSettings).toHaveBeenCalledWith(
        expect.objectContaining({ autoLockMinutes: 5 }),
      ),
    );

    await user.click(screen.getByRole("checkbox", { name: /Lock when I minimize/ }));
    await waitFor(() =>
      expect(api.updateSettings).toHaveBeenCalledWith(
        expect.objectContaining({ lockOnMinimize: true }),
      ),
    );
  });

  it("changes the passphrase from the safety page", async () => {
    const user = userEvent.setup();
    await renderReady();
    await user.click(screen.getByRole("button", { name: "Safety and privacy" }));
    await screen.findByText("AltHive never asks for your Roblox password.");

    await user.click(screen.getByRole("button", { name: "Change passphrase" }));
    const dialog = openDialog();
    await within(dialog).findByRole("heading", { name: "Change passphrase" });
    await user.type(within(dialog).getByLabelText("Current passphrase"), "old-passphrase-here");
    await user.type(within(dialog).getByLabelText("New passphrase (optional)"), "new-passphrase-here");
    await user.type(within(dialog).getByLabelText("Type the new passphrase again"), "other-phrase-here");
    await user.click(within(dialog).getByRole("button", { name: "Update passphrase" }));
    expect(
      await within(dialog).findByText("The passphrases are not the same. Try again."),
    ).toBeInTheDocument();

    await user.clear(within(dialog).getByLabelText("Type the new passphrase again"));
    await user.type(within(dialog).getByLabelText("Type the new passphrase again"), "new-passphrase-here");
    await user.click(within(dialog).getByRole("button", { name: "Update passphrase" }));
    await waitFor(() =>
      expect(api.changeVaultPassphrase).toHaveBeenCalledWith(
        "old-passphrase-here",
        "new-passphrase-here",
      ),
    );
    expect(await screen.findByText("Passphrase updated")).toBeInTheDocument();
  });

  it("changes the passphrase once without the old one and then sets up security questions", async () => {
    api.getRecoveryStatus.mockResolvedValue({
      configured: false,
      questionIds: [],
      recoveryKeyConfigured: true,
      oneTimePassphraseChangeAvailable: true,
    });
    api.setSecurityQuestions.mockResolvedValue(undefined);
    const user = userEvent.setup();
    await renderReady();
    await user.click(screen.getByRole("button", { name: "Safety and privacy" }));
    await screen.findByText(/You can set a new passphrase once without typing the old one/);

    await user.click(screen.getByRole("button", { name: "Change passphrase" }));
    const dialog = openDialog();
    await within(dialog).findByRole("heading", { name: "Change passphrase" });
    expect(within(dialog).queryByLabelText("Current passphrase")).not.toBeInTheDocument();
    await user.type(within(dialog).getByLabelText("New passphrase"), "new-passphrase-here");
    await user.type(within(dialog).getByLabelText("Type the new passphrase again"), "new-passphrase-here");
    await user.click(within(dialog).getByRole("button", { name: "Update passphrase" }));
    await waitFor(() =>
      expect(api.changeVaultPassphraseOnce).toHaveBeenCalledWith("new-passphrase-here"),
    );
    expect(api.changeVaultPassphrase).not.toHaveBeenCalled();

    const securityDialog = await screen.findByRole("dialog");
    expect(
      within(securityDialog).getByRole("heading", { name: "Set up security questions" }),
    ).toBeInTheDocument();
    expect(within(securityDialog).queryByLabelText("Current passphrase")).not.toBeInTheDocument();
    await user.selectOptions(within(securityDialog).getByLabelText("Question 1"), "first_pet");
    await user.selectOptions(within(securityDialog).getByLabelText("Question 2"), "first_job");
    await user.selectOptions(within(securityDialog).getByLabelText("Question 3"), "favorite_food");
    const answers = within(securityDialog).getAllByLabelText("Your answer");
    await user.type(answers[0]!, "Rex");
    await user.type(answers[1]!, "Bakery");
    await user.type(answers[2]!, "Pizza");
    await user.click(within(securityDialog).getByRole("button", { name: "Set up questions" }));
    await waitFor(() =>
      expect(api.setSecurityQuestions).toHaveBeenCalledWith("new-passphrase-here", [
        { questionId: "first_pet", answer: "Rex" },
        { questionId: "first_job", answer: "Bakery" },
        { questionId: "favorite_food", answer: "Pizza" },
      ]),
    );
  });

  it("offers the vault upgrade when encryption settings are older", async () => {
    api.bootstrap.mockResolvedValue(
      readyState({
        capabilities: { ...capabilities, vaultUpgradeAvailable: true },
      }),
    );
    const user = userEvent.setup();
    await renderReady();
    await user.click(screen.getByRole("button", { name: "Safety and privacy" }));

    expect(await screen.findByText("Make my vault stronger")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Upgrade my vault" }));
    const dialog = openDialog();
    await within(dialog).findByText(
      "Your vault uses older encryption settings. Upgrading takes a moment and keeps a recovery copy.",
    );
    await user.type(within(dialog).getByLabelText("Current passphrase"), "old-passphrase-here");
    await user.click(within(dialog).getByRole("button", { name: "Update passphrase" }));
    await waitFor(() =>
      expect(api.changeVaultPassphrase).toHaveBeenCalledWith("old-passphrase-here", null),
    );
  });
});

describe("home dashboard", () => {
  it("summarizes accounts, recent games, and quick navigation", async () => {
    api.getLibrary.mockResolvedValue({ favorites: [], recent: [gameLibA], savedPlaces: [], favoriteServers: [], lastServers: [] });
    const user = userEvent.setup();
    await renderReady();

    expect(await screen.findByText("Alpha Fixture")).toBeInTheDocument();
    expect(screen.getByText("Games you played")).toBeInTheDocument();
    expect(screen.getByText("Hi there!")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Notifications" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "View all" })).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: /Add an account/ }));
    const addDialog = openDialog();
    await within(addDialog).findByRole("heading", { name: "Add an account" });
    await user.click(within(addDialog).getByRole("button", { name: "Close" }));

    await user.click(screen.getByRole("button", { name: "My accounts" }));
    await screen.findByRole("heading", { level: 1, name: "My accounts" });
    await user.click(screen.getByRole("button", { name: "Play games" }));
    await screen.findByRole("heading", { level: 1, name: "Play games" });
  });

  it("shows View all on Home when there are more than four accounts", async () => {
    const accounts = Array.from({ length: 5 }, (_, index) => ({
      ...baseAccount,
      userId: 1001 + index,
      username: `user_${index}`,
      alias: `Alt ${index}`,
      lastUsedAt: `2026-01-0${index + 1}T00:00:00Z`,
    }));
    api.listAccounts.mockResolvedValue(accounts);
    const user = userEvent.setup();
    await renderReady();

    expect(await screen.findByText("Alt 4")).toBeInTheDocument();
    expect(screen.queryByText("Alt 0")).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "View all" }));
    await screen.findByRole("heading", { level: 1, name: "My accounts" });
    expect(await screen.findByText("Alt 0")).toBeInTheDocument();
  });

  it("adds a disconnect notice to the bell when an online account goes offline", async () => {
    api.getPresence
      .mockResolvedValueOnce([
        {
          userId: 1001,
          presenceType: 2,
          placeId: 10,
          rootPlaceId: 10,
          gameId: "job-1",
          universeId: 9,
          lastLocation: "Obby",
          lastOnline: "",
        },
      ])
      .mockResolvedValue([
        {
          userId: 1001,
          presenceType: 0,
          placeId: null,
          rootPlaceId: null,
          gameId: null,
          universeId: null,
          lastLocation: "",
          lastOnline: "",
        },
      ]);
    vi.useFakeTimers({ shouldAdvanceTime: true });
    try {
      render(<App />);
      await screen.findByRole("heading", { level: 1, name: "Home" });
      await waitFor(() => expect(api.getPresence).toHaveBeenCalledTimes(1));
      await act(async () => {
        await vi.advanceTimersByTimeAsync(30_000);
      });
      await waitFor(() => expect(api.getPresence).toHaveBeenCalledTimes(2));

      const bell = await screen.findByRole("button", { name: "Notifications (1)" });
      fireEvent.click(bell);
      expect(screen.getByText("Main got disconnected")).toBeInTheDocument();
    } finally {
      vi.useRealTimers();
    }
  });

  it("plays the last game again in one click", async () => {
    api.bootstrap.mockResolvedValue(
      readyState({
        settings: {
          ...defaultSettings,
          lastPlayedGame: { universeId: 500, placeId: 201, name: "Alpha Fixture", userId: 1001 },
        },
      }),
    );
    const user = userEvent.setup();
    await renderReady();

    expect(await screen.findByText("Last played: Alpha Fixture")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Play again" }));
    await waitFor(() =>
      expect(api.launchGame).toHaveBeenCalledWith(1001, {
        kind: "place",
        placeId: 201,
        jobId: null,
      }),
    );
    expect(await screen.findByText("Roblox is opening as Main!")).toBeInTheDocument();
  });

  it("asks to fix the login before playing again with an expired account", async () => {
    api.listAccounts.mockResolvedValue([expiredAccount]);
    api.bootstrap.mockResolvedValue(
      readyState({
        settings: {
          ...defaultSettings,
          lastPlayedGame: { universeId: 500, placeId: 201, name: "Alpha Fixture", userId: 1001 },
        },
      }),
    );
    const user = userEvent.setup();
    await renderReady();

    await user.click(screen.getByRole("button", { name: "Fix login to play again" }));
    const dialog = openDialog();
    await within(dialog).findByRole("heading", { name: "Update Main's account key" });
    expect(api.launchGame).not.toHaveBeenCalled();
  });

  it("opens the shared play sheet from Home", async () => {
    api.searchGames.mockResolvedValue([gameSummaryA]);
    const user = userEvent.setup();
    await renderReady();

    await user.click(screen.getByRole("button", { name: /Play a game/ }));
    const playDialog = openDialog();
    await within(playDialog).findByRole("heading", { name: "Choose a game" });
    await screen.findByText("Alpha Fixture");
    await user.click(within(playDialog).getByRole("button", { name: "Play Alpha Fixture" }));
    await within(playDialog).findByRole("heading", { name: "Who is playing?" });
    await user.click(within(playDialog).getByRole("button", { name: /Main/ }));
    await within(playDialog).findByText("You are joining Alpha Fixture as Main.");
    await user.click(within(playDialog).getByRole("button", { name: "Play now" }));
    await waitFor(() =>
      expect(api.launchGame).toHaveBeenCalledWith(1001, {
        kind: "place",
        placeId: 201,
        jobId: null,
      }),
    );
  });
});

describe("diagnostics workspace", () => {
  it("displays capabilities and supports copy and save", async () => {
    api.bootstrap.mockResolvedValue(
      readyState({ settings: { ...defaultSettings, simpleMode: false } }),
    );
    chooseDiagnosticsDestinationMock.mockResolvedValueOnce("/tmp/althive-report.txt");
    const user = userEvent.setup();
    const writeText = vi
      .spyOn(navigator.clipboard, "writeText")
      .mockResolvedValue(undefined);
    await renderReady();
    await user.click(screen.getByRole("button", { name: "Help and info" }));

    const diagnostics = "AltHive 0.13.0\nPlatform: linux (x86_64)\n";
    expect(await screen.findByText(/AltHive 0\.13\.0/)).toBeInTheDocument();
    await waitFor(() =>
      expect(screen.getByRole("button", { name: "Copy info" })).toBeEnabled(),
    );
    await user.click(screen.getByRole("button", { name: "Copy info" }));
    await waitFor(() => expect(writeText).toHaveBeenCalledWith(diagnostics));
    expect(await screen.findByText("Info copied")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Save info" }));
    await waitFor(() =>
      expect(api.exportDiagnostics).toHaveBeenCalledWith("/tmp/althive-report.txt"),
    );
    expect(await screen.findByText("Info saved")).toBeInTheDocument();
  });

  it("hides the raw report while simple mode is on", async () => {
    const user = userEvent.setup();
    await renderReady();
    await user.click(screen.getByRole("button", { name: "Help and info" }));

    expect(await screen.findByText("What works on this computer")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Copy info" })).not.toBeInTheDocument();
  });
});
describe("secret key field and keyboard shortcuts", () => {
  it("masks the account key by default, toggles visibility, and pastes from the clipboard", async () => {
    const user = userEvent.setup();
    vi.spyOn(navigator.clipboard, "readText").mockResolvedValue("synthetic-pasted-key");
    vi.spyOn(navigator.clipboard, "writeText").mockResolvedValue(undefined);
    await renderReady();
    await user.click(screen.getByRole("button", { name: "My accounts" }));
    await screen.findByText(/@fixture_user/);
    await user.click(screen.getByRole("button", { name: "Add account" }));
    const addDialog = openDialog();
    await within(addDialog).findByRole("heading", { name: "Add an account" });
    await user.click(
      within(addDialog).getByRole("button", { name: /Add for later with an account key/ }),
    );

    const keyField = within(addDialog).getByLabelText("Account key");
    expect(keyField).toHaveAttribute("type", "password");

    await user.click(within(addDialog).getByRole("button", { name: "Show key" }));
    expect(keyField).toHaveAttribute("type", "text");
    await user.click(within(addDialog).getByRole("button", { name: "Hide key" }));
    expect(keyField).toHaveAttribute("type", "password");

    await user.click(within(addDialog).getByRole("button", { name: "Paste key" }));
    await waitFor(() => expect(keyField).toHaveValue("synthetic-pasted-key"));
    expect(keyField).toHaveAttribute("type", "password");

    await user.click(within(addDialog).getByRole("button", { name: "Add account" }));
    await waitFor(() =>
      expect(api.addAccount).toHaveBeenCalledWith(
        expect.objectContaining({ securityToken: "synthetic-pasted-key" }),
      ),
    );
    await within(addDialog).findByText("Account added");
  });

  it("clears the key field after updating and offers clipboard clearing", async () => {
    const user = userEvent.setup();
    vi.spyOn(navigator.clipboard, "readText").mockResolvedValue("");
    const writeText = vi.spyOn(navigator.clipboard, "writeText").mockResolvedValue(undefined);
    await renderReady();
    await user.click(screen.getByRole("button", { name: "My accounts" }));
    await screen.findByText(/@fixture_user/);
    await user.click(screen.getByRole("button", { name: "More Main" }));
    await user.click(screen.getByRole("menuitem", { name: "Update account key" }));
    const keyDialog = openDialog();
    await within(keyDialog).findByRole("heading", { name: "Update Main's account key" });
    const keyField = within(keyDialog).getByLabelText("Account key");
    expect(keyField).toHaveAttribute("type", "password");
    await user.type(keyField, "synthetic-updated-key");
    await user.click(within(keyDialog).getByRole("button", { name: "Clear clipboard" }));
    await waitFor(() => expect(writeText).toHaveBeenCalledWith(""));
    await user.click(within(keyDialog).getByRole("button", { name: "Update account key" }));
    await waitFor(() =>
      expect(api.updateAccountKey).toHaveBeenCalledWith(1001, "synthetic-updated-key"),
    );
    await waitFor(() =>
      expect(screen.queryByRole("heading", { name: "Update Main's account key" })).not.toBeInTheDocument(),
    );
    await user.click(screen.getByRole("button", { name: "More Main" }));
    await user.click(screen.getByRole("menuitem", { name: "Update account key" }));
    const reopened = openDialog();
    expect(within(reopened).getByLabelText("Account key")).toHaveValue("");
  });

  it("locks with Ctrl+L and shows shortcut help with ?", async () => {
    await renderReady();
    fireEvent.keyDown(window, { key: "?", shiftKey: true });
    const helpDialog = openDialog();
    expect(await within(helpDialog).findByRole("heading", { name: "Keyboard shortcuts" })).toBeInTheDocument();
    expect(within(helpDialog).getByText("Lock AltHive")).toBeInTheDocument();
    fireEvent.keyDown(helpDialog, { key: "Escape" });

    fireEvent.keyDown(window, { key: "l", ctrlKey: true });
    await waitFor(() => expect(api.lockVault).toHaveBeenCalled());
  });

  it("opens the quick jump palette with Ctrl+K", async () => {
    const user = userEvent.setup();
    await renderReady();
    fireEvent.keyDown(window, { key: "k", ctrlKey: true });
    const palette = openDialog();
    expect(await within(palette).findByRole("heading", { name: "Jump to" })).toBeInTheDocument();
    const input = within(palette).getByLabelText("Type a page or account name");
    await user.type(input, "Settings");
    await user.click(within(palette).getByRole("button", { name: "Settings" }));
    await screen.findByRole("heading", { level: 1, name: "Settings" });
  });

  it("shows security questions right after creating a vault and saves them", async () => {
    api.bootstrap.mockResolvedValue(
      readyState({ vaultExists: false, unlocked: false }),
    );
    const user = userEvent.setup();
    render(<App />);

    await screen.findByRole("heading", { name: "Welcome to AltHive!" });
    await user.type(screen.getByLabelText("Passphrase"), "longpassword");
    await user.type(screen.getByLabelText("Type passphrase again"), "longpassword");
    await user.click(screen.getByRole("button", { name: "Start using AltHive" }));

    const recoveryDialog = await screen.findByRole("dialog");
    expect(
      within(recoveryDialog).getByRole("heading", { name: "Your recovery code" }),
    ).toBeInTheDocument();
    expect(
      within(recoveryDialog).getAllByText("ABCD-EFGH-JKMN-PQRS-TVWX-YZ23-4567-89AB").length,
    ).toBeGreaterThan(0);
    expect(within(recoveryDialog).getByRole("button", { name: "Done" })).toBeDisabled();
    await user.click(within(recoveryDialog).getByRole("checkbox"));
    await user.click(within(recoveryDialog).getByRole("button", { name: "Done" }));

    const dialog = await screen.findByRole("dialog");
    expect(
      within(dialog).getByRole("heading", { name: "Set up security questions" }),
    ).toBeInTheDocument();
    expect(
      within(dialog).getByText("If you skip this, you cannot reset a forgotten passphrase."),
    ).toBeInTheDocument();
    expect(within(dialog).queryByLabelText("Current passphrase")).not.toBeInTheDocument();

    const selects = [
      within(dialog).getByLabelText("Question 1"),
      within(dialog).getByLabelText("Question 2"),
      within(dialog).getByLabelText("Question 3"),
    ];
    await user.selectOptions(selects[0]!, "first_pet");
    await user.selectOptions(selects[1]!, "first_job");
    await user.selectOptions(selects[2]!, "favorite_food");
    const answers = within(dialog).getAllByLabelText("Your answer");
    await user.type(answers[0]!, "Rex");
    await user.type(answers[1]!, "Bakery");
    await user.type(answers[2]!, "Pizza");
    await user.click(within(dialog).getByRole("button", { name: "Set up questions" }));

    await waitFor(() =>
      expect(api.setSecurityQuestions).toHaveBeenCalledWith("longpassword", [
        { questionId: "first_pet", answer: "Rex" },
        { questionId: "first_job", answer: "Bakery" },
        { questionId: "favorite_food", answer: "Pizza" },
      ]),
    );
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
  });

  it("asks for unconfigured questions after unlocking an existing vault", async () => {
    api.bootstrap.mockResolvedValue(
      readyState({ vaultExists: true, unlocked: false }),
    );
    api.getRecoveryStatus.mockResolvedValue({
      configured: false,
      questionIds: [],
      recoveryKeyConfigured: false,
    });
    const user = userEvent.setup();
    render(<App />);

    await screen.findByRole("heading", { name: "Welcome back!" });
    await user.type(screen.getByLabelText("Passphrase"), "good-password");
    await user.click(screen.getByRole("button", { name: "Open my accounts" }));

    const dialog = await screen.findByRole("dialog");
    expect(within(dialog).getByRole("heading", { name: "Set up security questions" })).toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: "Skip for now" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
  });

  it("opens the recovery questions after three wrong passphrase attempts", async () => {
    api.bootstrap.mockResolvedValue(
      readyState({ vaultExists: true, unlocked: false }),
    );
    api.unlockVault.mockRejectedValue(new BridgeError("VAULT_AUTH_FAILED", "raw failure"));
    const user = userEvent.setup();
    render(<App />);

    await screen.findByRole("heading", { name: "Welcome back!" });
    for (let attempt = 1; attempt <= 3; attempt += 1) {
      const field = screen.getByLabelText("Passphrase");
      await user.clear(field);
      await user.type(field, `wrong-password-${attempt}`);
      await user.click(screen.getByRole("button", { name: "Open my accounts" }));
      await waitFor(() => expect(api.unlockVault).toHaveBeenCalledTimes(attempt));
      if (attempt < 3) {
        await screen.findByText("That passphrase is not right. Try again.");
      }
    }

    await screen.findByRole("heading", { name: "Reset your passphrase" });
    expect(await screen.findByLabelText(/first pet/i)).toBeInTheDocument();
    expect(screen.getByLabelText(/first job/i)).toBeInTheDocument();
    expect(screen.getByLabelText(/favorite food/i)).toBeInTheDocument();
  });

  it("resets a forgotten passphrase with the security questions", async () => {
    api.bootstrap.mockResolvedValue(
      readyState({ vaultExists: true, unlocked: false }),
    );
    api.getRecoveryStatus.mockResolvedValue({
      configured: true,
      questionIds: ["favorite_food", "first_job", "first_pet"],
      recoveryKeyConfigured: true,
    });
    api.resetPassphraseWithAnswers.mockResolvedValue([baseAccount]);
    const user = userEvent.setup();
    render(<App />);

    await screen.findByRole("heading", { name: "Welcome back!" });
    await user.click(screen.getByRole("button", { name: "Forgot passphrase?" }));
    await screen.findByRole("heading", { name: "Reset your passphrase" });
    await user.type(await screen.findByLabelText(/first pet/i), "Rex");
    await user.type(screen.getByLabelText(/first job/i), "Bakery");
    await user.type(screen.getByLabelText(/favorite food/i), "Pizza");
    await user.type(screen.getByLabelText("Passphrase"), "four random words here");
    await user.type(screen.getByLabelText("Type passphrase again"), "four random words here");
    await user.click(screen.getByRole("button", { name: "Reset passphrase and open" }));

    await waitFor(() =>
      expect(api.resetPassphraseWithAnswers).toHaveBeenCalledWith(
        expect.arrayContaining([
          { questionId: "first_pet", answer: "Rex" },
          { questionId: "first_job", answer: "Bakery" },
          { questionId: "favorite_food", answer: "Pizza" },
        ]),
        "four random words here",
      ),
    );
    await screen.findByRole("heading", { level: 1, name: "Home" });
  });

  it("explains when recovery questions are not set up", async () => {
    api.bootstrap.mockResolvedValue(
      readyState({ vaultExists: true, unlocked: false }),
    );
    api.getRecoveryStatus.mockResolvedValue({
      configured: false,
      questionIds: [],
      recoveryKeyConfigured: false,
    });
    const user = userEvent.setup();
    render(<App />);

    await screen.findByRole("heading", { name: "Welcome back!" });
    await user.click(screen.getByRole("button", { name: "Forgot passphrase?" }));
    expect(
      await screen.findByText(/No security questions or recovery code are set up for this vault/),
    ).toBeInTheDocument();
  });

  it("resets a forgotten passphrase with the offline recovery code", async () => {
    api.bootstrap.mockResolvedValue(
      readyState({ vaultExists: true, unlocked: false }),
    );
    const user = userEvent.setup();
    render(<App />);

    await screen.findByRole("heading", { name: "Welcome back!" });
    await user.click(screen.getByRole("button", { name: "Forgot passphrase?" }));
    await screen.findByRole("heading", { name: "Reset your passphrase" });
    await user.click(await screen.findByRole("button", { name: "Use recovery code" }));
    await user.type(
      screen.getByLabelText("Recovery code"),
      "abcd efgh jkmn pqrs tvwx yz23 4567 89ab",
    );
    await user.type(screen.getByLabelText("Passphrase"), "four random words here");
    await user.type(screen.getByLabelText("Type passphrase again"), "four random words here");
    await user.click(screen.getByRole("button", { name: "Reset passphrase and open" }));

    await waitFor(() =>
      expect(api.resetPassphraseWithRecoveryKey).toHaveBeenCalledWith(
        "abcd efgh jkmn pqrs tvwx yz23 4567 89ab",
        "four random words here",
      ),
    );
    await screen.findByRole("heading", { level: 1, name: "Home" });
  });

  it("shows online presence on account cards", async () => {
    api.getPresence.mockResolvedValue([
      {
        userId: 1001,
        presenceType: 2,
        placeId: 10,
        rootPlaceId: 10,
        gameId: "job-1",
        universeId: 9,
        lastLocation: "Obby",
        lastOnline: "",
      },
    ]);
    const user = userEvent.setup();
    await renderReady();
    await user.click(screen.getByRole("button", { name: "My accounts" }));
    // An account that is in use shows a red status badge instead of "Ready to play".
    expect(await screen.findByText("Playing Obby now")).toBeInTheDocument();
    expect(screen.getByText("In use")).toBeInTheDocument();
    expect(screen.queryByText("Ready to play")).not.toBeInTheDocument();
  });

  it("opens the welcome guide and moves to the page each step explains", async () => {
    const user = userEvent.setup();
    await renderReady();
    await user.click(screen.getByRole("button", { name: "Show welcome guide" }));
    expect(await screen.findByText("Home: your starting page")).toBeInTheDocument();
    expect(screen.getByText("On this page: Home")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Next" }));
    expect(await screen.findByText("My accounts: your saved Roblox accounts")).toBeInTheDocument();
    expect(screen.getByRole("heading", { level: 1, name: "My accounts" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Back" }));
    expect(await screen.findByText("Home: your starting page")).toBeInTheDocument();
    expect(screen.getByRole("heading", { level: 1, name: "Home" })).toBeInTheDocument();
  });

  it("changes a keyboard shortcut in the Keyboard Shortcuts section", async () => {
    const user = userEvent.setup();
    await renderReady();
    await user.click(screen.getByRole("button", { name: "Settings" }));
    await screen.findByRole("heading", { name: "Keyboard Shortcuts" });
    const lockLabel = screen.getByText("Lock AltHive");
    const lockRow = lockLabel.closest("li");
    expect(lockRow).not.toBeNull();
    await user.click(within(lockRow as HTMLElement).getByRole("button", { name: "Change" }));
    fireEvent.keyDown(window, { key: "l", ctrlKey: true, altKey: true });
    expect(within(lockRow as HTMLElement).getByText("Alt")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Save changes" }));
    await waitFor(() =>
      expect(api.updateSettings).toHaveBeenCalledWith(
        expect.objectContaining({
          shortcuts: expect.objectContaining({ lockVault: "Mod+Alt+L" }),
        }),
      ),
    );
  });

  it("toggles the auto clicker from settings", async () => {
    api.bootstrap.mockResolvedValue(
      readyState({ capabilities: { ...capabilities, platform: "windows" } }),
    );
    const user = userEvent.setup();
    await renderReady();
    await user.click(screen.getByRole("button", { name: "Settings" }));
    const toggle = await screen.findByRole("button", { name: "Turn on auto clicker" });
    await waitFor(() => expect(toggle).toBeEnabled());
    await user.click(toggle);
    await waitFor(() =>
      expect(api.setAutoClicker).toHaveBeenCalledWith(
        true,
        1,
        "roblox_windows",
        50,
        50,
        0,
      ),
    );
    expect(await screen.findByRole("button", { name: "Turn off auto clicker" })).toBeInTheDocument();
  });
});
