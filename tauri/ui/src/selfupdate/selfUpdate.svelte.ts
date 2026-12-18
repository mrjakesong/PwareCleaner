// The updates of PwareCleaner itself, kept by the Rust side (app/src/ui_self_update.rs) and
// followed here ("self-update-state") in every window.
import { listen } from "@tauri-apps/api/event";
import { api, type SelfUpdateState } from "../lib/api";

export const selfUpdate = $state<{ state: SelfUpdateState }>({
  state: {
    current: "",
    releases: [],
    updateAvailable: false,
    sheet: false,
    force: false,
    forceUpdate: false,
    unreachable: false,
    progressText: "",
    progress: 0,
    frequency: "Daily",
    nextCheck: null,
    announcement: null,
    announcementAvailable: false,
    announcementSheet: false,
  },
});

export async function followSelfUpdate(): Promise<void> {
  await listen<SelfUpdateState>("self-update-state", (event) => (selfUpdate.state = event.payload));
  selfUpdate.state = await api.selfUpdateState();
}

/** The newest release is a test release: shown, never installed. */
export function ignoredRelease(): boolean {
  return selfUpdate.state.releases[0]?.name.toLowerCase() === "ignore";
}

export const REPOSITORY = "https://github.com/mrjakesong/PwareCleaner";
