// The commands of the Rust side (app/src), typed.
import { invoke } from "@tauri-apps/api/core";

/** Where an app of the Updates page can be updated from (`UpdateSource`). */
export type UpdateSource = "App Store" | "Homebrew" | "Sparkle" | "Unsupported" | "Current";

export interface UpdaterApp {
  path: string;
  bundleIdentifier: string;
  appName: string;
  version: string;
  buildNumber: string | null;
  webApp: boolean;
  wrapped: boolean;
  cask: string | null;
  autoUpdates: boolean | null;
  hasSparkle: boolean;
  isAppStore: boolean;
  adamId: number | null;
}

export type UpdateStatus =
  | { kind: "idle" }
  | { kind: "downloading" }
  | { kind: "extracting" }
  | { kind: "installing" }
  | { kind: "completed" }
  | { kind: "failed"; message: string };

/** An app of the Updates page (`UpdateableApp`). */
export interface UpdateRow {
  id: string;
  app: UpdaterApp;
  source: UpdateSource;
  availableVersion: string | null;
  availableBuild: string | null;
  adamId: number | null;
  appStoreUrl: string | null;
  releaseTitle: string | null;
  releaseDescription: string | null;
  releaseNotesLink: string | null;
  releaseDate: string | null;
  isPreRelease: boolean;
  isIosApp: boolean;
  foundInRegion: string | null;
  selected: boolean;
  status: UpdateStatus;
  progress: number;
  fetchedNotes: string | null;
  /** The notes as HTML, still to be cleaned (lib/sanitize.ts). */
  notesHtml: string | null;
  releaseTime: number | null;
}

export interface HiddenUpdate {
  bundleIdentifier: string;
  source: UpdateSource;
  appName: string;
  path: string;
  version: string;
  skipped: string | null;
}

/** The updates of PwareCleaner itself (app/src/ui_self_update.rs). */
export interface SelfRelease {
  id: number;
  tag: string;
  name: string;
  body: string;
}
export interface SelfUpdateState {
  current: string;
  releases: SelfRelease[];
  updateAvailable: boolean;
  sheet: boolean;
  force: boolean;
  forceUpdate: boolean;
  unreachable: boolean;
  /** A catalog key. */
  progressText: string;
  progress: number;
  frequency: "Never" | "Daily" | "Weekly" | "Monthly";
  /** Milliseconds since 1970. */
  nextCheck: number | null;
  announcement: { version: string; features: string[]; caveats: string[] } | null;
  announcementAvailable: boolean;
  announcementSheet: boolean;
}

export interface UpdaterState {
  bySource: Partial<Record<UpdateSource, UpdateRow[]>>;
  hidden: HiddenUpdate[];
  scanning: boolean;
  scanningSources: UpdateSource[];
  lastScan: number | null;
  updatingAll: boolean;
  totalToUpdate: number;
  completedUpdates: number;
  region: string;
}

/** A cask an app could be adopted into (`AdoptableCask`). */
export interface AdoptableCask {
  token: string;
  displayName: string;
  description: string | null;
  version: string;
  autoUpdates: boolean;
  homepage: string | null;
  versionCompatible: boolean;
  score: number;
}

/** The options of the File Search page. */
export interface FileSearchOptions {
  includeSubfolders: boolean;
  includeHiddenFiles: boolean;
  caseSensitive: boolean;
  searchType: "filesAndFolders" | "filesOnly" | "foldersOnly";
  excludeSystemFolders: boolean;
}

export type Protection = "none" | "macOS" | "user";

export interface AppRow {
  path: string;
  name: string;
  version: string;
  bundleIdentifier: string;
  size: number;
  sizeText: string;
  sortKey: string;
  system: boolean;
  webApp: boolean;
  wrapped: boolean;
  steam: boolean;
  protection: Protection;
  creationDate: number | null;
  dateAdded: number | null;
  contentChangeDate: number | null;
  lastUsedDate: number | null;
}

export interface Volume {
  name: string;
  path: string;
  totalSpace: number;
  usedSpace: number;
  realAvailableSpace: number;
  purgeableSpace: number;
  isExternal: boolean;
  totalText: string;
  usedText: string;
  availableText: string;
  purgeableText: string;
}

