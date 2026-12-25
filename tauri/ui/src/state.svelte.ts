// What the window shows (port of the parts of Logic/AppState.swift the pages use).
import { api, type AppRow, type Volume } from "./lib/api";
import { getPref, jsonFromBytes } from "./lib/prefs.svelte";

/** The pages of the page menu, in the order and with the numbers of `CurrentPage`. */
export const PAGES = [
  { id: 0, key: "applications", title: "Apps", icon: "macwindow" },
  { id: 1, key: "development", title: "Developer", icon: "hammer.circle" },
  { id: 2, key: "fileSearch", title: "File Search", icon: "magnifyingglass" },
  { id: 3, key: "homebrew", title: "Homebrew", icon: "mug" },
  { id: 4, key: "lipo", title: "Lipo", icon: "scissors" },
  { id: 5, key: "orphans", title: "Orphans", icon: "doc.text.magnifyingglass" },
  { id: 6, key: "packages", title: "Packages", icon: "shippingbox" },
  { id: 7, key: "plugins", title: "Plugins", icon: "puzzlepiece" },
  { id: 8, key: "services", title: "Services", icon: "gearshape.2" },
  { id: 9, key: "updater", title: "Updater", icon: "arrow.down.circle" },
] as const;

export type Page = (typeof PAGES)[number];

/** The pages not hidden in Settings > Interface. */
export function availablePages(): Page[] {
  const hidden = new Set(jsonFromBytes<number[]>(getPref("settings.interface.hiddenPages"), []));
  return PAGES.filter((p) => !hidden.has(p.id));
}

/** The page of Settings > Interface > startup view. This module is evaluated before the
 * settings are read, so main.ts calls it once they are, before the window is drawn. */
export function showStartupPage(): void {
  const stored = getPref("settings.interface.startupView");
  appState.currentPage = availablePages().some((p) => p.id === stored) ? stored : 0;
}

export const appState = $state({
  currentPage: 0 as number,
  /** The apps of the folders of Settings > Folders (`sortedApps`). */
  apps: [] as AppRow[],
  /** The apps of macOS, loaded only while protected apps are shown. */
  macOSApps: [] as AppRow[],
  appsLoaded: false,
  /** The app shown in the files view, if any (`appInfo`). */
  appInfo: null as AppRow | null,
  currentView: "empty" as "empty" | "files",
  /** Apps ticked in multi-select, or sent by links, shown one after the other. */
  externalPaths: [] as string[],
  multiMode: false,
  /** The app was opened from outside (Sentinel, the Finder, a link: `externalMode`). */
  externalMode: false,
  /** The sensitivity chosen in the sidebar of the files view, per app (`perAppSensitivity`). */
  perAppSensitivity: {} as Record<string, number>,
  /** Full Disk Access, checked at launch and by "Retry" (null until known). */
  fullDiskAccess: null as boolean | null,
  isGridMode: false,
  /** The disks of the start view (`volumeInfos`); null until loaded. */
  volumes: null as Volume[] | null,
  /** Volumes whose usage bar has already been animated. */
  animatedVolumes: [] as string[],
  /** The Delete History sheet is shown. */
  showDeleteHistory: false,
  /** The permissions sheet is shown (its button, or a link). */
  showPermissions: false,
  /** The files ticked in the files view (`selectedItems`), for the Tools menu. */
  selectedFiles: [] as string[],
  /** Every file found in the files view with its size, for Help › Export Debug Info. */
  foundFiles: [] as [string, number][],
  /** Raised to ask a page to search again (the notifications "…ShouldRefresh"). */
  refresh: { files: 0, orphans: 0, services: 0, plugins: 0, packages: 0, development: 0, lipo: 0, fileSearch: 0, fileSearchUndo: 0, homebrew: 0, updater: 0 },
  /** The tool chosen in the Developer page's menu (`selectedEnvironment`), "All" for all. */
  selectedEnvironment: null as string | null,
});

