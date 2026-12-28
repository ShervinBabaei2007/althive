import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi, type Mock } from "vitest";

import App from "./App";
import { BridgeError, bridge } from "./bridge";
import {
  chooseBackupDestination,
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
      listAccounts: vi.fn(),
      addAccount: vi.fn(),
      updateAccount: vi.fn(),
      removeAccount: vi.fn(),
      validateAccounts: vi.fn(),
      importAccounts: vi.fn(),
      exportBackup: vi.fn(),
      searchGames: vi.fn(),
      getServers: vi.fn(),
      resolvePrivateLink: vi.fn(),
      launchGame: vi.fn(),
      scanClients: vi.fn(),
      listWindows: vi.fn(),
      focusWindow: vi.fn(),
      getLibrary: vi.fn(),
      toggleFavorite: vi.fn(),
      recordRecent: vi.fn(),
      clearRecent: vi.fn(),
      savePlace: vi.fn(),
      removeSavedPlace: vi.fn(),
      getSettings: vi.fn(),
      updateSettings: vi.fn(),
      getCapabilities: vi.fn(),
      getDiagnosticsText: vi.fn(),
      exportDiagnostics: vi.fn(),
    },
  };
});

vi.mock("./dialogs", () => ({
  chooseImportFile: vi.fn(),
  chooseBackupDestination: vi.fn(),
  chooseDiagnosticsDestination: vi.fn(),
}));

function mockOf<K extends keyof typeof bridge>(key: K): Mock {
  return bridge[key] as unknown as Mock;
}

const api = {
  bootstrap: mockOf("bootstrap"),
  createVault: mockOf("createVault"),
  unlockVault: mockOf("unlockVault"),
  lockVault: mockOf("lockVault"),
  listAccounts: mockOf("listAccounts"),
  addAccount: mockOf("addAccount"),
  updateAccount: mockOf("updateAccount"),
  removeAccount: mockOf("removeAccount"),
  validateAccounts: mockOf("validateAccounts"),
  importAccounts: mockOf("importAccounts"),
  exportBackup: mockOf("exportBackup"),
  searchGames: mockOf("searchGames"),
  getServers: mockOf("getServers"),
  resolvePrivateLink: mockOf("resolvePrivateLink"),
  launchGame: mockOf("launchGame"),
  scanClients: mockOf("scanClients"),
  listWindows: mockOf("listWindows"),
  focusWindow: mockOf("focusWindow"),
  getLibrary: mockOf("getLibrary"),
  toggleFavorite: mockOf("toggleFavorite"),
  recordRecent: mockOf("recordRecent"),
  clearRecent: mockOf("clearRecent"),
  savePlace: mockOf("savePlace"),
  removeSavedPlace: mockOf("removeSavedPlace"),
  getCapabilities: mockOf("getCapabilities"),
  getDiagnosticsText: mockOf("getDiagnosticsText"),
  exportDiagnostics: mockOf("exportDiagnostics"),
  getSettings: mockOf("getSettings"),
  updateSettings: mockOf("updateSettings"),
};

const chooseImportFileMock = vi.mocked(chooseImportFile);
const chooseBackupDestinationMock = vi.mocked(chooseBackupDestination);
const chooseDiagnosticsDestinationMock = vi.mocked(chooseDiagnosticsDestination);

const defaultSettings: AppSettings = {
  theme: "system",
  language: "en",
  launcherCommand: "",
  confirmBeforeLaunch: true,
  reducedMotion: false,
  clientRefreshSeconds: 2,
  lowEndMode: false,
  multiInstance: false,
};

const capabilities: CapabilityReport = {
  appVersion: "0.1.0",
  platform: "linux",
  arch: "x86_64",
  processMonitoring: true,
  windowManagement: true,
  launcherKind: "sober",
  vaultInitialized: true,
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
};