export type Arch = "arm" | "intel" | "universal" | "empty";

export type Category =
  | "application"
  | "preferences"
  | "caches"
  | "applicationSupport"
  | "containers"
  | "logs"
  | "launchAgents"
  | "savedState"
  | "internetPlugins"
  | "applicationScripts"
  | "systemFiles"
  | "userFiles"
  | "other";

export interface AppDetails {
  path: string;
  name: string;
  version: string;
  buildNumber: string | null;
  bundleIdentifier: string;
  system: boolean;
  webApp: boolean;
  wrapped: boolean;
  steam: boolean;
  arch: Arch;
  sparkle: boolean;
  appStore: boolean;
  cask: string | null;
  creationDate: number | null;
  dateAdded: number | null;
  contentChangeDate: number | null;
  lastUsedDate: number | null;
}

/** What a pruning of translations did. */
export interface Pruned {
  removed: number;
  kept: number;
  error: string | null;
}

export interface FileRow {
  path: string;
  name: string;
  size: number;
  sizeText: string;
  category: Category;
  nested: boolean;
  badge: "container" | "script" | "plist" | null;
  /** Why the item is not selected at first (`files/warnings.ts`). */
  warning: "personal" | "loose" | "shared" | "copy" | "guess" | null;
  associated: boolean;
  /** Only Spotlight found it, among files that are not the app's: listed apart. */
  bySpotlight: boolean;
  inTrash: boolean;
  iconPath: string | null;
}

export interface FilesFound {
  app: AppDetails;
  files: FileRow[];
  selected: string[];
}

export interface RemovalTexts {
  systemTitle: string;
  systemMessage: string;
  protectedTitle: string;
  protectedMessage: string;
  ok: string;
  openTitle: string;
  openMessage: string;
  removeAnyway: string;
  cancel: string;
}

/** A Homebrew package installed (core/src/brew.rs `Installed`). */
export interface BrewInstalled {
  name: string;
  displayName: string | null;
  description: string | null;
  version: string;
  isCask: boolean;
  isPinned: boolean;
  tap: string | null;
  tapRbPath: string | null;
  installedOnRequest: boolean;
}

export interface BrewTap {
  name: string;
  isOfficial: boolean;
  path: string;
}

/** A Homebrew failure (core/src/brew.rs `BrewError`). */
export type BrewError =
  | { kind: "dependencyConflict"; package: string; dependents: string[] }
  | { kind: "appAlreadyExists"; package: string; path: string }
  | { kind: "formulaConflict"; package: string; conflicts: string }
  | { kind: "failed"; message: string };

/** A schedule of the automatic Homebrew update (core/src/brew_schedule.rs `Schedule`). */
export interface BrewSchedule {
  id: string;
  frequency: "Daily" | "Weekly" | "Monthly";
  /** 0 = Sunday … 6 = Saturday (weekly). */
  weekday?: number | undefined;
  /** 1 to 28 (monthly). */
  dayOfMonth?: number | undefined;
  hour: number;
  minute: number;
  isEnabled: boolean;
}

export interface BrewAutoUpdateActions {
  update: boolean;
  upgrade: boolean;
  cleanup: boolean;
}

/** The Auto Update section (app/src/ui_brew_autoupdate.rs). */
export interface BrewAutoUpdateState {
  enabled: boolean;
  schedules: BrewSchedule[];
  actions: BrewAutoUpdateActions;
  agentLoaded: boolean;
  logExists: boolean;
}

export type BrewAutoUpdateError =
  | { kind: "invalidFormat"; detail: string }
  | { kind: "fileWriteFailed"; detail: string }
  | { kind: "registrationFailed"; detail: string }
  | { kind: "logUnreadable" };

/** A package Homebrew offers (core/src/brew_browse.rs `Available`). */
export interface BrewAvailable {
  name: string;
  displayName: string | null;
  description: string | null;
  version: string | null;
}

export interface BrewOutdated {
  name: string;
  isCask: boolean;
  installed: string;
  available: string;
}

