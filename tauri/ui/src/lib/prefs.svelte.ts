// The settings, under the keys and with the defaults of the Swift app's @AppStorage, kept by
// the Rust side in the app's own domain (app/src/prefs.rs). Read once at launch; a change is
// saved at once.
import { listen } from "@tauri-apps/api/event";
import { api } from "./api";

/** Every setting the window uses, with its default (the Swift app's). */
export const DEFAULTS = {
  "settings.general.sidebarWidth": 265,
  "settings.general.selectedSortAppsList": 0,
  "settings.general.glass": false,
  "settings.general.glassEffect": "Regular",
  "settings.interface.animationEnabled": true,
  "settings.interface.multiSelect": false,
  "settings.interface.minimalist": true,
  "settings.interface.scrollIndicators": false,
  "settings.interface.greetingEnabled": true,
  "settings.interface.badgeOverlaysEnabled": true,
  "settings.interface.customDarkColors": "",
  "settings.interface.customLightColors": "",
  "settings.protection.showProtected": false,
  "settings.protection.apps": [] as string[],
  "settings.tutorial.switchUtilitiesShown": true,
  "settings.tutorial.dragToExpandShown": true,
  "settings.interface.startupView": 0,
  /** Files view: "name", "path" or "size" (`SortOptionList`). */
  "settings.general.selectedSort": "name",
  /** Files view: "Simple" or "Categorized" (`FileListViewMode`). */
  "settings.interface.fileListViewMode": "Simple",
  /** The "Important" note of the files view was closed once. */
  "settings.general.filesWarning": false,
  "settings.general.confirmAlert": false,
  "settings.general.oneshot": false,
  "settings.files.showSidebarOnLoad": false,
  /** 0 Strict, 1 Enhanced, 2 Deep. */
  "settings.general.searchSensitivity": 0,
  /** Orphaned files: "Simple" or "Categorized". */
  "settings.interface.zombieListViewMode": "Simple",
  /** The "Important" note of the orphaned files was closed once. */
  "settings.general.leftoverWarning": false,
  /** Days without activity before an orphan is "Safe to delete" (30, 90, 180 or 365). */
  "settings.orphans.safeAfterDays": 90,
  /** Settings window: 0 General, 1 Interface, 2 Folders, 3 Update, 4 Helper, 5 About. */
  "settings.general.selectedTab": 0,
  "settings.general.brew": false,
  "settings.updater.loadOnStartup": true,
  /** Data holding JSON `{"value": 5, "unit": "Minutes"}` (`SudoCacheTimeout`): read as its bytes. */
  "settings.general.sudoCacheTimeout": [] as number[],
  "settings.general.deepLevelAlertShown": false,
  "settings.general.searchTextContent": false,
  "settings.protection.runningApps": true,
  "settings.sentinel.enable": false,
  "settings.folders.defaultPathsLocked": true,
  /** Data holding JSON in the Swift app (a set of page numbers): read as its bytes. */
  "settings.interface.hiddenPages": [] as number[],
  "settings.lipo.pruneTranslations": false,
  "settings.lipo.filterMinSavings": false,
  "settings.lipo.showZeroPercentSavings": false,
  /** Data holding JSON in the Swift app (a set of app paths): read as its bytes. */
  "settings.lipo.excludedApps": [] as number[],
  /** The "Important" sheet of the Lipo page was closed once. */
  "settings.lipo.warning": false,
  "settings.brew.showOnlyInstalledOnRequest": false,
  /** The console at the bottom of the window: `{"isOpen", "height"}` as Data. */
  "settings.console.state": [] as number[],
  /** The Updates page (UpdaterSettings.swift), each as Data holding JSON. */
  "settings.updater.sources": [] as number[],
  "settings.updater.display": [] as number[],
  "settings.updater.debugLogging": true,
  /** The categories of a sidebar list that are folded (GenericSectionView). */
  "settings.updater.collapsedCategories": [] as number[],
  "settings.general.sidebarWidthGeneric": 265,
} as const;

export type PrefKey = keyof typeof DEFAULTS;
type Widen<T> = T extends boolean ? boolean : T extends number ? number : T extends string ? string : T;
export type PrefValue<K extends PrefKey> = Widen<(typeof DEFAULTS)[K]>;

const values = $state<Record<string, unknown>>({});

export async function loadPrefs(): Promise<void> {
  try {
    Object.assign(values, await api.prefsGet(Object.keys(DEFAULTS)));
  } catch {
    // Without the Rust side (a page opened alone), the defaults are used.
  }
}

/** A setting written by another window (Settings) or by the Rust side is seen at once. */
export async function followPrefs(): Promise<void> {
  await listen<{ key: string; value: unknown }>("pref-changed", (event) => {
    const { key, value } = event.payload;
    if (!(key in DEFAULTS)) return;
    if (value === null) delete values[key];
    else values[key] = value;
  });
}

export function getPref<K extends PrefKey>(key: K): PrefValue<K> {
  return (key in values ? values[key] : DEFAULTS[key]) as PrefValue<K>;
}

export function setPref<K extends PrefKey>(key: K, value: PrefValue<K>): void {
  values[key] = value;
  api.prefsSet(key, value).catch((error: unknown) => console.error(error));
}

/** A setting as a reactive value: `const width = pref("settings.general.sidebarWidth")`,
 * then `width.value` (read and written). */
export function pref<K extends PrefKey>(key: K): { value: PrefValue<K> } {
  return {
    get value() {
      return getPref(key);
    },
    set value(value: PrefValue<K>) {
      setPref(key, value);
    },
  };
}

/** A setting the Swift app keeps as Data holding JSON, read back from its bytes. */
export function jsonFromBytes<T>(bytes: unknown, fallback: T): T {
  if (!Array.isArray(bytes) || bytes.length === 0) return fallback;
  try {
    return JSON.parse(new TextDecoder().decode(new Uint8Array(bytes as number[]))) as T;
  } catch {
    return fallback;
  }
}
