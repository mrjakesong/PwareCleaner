// The Updates page's state, kept by the Rust side (app/src/ui_updater.rs) and followed here
// ("updater-state"), so that a scan made at launch is there when the page opens
// (UpdateManager.shared).
import { listen } from "@tauri-apps/api/event";
import { api, type UpdateRow, type UpdateSource, type UpdaterState } from "../lib/api";
import { getPref, jsonFromBytes } from "../lib/prefs.svelte";
import { loadApps } from "../state.svelte";

export const updater = $state<{ state: UpdaterState }>({
  state: {
    bySource: {},
    hidden: [],
    scanning: false,
    scanningSources: [],
    lastScan: null,
    updatingAll: false,
    totalToUpdate: 0,
    completedUpdates: 0,
    region: "US",
  },
});

/** `UpdaterSourcesSettings`. */
export interface SourcesSettings {
  homebrew: { enabled: boolean; showAutoUpdates: boolean };
  sparkle: { enabled: boolean; includePreReleases: boolean };
  appStore: { enabled: boolean };
}

/** `UpdaterDisplaySettings`. */
export interface DisplaySettings {
  showUnsupported: boolean;
  showCurrent: boolean;
}

export function sourcesSettings(): SourcesSettings {
  const saved = jsonFromBytes<Partial<SourcesSettings>>(getPref("settings.updater.sources"), {});
  return {
    homebrew: { enabled: saved.homebrew?.enabled ?? true, showAutoUpdates: saved.homebrew?.showAutoUpdates ?? true },
    sparkle: { enabled: saved.sparkle?.enabled ?? true, includePreReleases: saved.sparkle?.includePreReleases ?? true },
    appStore: { enabled: saved.appStore?.enabled ?? true },
  };
}

export function displaySettings(): DisplaySettings {
  const saved = jsonFromBytes<Partial<DisplaySettings>>(getPref("settings.updater.display"), {});
  return { showUnsupported: saved.showUnsupported ?? true, showCurrent: saved.showCurrent ?? true };
}

export function saveSources(value: SourcesSettings): void {
  void api.prefsSetJsonData("settings.updater.sources", value);
}

export function saveDisplay(value: DisplaySettings): void {
  void api.prefsSetJsonData("settings.updater.display", value);
}

const UPDATABLE: UpdateSource[] = ["App Store", "Homebrew", "Sparkle"];

/** Every app of the page. */
export function allRows(): UpdateRow[] {
  return Object.values(updater.state.bySource).flatMap((rows) => rows ?? []);
}

/** `totalUpdateCount`: the apps with an update. */
export function totalUpdateCount(): number {
  return UPDATABLE.reduce((sum, source) => sum + (updater.state.bySource[source]?.length ?? 0), 0);
}

export async function scan(sources: UpdateSource[] | null = null, force = false): Promise<void> {
  try {
    updater.state = await api.updaterScan(sources, force);
  } catch (error) {
    console.error(error);
  }
}

/** Follows the Rust side; at launch, the background scan (`AllAppsFullyLoaded`) when
 * Settings > General asks to load updates at startup. */
export async function startUpdater(): Promise<void> {
  await listen<UpdaterState>("updater-state", (event) => (updater.state = event.payload));
  // An update or an adoption changed the apps: the Apps page's list is read again.
  await listen("updater-apps-changed", () => void loadApps().catch(() => {}));
  updater.state = await api.updaterState();
  if (getPref("settings.updater.loadOnStartup") && updater.state.lastScan === null) void scan();
}