/** The details of a package (core/src/brew_browse.rs `Details`). */
export interface BrewDetails {
  name: string;
  isCask: boolean;
  displayNames: string[];
  description: string | null;
  homepage: string | null;
  license: string | null;
  version: string | null;
  autoUpdates: boolean;
  caveats: string | null;
  tap: string | null;
  deprecated: boolean;
  deprecationReason: string | null;
  deprecationDate: string | null;
  disabled: boolean;
  disableReason: string | null;
  disableDate: string | null;
  replacementFormula: string | null;
  replacementCask: string | null;
  conflicts: string[];
  conflictReasons: string[];
  dependencies: string[];
  buildDependencies: string[];
  optionalDependencies: string[];
  recommendedDependencies: string[];
  usesFromMacos: string[];
  aliases: string[];
  versionedFormulae: string[];
  requirements: string | null;
  bottled: boolean;
  kegOnly: boolean;
  kegOnlyExplanation: string | null;
  kegOnlyReason: string | null;
  service: { run: string[]; runType: string | null; workingDir: string | null; keepAlive: boolean } | null;
  artifacts: string[];
  url: string | null;
  appcast: string | null;
  minimumMacos: string | null;
  architecture: "universal" | "intel" | "arm" | null;
  analytics: { install30d: number | null; install90d: number | null; install365d: number | null } | null;
}

export interface BrewVersionInfo {
  current: string | null;
  latest: string | null;
  updateAvailable: boolean;
}

export interface Removed {
  gone: string[];
  appRemoved: boolean;
  error: string | null;
  noFullDiskAccess: boolean;
}

/** Why a service is an orphan (core/src/orphaned_services.rs `Reason`). */
export type ServiceOrphanReason =
  | { kind: "emptyDefinition" }
  | { kind: "missingProgram"; detail: string }
  | { kind: "missingApp"; detail: string }
  | { kind: "unusedUpdater"; detail: string };

/** A launchd service of the Services page (app/src/ui_services.rs). */
export interface ServiceRow {
  id: number;
  label: string;
  /** The property list, or "Runtime Only". */
  path: string;
  domain: string;
  status: string;
  pid: string | null;
  kind: "agent" | "daemon" | "service";
  bundlePath: string | null;
  embeddedPlistPaths: string[];
  orphanReason: ServiceOrphanReason | null;
  submittedByServiceManagement: boolean;
  /** The text to translate (`key`, with `arg`), and the colour of the status. */
  statusInfo: { key: string; arg: string | null; isRunning: boolean; isError: boolean };
  removablePlist: boolean;
}

/** What a removal of services did: no label = property lists not moved to the Trash; no
 * detail = still registered. */
export interface ServicesRemoved {
  failures: { label: string | null; detail: string | null }[];
  submittedByServiceManagement: boolean;
}

/** A plug-in of the Plugins page (core/src/plugins.rs). */
export interface PluginRow {
  name: string;
  path: string;
  category: string;
  isDirectory: boolean;
  /** Seconds since 1970. */
  dateModified: number | null;
}

/** A file related to an audio plug-in. */
export interface RelatedFile {
  name: string;
  path: string;
  isDirectory: boolean;
  size: number;
}

/** A package installed by the macOS Installer (app/src/ui_packages.rs). */
export interface PackageRow {
  id: string;
  fileName: string;
  displayName: string;
  version: string;
  /** Seconds since 1970. */
  installDate: number | null;
  installDateText: string;
  /** As PackageKit gives it (may lack the leading "/"). */
  installLocation: string;
  installProcessName: string;
  groups: string[];
  additionalInfo: string;
  isSecure: boolean;
  receiptPaths: string[];
  receiptPath: string;
  totalSize: number;
  fileCount: number;
}

/** What Forget or a removal of package files did. */
export interface PackageRemoval {
  /** Forget refused: the app the package installed is still there (name, path). */
  appStillExists: [string, string] | null;
  forgotten: boolean;
  gone: string[];
  error: string | null;
}

/** What a folder of a tool holds: what the tool makes or downloads again, its logs, or its
 * settings, programs or data, which would not come back by themselves. */
export type DevKind = "cache" | "logs" | "data";

