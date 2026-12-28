import { invoke } from "@tauri-apps/api/core";

import type {
  AccountInput,
  AccountPatch,
  AccountSummary,
  AppSettings,
  BootstrapState,
  CapabilityReport,
  ClientWindow,
  GameLibraryData,
  GameSummary,
  ImportResult,
  LaunchResult,
  LaunchTarget,
  LibraryGame,
  OpenResult,
  PrivateServerTarget,
  RunningClient,
  ServersPage,
  UpdateCheck,
  ValidationBatchResult,
} from "./types";

const MAX_MESSAGE_LENGTH = 480;

/** Normalized error surfaced from the Tauri backend. */
export class BridgeError extends Error {
  readonly code: string;

  constructor(code: string, message: string) {
    super(message);
    this.name = "BridgeError";
    this.code = code;
  }
}

function normalizeError(error: unknown): BridgeError {
  if (error instanceof BridgeError) {
    return error;
  }
  if (typeof error === "string") {
    return new BridgeError("UNKNOWN", error.slice(0, MAX_MESSAGE_LENGTH));
  }
  if (typeof error === "object" && error !== null) {
    const record = error as Record<string, unknown>;
    const code = typeof record.code === "string" ? record.code : "UNKNOWN";
    const message =
      typeof record.message === "string"
        ? record.message
        : typeof record.error === "string"
          ? record.error
          : "";
    return new BridgeError(code, message.slice(0, MAX_MESSAGE_LENGTH));
  }
  return new BridgeError("UNKNOWN", "");
}

async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } catch (error) {
    throw normalizeError(error);
  }
}

export const bridge = {
  bootstrap: () => call<BootstrapState>("bootstrap"),
  createVault: (password: string) => call<AccountSummary[]>("create_vault", { password }),
  unlockVault: (password: string) => call<AccountSummary[]>("unlock_vault", { password }),
  lockVault: () => call<void>("lock_vault"),
  changeVaultPassphrase: (current: string, newPassword: string | null) =>
    call<void>("change_vault_passphrase", { current, newPassword }),
  listAccounts: () => call<AccountSummary[]>("list_accounts"),

  addAccount: (input: AccountInput) => call<AccountSummary>("add_account", { input }),
  updateAccount: (userId: number, patch: AccountPatch) =>
    call<AccountSummary>("update_account", { userId, patch }),
  updateAccountKey: (userId: number, token: string) =>
    call<AccountSummary>("update_account_key", { userId, token }),
  removeAccount: (userId: number) => call<void>("remove_account", { userId }),
  validateAccounts: (userIds?: number[]) =>
    call<ValidationBatchResult>("validate_accounts", { userIds: userIds ?? null }),

  importAccounts: (path: string, password: string | null, mode: "merge" | "replace") =>
    call<ImportResult>("import_accounts", { path, password, mode }),
  exportBackup: (path: string, password: string) =>
    call<void>("export_backup", { path, password }),

  searchGames: (query: string) => call<GameSummary[]>("search_games", { query }),
  getServers: (placeId: number, cursor?: string | null) =>
    call<ServersPage>("get_servers", { placeId, cursor: cursor ?? null }),
  resolvePrivateLink: (userId: number, link: string) =>
    call<PrivateServerTarget>("resolve_private_link", { userId, link }),
  launchGame: (userId: number, target: LaunchTarget) =>
    call<LaunchResult>("launch_game", { userId, target }),
  openInRoblox: (placeId: number | null) =>
    call<OpenResult>("open_in_roblox", { placeId }),
  openExternalLink: (url: string) => call<number>("open_external_link", { url }),

  scanClients: () => call<RunningClient[]>("scan_clients"),
  listWindows: () => call<ClientWindow[]>("list_windows"),
  focusWindow: (windowId: string) => call<void>("focus_window", { windowId }),

  getLibrary: () => call<GameLibraryData>("get_library"),
  toggleFavorite: (game: LibraryGame) => call<boolean>("toggle_favorite", { game }),
  recordRecent: (game: LibraryGame) => call<void>("record_recent", { game }),
  recordLastPlayed: (userId: number, game: LibraryGame | null) =>
    call<void>("record_last_played", { userId, game }),
  clearRecent: () => call<void>("clear_recent"),
  savePlace: (placeId: number) => call<GameLibraryData>("save_place", { placeId }),
  removeSavedPlace: (placeId: number) =>
    call<GameLibraryData>("remove_saved_place", { placeId }),

  getSettings: () => call<AppSettings>("get_settings"),
  updateSettings: (settings: AppSettings) =>
    call<AppSettings>("update_settings", { settings }),

  getCapabilities: () => call<CapabilityReport>("get_capabilities"),
  checkForUpdates: () => call<UpdateCheck>("check_for_updates"),
  getDiagnosticsText: () => call<string>("get_diagnostics_text"),
  exportDiagnostics: (path: string) => call<void>("export_diagnostics", { path }),
};

export type Bridge = typeof bridge;