const emptyLibrary: GameLibraryData = { favorites: [], recent: [], savedPlaces: [] };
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

  api.bootstrap.mockResolvedValue(readyState());
  api.createVault.mockResolvedValue([baseAccount]);
  api.unlockVault.mockResolvedValue([baseAccount]);
  api.lockVault.mockResolvedValue(undefined);
  api.listAccounts.mockResolvedValue([baseAccount]);
  api.addAccount.mockResolvedValue(secondAccount);
  api.updateAccount.mockResolvedValue(baseAccount);
  api.removeAccount.mockResolvedValue(undefined);
  api.validateAccounts.mockResolvedValue({ accounts: [], failures: [] });
  api.importAccounts.mockResolvedValue({
    accounts: [baseAccount],
    summary: { total: 1, added: 0, replaced: 0, skipped: 0 },
  });
  api.exportBackup.mockResolvedValue(undefined);
  api.searchGames.mockResolvedValue([]);
  api.getServers.mockResolvedValue({ servers: [], nextPageCursor: null });
  api.resolvePrivateLink.mockResolvedValue({ placeId: 202, linkCode: "code-1" });
  api.launchGame.mockResolvedValue({ pid: 4321, account: baseAccount });
  api.scanClients.mockResolvedValue([]);
  api.listWindows.mockResolvedValue([]);
  api.focusWindow.mockResolvedValue(undefined);
  api.getLibrary.mockResolvedValue(emptyLibrary);
  api.toggleFavorite.mockResolvedValue(true);
  api.recordRecent.mockResolvedValue(undefined);
  api.clearRecent.mockResolvedValue(undefined);
  api.savePlace.mockResolvedValue(emptyLibrary);
  api.removeSavedPlace.mockResolvedValue(emptyLibrary);
  api.getCapabilities.mockResolvedValue(capabilities);
  api.getDiagnosticsText.mockResolvedValue("AltHive 0.1.0\nPlatform: linux (x86_64)\n");
  api.exportDiagnostics.mockResolvedValue(undefined);
  api.getSettings.mockResolvedValue({ ...defaultSettings });
  api.updateSettings.mockImplementation((settings: AppSettings) =>
    Promise.resolve(settings),
  );

  chooseImportFileMock.mockResolvedValue(null);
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
    await user.type(screen.getByLabelText("Password"), "short");
    await user.type(screen.getByLabelText("Type password again"), "short");
    await user.click(screen.getByRole("button", { name: "Start using AltHive" }));
    expect(screen.getByText("Use at least 8 letters or numbers.")).toBeInTheDocument();
    expect(api.createVault).not.toHaveBeenCalled();

    await user.clear(screen.getByLabelText("Password"));
    await user.type(screen.getByLabelText("Password"), "longpassword");
    await user.clear(screen.getByLabelText("Type password again"));
    await user.type(screen.getByLabelText("Type password again"), "differentpass");
    await user.click(screen.getByRole("button", { name: "Start using AltHive" }));
    expect(screen.getByText("The passwords are not the same. Try again.")).toBeInTheDocument();
    expect(api.createVault).not.toHaveBeenCalled();

    await user.clear(screen.getByLabelText("Type password again"));
    await user.type(screen.getByLabelText("Type password again"), "longpassword");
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
    expect(screen.getByText("Type your password first.")).toBeInTheDocument();
    expect(api.unlockVault).not.toHaveBeenCalled();

    await user.type(screen.getByLabelText("Password"), "wrong-password");
    await user.click(screen.getByRole("button", { name: "Open my accounts" }));
    await screen.findByText("That password is not right. Try again.");
    expect(api.unlockVault).toHaveBeenNthCalledWith(1, "wrong-password");

    await user.clear(screen.getByLabelText("Password"));
    await user.type(screen.getByLabelText("Password"), "good-password");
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
    await within(addDialog).findByRole("heading", { name: "Add account" });
    await user.type(
      within(addDialog).getByLabelText("Roblox login code"),
      "synthetic-cookie",
    );
    await user.type(within(addDialog).getByLabelText("Nickname (optional)"), "Second");
    await user.type(within(addDialog).getByLabelText("Group (optional)"), "Alts");
    await user.click(within(addDialog).getByRole("button", { name: "Add account" }));
    await waitFor(() =>
      expect(api.addAccount).toHaveBeenCalledWith({
        securityToken: "synthetic-cookie",
        alias: "Second",
        group: "Alts",
        description: "",
      }),
    );
    expect(await screen.findByText("Second")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Play Main" }));
    const launchDialog = openDialog();
    await within(launchDialog).findByRole("heading", { name: "Play as Main" });
    await user.type(within(launchDialog).getByLabelText("Game ID"), "1818");
    await user.click(within(launchDialog).getByRole("button", { name: "Play now" }));

    const confirmDialog = openDialog();
    await within(confirmDialog).findByRole("heading", { name: "Open Roblox?" });
    api.launchGame.mockResolvedValueOnce({
      pid: 4321,
      account: { ...baseAccount, lastUsedAt: "2026-02-01T10:00:00Z" },
    });
    await user.click(within(confirmDialog).getByRole("button", { name: "Play now" }));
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
    await user.click(screen.getByRole("button", { name: "Check Main" }));
    expect(await screen.findByText("Checked 1 accounts.")).toBeInTheDocument();
    expect(api.validateAccounts).toHaveBeenCalledWith([1001]);

    await user.click(screen.getByRole("button", { name: "Remove Second" }));
    const removeDialog = openDialog();
    await within(removeDialog).findByRole("heading", { name: "Remove this account?" });
    await user.click(within(removeDialog).getByRole("button", { name: "Remove account" }));
    await waitFor(() => expect(api.removeAccount).toHaveBeenCalledWith(2002));
    await waitFor(() => expect(screen.queryByText("Second")).not.toBeInTheDocument());
    expect(await screen.findByText("Account removed")).toBeInTheDocument();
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
    });
    api.savePlace.mockResolvedValue({
      favorites: [],
      recent: [],
      savedPlaces: [savedPlace],
    });
    const user = userEvent.setup();
    await renderReady();
    await user.click(screen.getByRole("button", { name: "My accounts" }));
    await screen.findByText(/@fixture_user/);

    await user.click(screen.getByRole("button", { name: "Play Main" }));
    const launchDialog = openDialog();
    await within(launchDialog).findByRole("heading", { name: "Play as Main" });
    expect(within(launchDialog).getByText("Crossroads")).toBeInTheDocument();

    await user.click(within(launchDialog).getByRole("button", { name: "Use Crossroads" }));
    expect(within(launchDialog).getByLabelText("Game ID")).toHaveValue("1818");

    await user.click(within(launchDialog).getByRole("button", { name: "Play Crossroads" }));
    await waitFor(() =>
      expect(api.launchGame).toHaveBeenCalledWith(1001, {
        kind: "place",
        placeId: 1818,
        jobId: null,
      }),
    );

    await user.click(screen.getByRole("button", { name: "Play Main" }));
    const manualDialog = openDialog();
    await user.type(within(manualDialog).getByLabelText("Game ID"), "999");
    await user.click(within(manualDialog).getByRole("button", { name: "Play now" }));
    await waitFor(() => expect(api.savePlace).toHaveBeenCalledWith(999));
  });

  it("updates account health when validation reports an expired cookie", async () => {
    api.validateAccounts.mockResolvedValueOnce({
      accounts: [
        {
          ...baseAccount,
          valid: false,
          health: "expired",
          lastValidatedAt: "2026-02-01T10:05:00Z",
        },
      ],
      failures: [
        { userId: 1001, message: "This account cookie is invalid or has expired" },
      ],
    });
    const user = userEvent.setup();
    await renderReady();
    await user.click(screen.getByRole("button", { name: "My accounts" }));
    expect(await screen.findByText("Ready to play")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Check Main" }));
    expect(
      await screen.findByText(
        "Could not check this account: This account cookie is invalid or has expired",
      ),
    ).toBeInTheDocument();
    expect(await screen.findByText("Needs new login")).toBeInTheDocument();
    expect(screen.queryByText("Checked 1 accounts.")).not.toBeInTheDocument();
  });

  it("resolves a private server link with the launching account", async () => {
    api.bootstrap.mockResolvedValue(
      readyState({ settings: { ...defaultSettings, confirmBeforeLaunch: false } }),
    );
    const user = userEvent.setup();
    await renderReady();
    await user.click(screen.getByRole("button", { name: "My accounts" }));
    await screen.findByText(/@fixture_user/);

    await user.click(screen.getByRole("button", { name: "Play Main" }));
    const launchDialog = openDialog();
    await within(launchDialog).findByRole("heading", { name: "Play as Main" });
    await user.click(within(launchDialog).getByLabelText("In a private server"));
    const link = "https://www.roblox.com/share?code=abc123&type=Server";
    await user.type(
      within(launchDialog).getByLabelText("Private server link or code"),
      link,
    );
    await user.click(within(launchDialog).getByRole("button", { name: "Play now" }));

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
});

describe("games workspace", () => {
  it("searches, launches with an account, and joins a server", async () => {
    api.bootstrap.mockResolvedValue(
      readyState({ settings: { ...defaultSettings, confirmBeforeLaunch: false } }),
    );
    api.searchGames.mockImplementation((query: unknown) =>
      Promise.resolve(query === "quest" ? [gameSummaryB] : [gameSummaryA]),
    );
    api.getLibrary
      .mockResolvedValueOnce(emptyLibrary)
      .mockResolvedValue({ favorites: [], recent: [gameLibB], savedPlaces: [] });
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
    const pickerDialog = openDialog();
    await within(pickerDialog).findByRole("heading", { name: "Who is playing?" });
    await user.click(within(pickerDialog).getByRole("button", { name: /Main/ }));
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
      .mockResolvedValue({ favorites: [gameLibA], recent: [], savedPlaces: [] });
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
    expect(await screen.findByText("sober")).toBeInTheDocument();
    expect(screen.getByText("5.0%")).toBeInTheDocument();
    expect(screen.getByText("512.0 MiB")).toBeInTheDocument();
    expect(await screen.findByText("Roblox Fixture")).toBeInTheDocument();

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

    await user.type(screen.getByLabelText("Password for this backup"), "backup-pass");
    await user.type(screen.getByLabelText("Type the password again"), "other-pass");
    await user.click(screen.getByRole("button", { name: "Save backup" }));
    expect(await screen.findByText("The backup passwords are not the same. Try again.")).toBeInTheDocument();
    expect(api.exportBackup).not.toHaveBeenCalled();

    await user.clear(screen.getByLabelText("Type the password again"));
    await user.type(screen.getByLabelText("Type the password again"), "backup-pass");
    chooseBackupDestinationMock.mockResolvedValueOnce("/tmp/althive-backup.json");
    await user.click(screen.getByRole("button", { name: "Save backup" }));
    await waitFor(() =>
      expect(api.exportBackup).toHaveBeenCalledWith(
        "/tmp/althive-backup.json",
        "backup-pass",
      ),
    );
    expect(await screen.findByText("Backup saved")).toBeInTheDocument();
  });

  it("rejects legacy RAM-encrypted files with a clear message", async () => {
    chooseImportFileMock.mockResolvedValueOnce("/tmp/accountdata.json");
    api.importAccounts.mockRejectedValueOnce(
      new BridgeError("LEGACY_ENCRYPTED_UNSUPPORTED", "raw"),
    );
    const user = userEvent.setup();
    await renderReady();
    await user.click(screen.getByRole("button", { name: "Save a copy" }));

    await user.click(screen.getByRole("button", { name: "Choose file" }));
    expect(await screen.findByText("/tmp/accountdata.json")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Add accounts" }));
    expect(
      await screen.findByText(/This old locked accounts file cannot be opened/),
    ).toBeInTheDocument();
    expect(api.importAccounts).toHaveBeenCalledWith("/tmp/accountdata.json", null, "merge");
  });

  it("confirms destructive replace imports and shows the summary", async () => {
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
    await user.click(
      screen.getByRole("radio", { name: /Replace all my accounts/ }),
    );
    await user.click(screen.getByRole("button", { name: "Add accounts" }));

    const confirmDialog = openDialog();
    await within(confirmDialog).findByRole("heading", { name: "Replace all your accounts?" });
    expect(api.importAccounts).not.toHaveBeenCalled();
    await user.click(within(confirmDialog).getByRole("button", { name: "Replace accounts" }));
    await waitFor(() =>
      expect(api.importAccounts).toHaveBeenCalledWith(
        "/tmp/accountdata.json",
        null,
        "replace",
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
        lowEndMode: false,
        multiInstance: false,
      }),
    );
    expect(await screen.findByText("Settings saved")).toBeInTheDocument();
    await screen.findByRole("heading", { level: 1, name: "Einstellungen" });
    expect(document.documentElement.dataset.theme).toBe("dark");
    expect(document.documentElement.dataset.reducedMotion).toBe("true");
    expect(document.documentElement.lang).toBe("de");
  });
});

describe("settings low-end mode", () => {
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
});

describe("diagnostics workspace", () => {
  it("displays capabilities and supports copy and save", async () => {
    chooseDiagnosticsDestinationMock.mockResolvedValueOnce("/tmp/althive-report.txt");
    const user = userEvent.setup();
    const writeText = vi
      .spyOn(navigator.clipboard, "writeText")
      .mockResolvedValue(undefined);
    await renderReady();
    await user.click(screen.getByRole("button", { name: "Help and info" }));

    const diagnostics = "AltHive 0.1.0\nPlatform: linux (x86_64)\n";
    expect(await screen.findByText(/AltHive 0\.1\.0/)).toBeInTheDocument();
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
});

describe("dashboard workspace", () => {
  it("summarizes accounts, recent games, and quick navigation", async () => {
    api.getLibrary.mockResolvedValue({ favorites: [], recent: [gameLibA], savedPlaces: [] });
    const user = userEvent.setup();
    await renderReady();

    expect(await screen.findByText("Alpha Fixture")).toBeInTheDocument();
    expect(screen.getByText("Games you played")).toBeInTheDocument();
    expect(screen.getByText("Hi there!")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: /Add an account/ }));
    const addDialog = openDialog();
    await within(addDialog).findByRole("heading", { name: "Add account" });
    await user.click(within(addDialog).getByRole("button", { name: "Close" }));

    await user.click(screen.getByRole("button", { name: "My accounts" }));
    await screen.findByRole("heading", { level: 1, name: "My accounts" });
    await user.click(screen.getByRole("button", { name: "Play games" }));
    await screen.findByRole("heading", { level: 1, name: "Play games" });
  });
});