export interface DevPath {
  path: string;
  isFolder: boolean;
  kind: DevKind;
}

/** A tool of the Developer page and its folders (app/src/ui_development.rs). */
export interface DevEnvironment {
  name: string;
  paths: DevPath[];
}

/** A workspace storage of VS Code or Cursor whose project folder is gone. */
export interface Workspace {
  name: string;
  path: string;
  folderPath: string;
  size: number;
}

export interface PipPackage {
  name: string;
  version: string;
}

/** The last activity of an orphan (`ActivityInfo`). */
export interface ActivityRow {
  /** Seconds since 1970. */
  lastActivity: number | null;
  complete: boolean;
  includesReads: boolean;
}

export interface OrphanRow extends FileRow {
  activity: ActivityRow;
  /** The app it is linked to ("Link To"), if any. */
  linkedApp: string | null;
}

/** An excluded path of the orphaned files, with the app it is linked to. */
export interface Excluded {
  path: string;
  appPath: string | null;
}

/** A removal of the history (`UndoHistoryRecord`). */
export interface HistoryRow {
  id: string;
  appName: string;
  /** Seconds since 1970. */
  timestamp: number;
  fileCount: number;
  /** Its Trash folder is still there. */
  valid: boolean;
}

export interface SystemSettings {
  sentinel: boolean;
  helper: boolean;
  finderExtension: boolean;
  cliLink: boolean;
}

/** A text of the string catalog, with what fills its %@ and %lld (`t(key, ...args)`). */
export interface CatalogText {
  key: string;
  args: unknown[];
}

/** Settings › Helper: the helper enabled, and its state in words. */
export interface HelperState {
  installed: boolean;
  message: CatalogText;
}

/** Settings › About: this app. */
export interface AboutInfo {
  name: string;
  version: string;
  build: string;
  bundlePath: string;
}

/** Settings › Folders. */
export interface FolderSettings {
  appFolders: string[];
  defaultFolders: string[];
  orphanExclusions: string[];
  appExclusions: string[];
}

export interface ProtectedApp {
  identifier: string;
  path: string | null;
}

export type AlertStyle = "informational" | "warning" | "critical";

export interface UserProfile {
  firstName: string | null;
  hasPhoto: boolean;
}

