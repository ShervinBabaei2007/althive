export type ViewKey =
  | "dashboard"
  | "accounts"
  | "games"
  | "clients"
  | "backup"
  | "settings"
  | "safety"
  | "updates"
  | "diagnostics";

export type HealthStatus = "unchecked" | "healthy" | "expired";

export interface AccountSummary {
  userId: number;
  username: string;
  displayName: string;
  alias: string;
  description: string;
  group: string;
  tags: string[];
  fields: Record<string, string>;
  valid: boolean;
  health: HealthStatus;
  lastUsedAt: string | null;
  lastValidatedAt: string | null;
  stale: boolean;
}

export interface AccountInput {
  securityToken: string;
  alias: string;
  description: string;
  group: string;
  tags?: string[];
  fields?: Record<string, string>;
}

export interface AccountPatch {
  alias?: string;
  description?: string;
  group?: string;
  tags?: string[];
  fields?: Record<string, string>;
}

export type ThemePreference = "system" | "dark" | "light";

/** The last game launched with Play again; identifiers only, never secrets. */
export interface LastPlayedGame {
  universeId: number;
  placeId: number;
  name: string;
  userId: number;
}

/** User-chosen key combos for in-app actions and the global auto clicker toggle. */
export interface Keybindings {
  commandPalette: string;
  searchAccounts: string;
  lockVault: string;
  showShortcuts: string;
  toggleAutoClicker: string;
}

export interface SecurityAnswer {
  questionId: string;
  answer: string;
}

export interface RecoveryStatus {
  configured: boolean;
  questionIds: string[];
  recoveryKeyConfigured: boolean;
  /** True until the one-time change without the old passphrase is used. */
  oneTimePassphraseChangeAvailable?: boolean;
}

/** New vault contents plus the one-time offline recovery code. */
export interface CreatedVault {
  accounts: AccountSummary[];
  recoveryCode: string;
}

/** Public Roblox presence for one account. */
export interface UserPresence {
  userId: number;
  presenceType: number;
  placeId: number | null;
  rootPlaceId: number | null;
  gameId: string | null;
  universeId: number | null;
  lastLocation: string;
  lastOnline: string;
}

export interface AppSettings {
  theme: ThemePreference;
  language: string;
  launcherCommand: string;
  confirmBeforeLaunch: boolean;
  reducedMotion: boolean;
  clientRefreshSeconds: number;
  multiInstance: boolean;
  lowEndMode: boolean;
  simpleMode: boolean;
  autoLockMinutes: number;
  lockOnMinimize: boolean;
  checkUpdates: boolean;
  skippedUpdateVersion: string;
  lastSeenVersion: string;
  noLoginPlayed: boolean;
  lastPlayedGame: LastPlayedGame | null;
  accent: string;
  density: string;
  textSize: string;
  highContrast: boolean;
  autoclickerIntervalMs: number;
  autoclickerTarget: AutoClickerTarget;
  /** Percent inside each window for `roblox_windows_point`, pixels for `screen_point`. */
  autoclickerPointX: number;
  autoclickerPointY: number;
  /** Seconds before the clicker stops by itself; 0 means no timer. */
  autoclickerDurationSeconds: number;
  shortcuts: Keybindings;
  clearClipboardAfterSave: boolean;
  autoBackupEnabled: boolean;
  autoBackupFolder: string;
  autoBackupKeep: number;
  trayEnabled: boolean;
  startMinimized: boolean;
}

export type AutoClickerTarget =
  | "roblox_windows"
  | "screen_center"
  | "roblox_windows_point"
  | "screen_point";

export interface AutoClickerStatus {
  running: boolean;
  available: boolean;
  hotkey: string;
  hotkeyRegistered: boolean;
  intervalMs: number;
  target: AutoClickerTarget;
  pointX: number;
  pointY: number;
  durationSeconds: number;
  /** Milliseconds left before the auto-stop timer fires; null when no timer is set. */
  remainingMs: number | null;
}

export interface ActivityEntry {
  timestamp: string;
  kind: string;
  message: string;
}

export interface CapabilityReport {
  appVersion: string;
  platform: string;
  arch: string;
  processMonitoring: boolean;
  windowManagement: boolean;
  launcherKind: string | null;
  vaultInitialized: boolean;
  vaultUpgradeAvailable: boolean;
}

export interface BootstrapState {
  vaultExists: boolean;
  unlocked: boolean;
  settings: AppSettings;
  capabilities: CapabilityReport;
}

/** Result of an explicit update check against the project's GitHub releases. */
export interface UpdateCheck {
  currentVersion: string;
  latestVersion: string | null;
  updateAvailable: boolean;
  downloadUrl: string | null;
  releaseNotes: string | null;
}

/** Result of handing a link to the system (Open in Roblox, external links). */
export interface OpenResult {
  pid: number;
  url: string;
}

export interface GameSummary {
  universeId: number;
  placeId: number;
  name: string;
  playerCount: number;
  likePercentage: number | null;
}

export interface ServerInfo {
  id: string;
  playing: number;
  maxPlayers: number;
  fps: number | null;
  ping: number | null;
  name: string | null;
}

export interface ServersPage {
  servers: ServerInfo[];
  nextPageCursor: string | null;
}

export interface PrivateServerTarget {
  placeId: number;
  linkCode: string;
}

export interface RunningClient {
  pid: number;
  name: string;
  cpuPercent: number | null;
  memoryBytes: number;
}

export interface ClientWindow {
  id: string;
  pid: number;
  title: string;
}

export interface LibraryGame {
  universeId: number;
  placeId: number;
  name: string;
}

export interface SavedPlace {
  placeId: number;
  name: string;
  icon: string | null;
}

export interface FavoriteServer {
  placeId: number;
  jobId: string;
  name: string;
}

export interface LastServer {
  userId: number;
  placeId: number;
  jobId: string;
  name: string;
}

export interface GameLibraryData {
  favorites: LibraryGame[];
  recent: LibraryGame[];
  savedPlaces: SavedPlace[];
  favoriteServers: FavoriteServer[];
  lastServers: LastServer[];
}

export interface ImportPreviewAccount {
  userId: number;
  username: string;
  displayName: string;
  alias: string;
  group: string;
  exists: boolean;
}

export interface ImportPreview {
  accounts: ImportPreviewAccount[];
  skipped: number;
}

export interface ExportedBackupResult {
  recoveryCode: string;
}

export interface AutoBackupStatus {
  folder: string;
  lastBackupAt: string | null;
  lastFile: string | null;
  count: number;
}

export type LaunchTarget =
  | { kind: "place"; placeId: number; jobId?: string | null }
  | { kind: "private"; placeId: number; linkCode: string };

export interface LaunchRequest {
  userId: number;
  target: LaunchTarget;
  game?: LibraryGame;
  label?: string;
  /** True when the Play sheet's check step already asked for confirmation. */
  skipConfirm?: boolean;
}

export interface ValidationFailure {
  userId: number;
  message: string;
}

export interface ValidationBatchResult {
  accounts: AccountSummary[];
  failures: ValidationFailure[];
}

export interface ImportSummary {
  total: number;
  added: number;
  replaced: number;
  skipped: number;
}

export interface ImportResult {
  accounts: AccountSummary[];
  summary: ImportSummary;
}

export interface LaunchResult {
  pid: number;
  account: AccountSummary;
  /** Set when Roblox started but low-end graphics flags could not be applied. */
  warning?: string | null;
}