/** Tools › Refresh (⌘R) on the page shown. */
export function refreshPage(): void {
  const page = PAGES.find((p) => p.id === appState.currentPage)?.key;
  if (page === "orphans") {
    appState.refresh.orphans++;
  } else if (page === "services") {
    appState.refresh.services++;
  } else if (page === "plugins") {
    appState.refresh.plugins++;
  } else if (page === "packages") {
    appState.refresh.packages++;
  } else if (page === "development") {
    appState.refresh.development++;
  } else if (page === "lipo") {
    appState.refresh.lipo++;
  } else if (page === "fileSearch") {
    appState.refresh.fileSearch++;
  } else if (page === "homebrew") {
    appState.refresh.homebrew++;
  } else if (page === "updater") {
    appState.refresh.updater++;
  } else if (page === "applications") {
    // As in Swift: the list is read again, then the files view of the app shown.
    void loadApps().then(() => {
      if (appState.currentView === "files") setTimeout(() => appState.refresh.files++, 500);
    });
  }
}

/** After Undo Removal or a restore from the history: the page shown reads again what came
 * back (the orphaned files, or the app list and the files view). */
export function afterRestore(): void {
  const page = PAGES.find((p) => p.id === appState.currentPage)?.key;
  if (page === "orphans") {
    appState.refresh.orphans++;
    return;
  }
  // The Swift page showed a restored property list only after a refresh by hand.
  if (page === "services") {
    appState.refresh.services++;
    return;
  }
  if (page === "plugins") {
    appState.refresh.plugins++;
    return;
  }
  // Receipts or files of a package put back.
  if (page === "packages") {
    appState.refresh.packages++;
    return;
  }
  if (page === "development") {
    appState.refresh.development++;
    return;
  }
  // Translations put back.
  if (page === "lipo") {
    appState.refresh.lipo++;
    return;
  }
  // Items found and removed come back in the list (`FileSearchViewShouldUndo`).
  if (page === "fileSearch") {
    appState.refresh.fileSearchUndo++;
    return;
  }
  // Caches of the cleanup, or leftovers of an uninstall, put back.
  if (page === "homebrew") {
    appState.refresh.homebrew++;
    return;
  }
  void loadApps().then(() => {
    if (appState.currentView === "files") setTimeout(() => appState.refresh.files++, 500);
  });
}

export async function loadVolumes(): Promise<void> {
  appState.volumes = await api.volumes();
}

export async function loadApps(): Promise<void> {
  appState.apps = await api.listApps(false);
  appState.appsLoaded = true;
}

export async function loadMacOSApps(): Promise<void> {
  const all = await api.listApps(true);
  const listed = new Set(appState.apps.map((a) => a.path));
  appState.macOSApps = all.filter((a) => !listed.has(a.path));
}

/** Shows an app in the files view (`showAppInFiles`); the view searches its files. */
export function showAppInFiles(app: AppRow): void {
  appState.appInfo = app;
  appState.currentView = "files";
}

export function closeApp(): void {
  appState.appInfo = null;
  appState.currentView = "empty";
}

/** The app of the list at `path`; an app from elsewhere (a link, a dropped app) gets a row
 * with its file name until the files view has read it. */
export function rowForPath(path: string): AppRow {
  const listed = [...appState.apps, ...appState.macOSApps].find((a) => a.path === path);
  if (listed) return listed;
  const name = (path.split("/").pop() ?? path).replace(/\.app$/, "");
  return {
    path,
    name,
    version: "",
    bundleIdentifier: "",
    size: 0,
    sizeText: "",
    sortKey: name.toLowerCase(),
    system: false,
    webApp: false,
    wrapped: false,
    steam: false,
    protection: "none",
    creationDate: null,
    dateAdded: null,
    contentChangeDate: null,
    lastUsedDate: null,
  };
}

/** Takes a removed app off the list (`removeApp`). */
export function forgetApp(path: string): void {
  appState.apps = appState.apps.filter((a) => a.path !== path);
}

export async function checkPermissions(): Promise<void> {
  appState.fullDiskAccess = await api.fullDiskAccess();
}