export const api = {
  listApps: (includeMacos: boolean) => invoke<AppRow[]>("list_apps", { includeMacos }),
  preferredLanguages: () => invoke<string[]>("preferred_languages"),
  formatSizes: (sizes: number[]) => invoke<string[]>("format_sizes", { sizes }),
  prefsGet: (keys: string[]) => invoke<Record<string, unknown>>("prefs_get", { keys }),
  prefsSet: (key: string, value: unknown) => invoke<void>("prefs_set", { key, value }),
  prefsSetJsonData: (key: string, value: unknown) => invoke<void>("prefs_set_json_data", { key, value }),
  volumes: () => invoke<Volume[]>("volumes"),
  ejectVolume: (path: string) => invoke<boolean>("eject_volume", { path }),
  openStorageSettings: () => invoke<void>("open_storage_settings"),
  userProfile: () => invoke<UserProfile>("user_profile"),
  appFiles: (path: string, sensitivity: number | null) => invoke<FilesFound>("app_files", { path, sensitivity }),
  showAlert: (style: AlertStyle, title: string, message: string, buttons: string[]) =>
    invoke<number>("show_alert", { style, title, message, buttons }),
  confirmRemoval: (path: string, bundleIdentifier: string, texts: RemovalTexts) =>
    invoke<boolean>("confirm_removal", { path, bundleIdentifier, texts }),
  removeAppFiles: (path: string, bundleIdentifier: string, name: string, wrapped: boolean, files: string[]) =>
    invoke<Removed>("remove_app_files", { path, bundleIdentifier, name, wrapped, files }),
  unlinkFile: (appPath: string, file: string) => invoke<void>("unlink_file", { appPath, file }),
  revealInFinder: (path: string) => invoke<void>("reveal_in_finder", { path }),
  openPath: (path: string) => invoke<void>("open_path", { path }),
  copyText: (text: string) => invoke<void>("copy_text", { text }),
  quitApp: () => invoke<void>("quit_app"),
  fullDiskAccess: () => invoke<boolean>("full_disk_access"),
  openFullDiskAccessSettings: () => invoke<void>("open_full_disk_access_settings"),
  startOrphanSearch: (run: number) => invoke<void>("start_orphan_search", { run }),
  stopOrphanSearch: () => invoke<void>("stop_orphan_search"),
  excludeOrphans: (items: string[]) => invoke<void>("exclude_orphans", { items }),
  linkOrphans: (appPath: string, items: string[], link: boolean) => invoke<void>("link_orphans", { appPath, items, link }),
  orphanExclusions: () => invoke<Excluded[]>("orphan_exclusions"),
  restoreOrphan: (path: string) => invoke<OrphanRow | null>("restore_orphan", { path }),
  removeOrphans: (items: string[]) => invoke<Removed>("remove_orphans", { items }),
  launchServices: (knownBundleIdentifiers: string[]) => invoke<ServiceRow[]>("launch_services", { knownBundleIdentifiers }),
  launchServiceAction: (id: number, label: string, action: "load" | "unload" | "kickstart" | "remove") =>
    invoke<void>("launch_service_action", { id, label, action }),
  removeLaunchServices: (ids: number[], labels: string[]) => invoke<ServicesRemoved>("remove_launch_services", { ids, labels }),
  listPlugins: () => invoke<PluginRow[]>("list_plugins"),
  itemSizes: (paths: string[]) => invoke<number[]>("item_sizes", { paths }),
  pluginRelatedFiles: (path: string, name: string, isDirectory: boolean) =>
    invoke<RelatedFile[]>("plugin_related_files", { path, name, isDirectory }),
  removePluginFiles: (plugins: { path: string; category: string; name: string }[], related: string[]) =>
    invoke<{ gone: string[]; error: string | null }>("remove_plugin_files", { plugins, related }),
  listPackages: () => invoke<PackageRow[]>("list_packages"),
  packageFiles: (id: string) => invoke<string[]>("package_files", { id }),
  forgetPackage: (id: string) => invoke<PackageRemoval>("forget_package", { id }),
  removePackageFiles: (id: string, files: string[], uninstall: boolean) =>
    invoke<PackageRemoval>("remove_package_files", { id, files, uninstall }),
  devEnvironments: () => invoke<DevEnvironment[]>("dev_environments"),
  removeDevPaths: (paths: string[], contents: boolean) =>
    invoke<{ gone: string[]; error: string | null }>("remove_dev_paths", { paths, contents }),
  workspaceOrphans: (ide: string) => invoke<Workspace[]>("workspace_orphans", { ide }),
  removeWorkspaces: (ide: string, paths: string[]) =>
    invoke<{ gone: string[]; error: string | null }>("remove_workspaces", { ide, paths }),
  detectPython: () => invoke<string>("detect_python"),
  pipList: (python: string) => invoke<PipPackage[]>("pip_list", { python }),
  pipSizes: (python: string) => invoke<Record<string, number>>("pip_sizes", { python }),
  pipUninstall: (python: string, name: string) => invoke<void>("pip_uninstall", { python, name }),
  choosePython: (title: string) => invoke<string | null>("choose_python", { title }),
  lipoSavings: (paths: string[]) => invoke<{ size: number; savings: number }[]>("lipo_savings", { paths }),
  lipoApps: (apps: { path: string; bundleIdentifier: string; name: string }[], prune: boolean) =>
    invoke<{ pre: number; post: number; failures: string[] }>("lipo_apps", { apps, prune }),
  startFileSearch: (run: number, root: string, filters: unknown[], options: FileSearchOptions) =>
    invoke<void>("start_file_search", { run, root, filters, options }),
  stopFileSearch: () => invoke<void>("stop_file_search"),
  checkNameRegex: (pattern: string) => invoke<boolean>("check_name_regex", { pattern }),
  formatBinarySizes: (sizes: number[]) => invoke<string[]>("format_binary_sizes", { sizes }),
  chooseSearchFolder: (prompt: string) => invoke<string | null>("choose_search_folder", { prompt }),
  openFinderAt: (path: string) => invoke<void>("open_finder_at", { path }),
  renameSearchItem: <Row>(path: string, newName: string) => invoke<Row>("rename_search_item", { path, newName }),
  removeSearchItems: (paths: string[]) => invoke<Removed>("remove_search_items", { paths }),
  existingPaths: (paths: string[]) => invoke<string[]>("existing_paths", { paths }),
  brewStatus: () => invoke<{ installed: boolean; prefix: string; running: boolean }>("brew_status"),
  brewCancel: () => invoke<void>("brew_cancel"),
  brewInstalled: () => invoke<{ formulae: BrewInstalled[]; casks: BrewInstalled[] }>("brew_installed"),
  brewTaps: () => invoke<BrewTap[]>("brew_taps"),
  brewAddTap: (name: string) => invoke<void>("brew_add_tap", { name }),
  brewRemoveTap: (name: string) => invoke<void>("brew_remove_tap", { name }),
  brewTapPackages: (name: string) => invoke<{ formulae: string[]; casks: string[] }>("brew_tap_packages", { name }),
  brewInstall: (name: string, cask: boolean, force: boolean) => invoke<void>("brew_install", { name, cask, force }),
  brewUninstall: (name: string, cask: boolean, zap: boolean, ignoreDependencies: boolean) =>
    invoke<{ warnings: string[] }>("brew_uninstall", { name, cask, zap, ignoreDependencies }),
  brewPin: (name: string, pin: boolean) => invoke<void>("brew_pin", { name, pin }),
  brewUpgrade: (name: string | null, cask: boolean) => invoke<void>("brew_upgrade", { name, cask }),
  brewVersionInfo: () => invoke<BrewVersionInfo>("brew_version_info"),
  brewUpdate: () => invoke<void>("brew_update"),
  brewDoctor: () => invoke<{ output: string; healthy: boolean }>("brew_doctor"),
  brewCleanupSize: () => invoke<number>("brew_cleanup_size"),
  brewCleanup: () => invoke<void>("brew_cleanup"),
  brewAnalytics: () => invoke<boolean>("brew_analytics"),
  brewSetAnalytics: (enabled: boolean) => invoke<void>("brew_set_analytics", { enabled }),
  brewAvailable: (update: boolean) => invoke<{ formulae: BrewAvailable[]; casks: BrewAvailable[] }>("brew_available", { update }),
  brewOutdated: (packages: { name: string; isCask: boolean; version: string; tap: string | null; tapRbPath: string | null }[]) =>
    invoke<BrewOutdated[]>("brew_outdated", { packages }),
  brewPackageInfo: (packages: { name: string; isCask: boolean; version: string }[]) =>
    invoke<{ size: number; appPath: string | null }[]>("brew_package_info", { packages }),
  consoleOutput: () => invoke<string>("console_output"),
  consoleClear: () => invoke<void>("console_clear"),
  consoleSetTitles: (titles: Record<string, string>) => invoke<void>("console_set_titles", { titles }),
  consoleAppend: (text: string, source: string) => invoke<void>("console_append", { text, source }),
  updaterState: () => invoke<UpdaterState>("updater_state"),
  updaterScan: (sources: UpdateSource[] | null, force: boolean) => invoke<UpdaterState>("updater_scan", { sources, force }),
  updaterCancelScan: () => invoke<void>("updater_cancel_scan"),
  updaterClearSource: (source: UpdateSource) => invoke<void>("updater_clear_source", { source }),
  updaterRemovePreReleases: () => invoke<void>("updater_remove_pre_releases"),
  updaterHide: (id: string, skipVersion: string | null) => invoke<void>("updater_hide", { id, skipVersion }),
  updaterHideApp: (path: string) => invoke<void>("updater_hide_app", { path }),
  updaterUnhide: (bundleIdentifier: string, source: UpdateSource) => invoke<void>("updater_unhide", { bundleIdentifier, source }),
  updaterFetchNotes: (id: string) => invoke<void>("updater_fetch_notes", { id }),
  updaterUpdate: (id: string) => invoke<void>("updater_update", { id }),
  updaterUpdateAll: () => invoke<void>("updater_update_all"),
  updaterOpenInAppStore: (url: string) => invoke<void>("updater_open_in_app_store", { url }),
  updaterAppStoreReset: () => invoke<void>("updater_app_store_reset"),
  updaterMatchingCasks: (path: string) => invoke<AdoptableCask[]>("updater_matching_casks", { path }),
  updaterManualCask: (path: string, token: string) => invoke<AdoptableCask | null>("updater_manual_cask", { path, token }),
  updaterAdopt: (token: string) => invoke<void>("updater_adopt", { token }),
  updaterHasDebugLog: () => invoke<boolean>("updater_has_debug_log"),
  debugLogs: () => invoke<{ time: number; text: string }[]>("debug_logs"),
  clearDebugLogs: () => invoke<void>("clear_debug_logs"),
  openDebugConsole: () => invoke<void>("open_debug_console"),
  exportDebugInfo: (prompt: string, appPath: string | null, files: [string, number][]) =>
    invoke<void>("export_debug_info", { prompt, appPath, files }),
  exportUpdaterDebugLog: (prompt: string) => invoke<void>("export_updater_debug_log", { prompt }),
  uninstallSelf: () => invoke<void>("uninstall_self"),
  appLanguages: (path: string) => invoke<{ code: string; preferred: boolean; fileCount: number }[]>("app_languages", { path }),
  autoPruneLanguages: (path: string, name: string) => invoke<Pruned>("auto_prune_languages", { path, name }),
  pruneLanguages: (path: string, name: string, codes: string[]) => invoke<Pruned>("prune_languages", { path, name, codes }),
  machineIsArm: () => invoke<boolean>("machine_is_arm"),
  appDiskImage: (path: string) => invoke<{ imagePath: string; ejectTarget: string; mountPoints: string[] } | null>("app_disk_image", { path }),
  removeDiskImage: (appPath: string) => invoke<{ ejected: boolean; trashed: boolean }>("remove_disk_image", { appPath }),
  brewAutoUpdateState: () => invoke<BrewAutoUpdateState>("brew_autoupdate_state"),
  brewAutoUpdateSetEnabled: (enabled: boolean, schedules: BrewSchedule[], actions: BrewAutoUpdateActions) =>
    invoke<BrewAutoUpdateState>("brew_autoupdate_set_enabled", { enabled, schedules, actions }),
  brewAutoUpdateApply: (schedules: BrewSchedule[], actions: BrewAutoUpdateActions) =>
    invoke<BrewAutoUpdateState>("brew_autoupdate_apply", { schedules, actions }),
  brewAutoUpdateLog: () => invoke<string>("brew_autoupdate_log"),
  usesTwelveHourClock: () => invoke<boolean>("uses_twelve_hour_clock"),
  brewDetails: (name: string, cask: boolean, installedVersion: string | null) =>
    invoke<{ details: BrewDetails; installation: { files: number; size: number } | null }>("brew_details", { name, cask, installedVersion }),
  canUndo: () => invoke<boolean>("can_undo"),
  undoRemoval: () => invoke<boolean>("undo_removal"),
  historyRecords: () => invoke<HistoryRow[]>("history_records"),
  restoreHistory: (ids: string[]) => invoke<void>("restore_history", { ids }),
  selfUpdateState: () => invoke<SelfUpdateState>("self_update_state"),
  selfUpdateCheck: (sheet: boolean, force: boolean, forceUpdate: boolean) => invoke<void>("self_update_check", { sheet, force, forceUpdate }),
  selfUpdateCloseSheet: () => invoke<void>("self_update_close_sheet"),
  selfUpdateSetFrequency: (frequency: string) => invoke<void>("self_update_set_frequency", { frequency }),
  selfUpdatePlacement: () => invoke<{ inApplications: boolean; appName: string }>("self_update_placement"),
  selfUpdateInstall: () => invoke<void>("self_update_install"),
  selfUpdateRelaunch: () => invoke<void>("self_update_relaunch"),
  selfUpdateAnnouncement: () => invoke<void>("self_update_announcement"),
  selfUpdateAnnouncementViewed: () => invoke<void>("self_update_announcement_viewed"),
  openSettings: (tab: number | null = null) => invoke<void>("open_settings", { tab }),
  systemSettings: () => invoke<SystemSettings>("system_settings"),
  setSentinel: (enable: boolean) => invoke<void>("set_sentinel", { enable }),
  setFinderExtension: (enable: boolean) => invoke<boolean>("set_finder_extension", { enable }),
  openExtensionSettings: () => invoke<void>("open_extension_settings"),
  setCliLink: (install: boolean) => invoke<boolean>("set_cli_link", { install }),
  protectedApps: () => invoke<ProtectedApp[]>("protected_apps"),
  addProtectedApps: (message: string, prompt: string) => invoke<ProtectedApp[]>("add_protected_apps", { message, prompt }),
  removeProtectedApp: (identifier: string) => invoke<ProtectedApp[]>("remove_protected_app", { identifier }),
  clearPasswordCache: () => invoke<void>("clear_password_cache"),
  folderSettings: () => invoke<FolderSettings>("folder_settings"),
  dropAppFolders: (paths: string[]) => invoke<FolderSettings>("drop_app_folders", { paths }),
  removeAppFolder: (path: string) => invoke<FolderSettings>("remove_app_folder", { path }),
  setDefaultFoldersLocked: (locked: boolean) => invoke<FolderSettings>("set_default_folders_locked", { locked }),
  chooseAppFolder: (title: string) => invoke<FolderSettings>("choose_app_folder", { title }),
  dropExclusions: (paths: string[]) => invoke<FolderSettings>("drop_exclusions", { paths }),
  chooseExclusions: (title: string) => invoke<FolderSettings>("choose_exclusions", { title }),
  addExclusionKeyword: (keyword: string) => invoke<FolderSettings>("add_exclusion_keyword", { keyword }),
  setExclusion: (path: string, orphans: boolean, enabled: boolean) =>
    invoke<FolderSettings>("set_exclusion", { path, orphans, enabled }),
  removeExclusion: (path: string) => invoke<FolderSettings>("remove_exclusion", { path }),
  removeAllExclusions: () => invoke<FolderSettings>("remove_all_exclusions"),
  helperState: (action: "none" | "install" | "uninstall" = "none") => invoke<HelperState>("helper_state", { action }),
  helperWhoamiText: () => invoke<string>("helper_whoami_text"),
  administratorLogs: () => invoke<string[]>("administrator_logs"),
  resetBackgroundTasks: () => invoke<HelperState>("reset_background_tasks"),
  openLoginItems: () => invoke<void>("open_login_items"),
  resetSettings: () => invoke<void>("reset_settings"),
  exportSettings: () => invoke<void>("export_settings"),
  importSettings: () => invoke<number>("import_settings"),
  aboutInfo: () => invoke<AboutInfo>("about_info"),
  systemMenuTitles: (language: string) => invoke<Record<string, string>>("system_menu_titles", { language }),
  copyFilePaths: (paths: string[]) => invoke<void>("copy_file_paths", { paths }),
  exportFilePaths: (appName: string, version: string, paths: string[], prompt: string) =>
    invoke<void>("export_file_paths", { appName, version, paths, prompt }),
  bundleFiles: (appName: string, paths: string[]) => invoke<void>("bundle_files", { appName, paths }),
};

/** An SF Symbol, drawn by macOS (app/src/ui_assets.rs). */
export function symbolURL(name: string, size: number, weight = "regular"): string {
  return `pware://localhost/symbol/${encodeURIComponent(name)}?size=${size}&weight=${weight}`;
}

/** The Finder icon of a file, drawn by macOS. */
export function iconURL(path: string, size: number): string {
  return `pware://localhost/icon?path=${encodeURIComponent(path)}&size=${size}`;
}

/** The icon of a folder (for a folder whose name ends in .app). */
export function folderIconURL(size: number): string {
  return `pware://localhost/folder-icon?size=${size}`;
}

/** The photo of the user's account. */
export const PROFILE_PHOTO_URL = "pware://localhost/profile-photo";
