import { invoke } from "@tauri-apps/api/core";

import type {
  AccountInput,
  ActivityEntry,
  AutoBackupStatus,
  AutoClickerStatus,
  AutoClickerTarget,
  AccountPatch,
  AccountSummary,
  AppSettings,
  BootstrapState,
  CapabilityReport,
  ClientWindow,
  CreatedVault,
  ExportedBackupResult,
  GameLibraryData,
  GameSummary,
  ImportPreview,
  ImportResult,
  LaunchResult,
  LaunchTarget,
  LibraryGame,
  OpenResult,
  PrivateServerTarget,
  RecoveryStatus,
  RunningClient,
  SecurityAnswer,
  ServersPage,
  UpdateCheck,
  UserPresence,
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
  createVault: (password: string) => call<CreatedVault>("create_vault", { password }),
  unlockVault: (password: string) => call<AccountSummary[]>("unlock_vault", { password }),
  recoverVaultFromBackup: (password: string) =>
    call<AccountSummary[]>("recover_vault_from_backup", { password }),
  openDataFolder: () => call<void>("open_data_folder"),
  lockVault: () => call<void>("lock_vault"),
  changeVaultPassphrase: (current: string, newPassword: string | null) =>
    call<void>("change_vault_passphrase", { current, newPassword }),
  changeVaultPassphraseOnce: (newPassword: string) =>
    call<void>("change_vault_passphrase_once", { newPassword }),
  getRecoveryStatus: () => call<RecoveryStatus>("get_recovery_status"),
  regenerateRecoveryCode: (currentPassword: string) =>
    call<string>("regenerate_recovery_code", { currentPassword }),
  setSecurityQuestions: (currentPassword: string, answers: SecurityAnswer[]) =>
    call<void>("set_security_questions", { currentPassword, answers }),
  resetPassphraseWithAnswers: (answers: SecurityAnswer[], newPassword: string) =>
    call<AccountSummary[]>("reset_passphrase_with_answers", { answers, newPassword }),
  resetPassphraseWithRecoveryKey: (recoveryCode: string, newPassword: string) =>
    call<AccountSummary[]>("reset_passphrase_with_recovery_key", { recoveryCode, newPassword }),
  listAccounts: () => call<AccountSummary[]>("list_accounts"),

  addAccount: (input: AccountInput) => call<AccountSummary>("add_account", { input }),
  updateAccount: (userId: number, patch: AccountPatch) =>
    call<AccountSummary>("update_account", { userId, patch }),
  updateAccountKey: (userId: number, token: string) =>
    call<AccountSummary>("update_account_key", { userId, token }),
  removeAccount: (userId: number) => call<void>("remove_account", { userId }),
  removeAccounts: (userIds: number[]) => call<void>("remove_accounts", { userIds }),
  bulkUpdateAccounts: (
    userIds: number[],
    group: string | null,
    addTag: string | null,
    removeTag: string | null,
  ) =>
    call<AccountSummary[]>("bulk_update_accounts", {
      userIds,
      group,
      addTag,
      removeTag,
    }),
  validateAccounts: (userIds?: number[]) =>
    call<ValidationBatchResult>("validate_accounts", { userIds: userIds ?? null }),

  previewImport: (path: string, password: string | null, recoveryCode: string | null) =>
    call<ImportPreview>("preview_import", { path, password, recoveryCode }),
  importAccounts: (
    path: string,
    password: string | null,
    recoveryCode: string | null,
    mode: "merge" | "replace",
    userIds: number[] | null,
  ) => call<ImportResult>("import_accounts", { path, password, recoveryCode, mode, userIds }),
  exportBackup: (path: string, password: string) =>
    call<ExportedBackupResult>("export_backup", { path, password }),
  getAutoBackupStatus: () => call<AutoBackupStatus>("get_auto_backup_status"),
  runAutoBackupNow: () => call<AutoBackupStatus>("run_auto_backup_now"),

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
  toggleFavoriteServer: (placeId: number, jobId: string, name: string) =>
    call<GameLibraryData>("toggle_favorite_server", { placeId, jobId, name }),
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
  getChangelog: () => call<string>("get_changelog"),
  getDiagnosticsText: () => call<string>("get_diagnostics_text"),
  exportDiagnostics: (path: string) => call<void>("export_diagnostics", { path }),

  getActivityLog: () => call<ActivityEntry[]>("get_activity_log"),
  clearActivityLog: () => call<void>("clear_activity_log"),
  getAutoClickerStatus: () => call<AutoClickerStatus>("get_autoclicker_status"),
  setAutoClicker: (
    enabled: boolean,
    intervalMs?: number,
    target?: AutoClickerTarget,
    pointX?: number,
    pointY?: number,
    durationSeconds?: number,
  ) =>
    call<AutoClickerStatus>("set_autoclicker", {
      enabled,
      intervalMs: intervalMs ?? null,
      target: target ?? null,
      pointX: pointX ?? null,
      pointY: pointY ?? null,
      durationSeconds: durationSeconds ?? null,
    }),

  getPresence: (userIds: number[]) => call<UserPresence[]>("get_presence", { userIds }),
  getAvatarThumbnails: (userIds: number[]) =>
    call<Record<number, string>>("get_avatar_thumbnails", { userIds }),
  getGameIcons: (universeIds: number[]) =>
    call<Record<number, string>>("get_game_icons", { universeIds }),
  clearAvatarCache: () => call<void>("clear_avatar_cache"),
};

export type Bridge = typeof bridge;
