// Links and apps opened with the app (port of the window side of Logic/DeepLink.swift). The
// Rust side reads and checks each link (app/src/links.rs) and hands over what it asks.
import { listen } from "@tauri-apps/api/event";
import { invoke } from "@tauri-apps/api/core";
import { api } from "./lib/api";
import { t } from "./lib/i18n.svelte";
import { updateUndoItems } from "./appMenu";
import { PAGES, appState, closeApp, loadApps, rowForPath, showAppInFiles } from "./state.svelte";

type Request = { kind: string; value?: unknown };

interface Received {
  request: Request;
  needsConfirmation: boolean;
}

/** `handleAppOnDiskImage`: an app opened from a mounted disk image is not installed; the
 * image can be ejected and its file moved to the Trash instead. True when the app needs
 * nothing more (image removed, or cancelled). */
async function handledAsDiskImage(path: string): Promise<boolean> {
  const image = await api.appDiskImage(path).catch(() => null);
  if (!image) return false;
  const appName = (path.split("/").pop() ?? path).replace(/\.app$/, "");
  const imageName = image.imagePath.split("/").pop() ?? image.imagePath;
  const choice = await api.showAlert(
    "informational",
    t("“%@” is in a disk image", appName),
    t("This app is not installed: it was opened from the disk image “%@”. PwareCleaner can eject the image and move the image file to the Trash.", imageName),
    [t("Move Image to Trash"), t("Show Related Files"), t("Cancel")],
  );
  if (choice === 1) return false;
  if (choice !== 0) return true;
  const done = await api.removeDiskImage(path);
  if (!done.ejected) {
    await api.showAlert(
      "warning",
      t("The disk image could not be ejected"),
      t("Quit the apps that use “%@” and try again. The image file was not moved.", imageName),
      [t("Okay")],
    );
    return true;
  }
  if (!done.trashed) {
    await api.showAlert("warning", t("The disk image could not be moved to the Trash"), t("The image was ejected. Its file is still at %@.", image.imagePath), [t("Okay")]);
  }
  void updateUndoItems();
  forgetAppsOn(image.mountPoints);
  return true;
}

/** `forgetApps(on:)`: the apps of an image ejected leave the queue and the files view. */
function forgetAppsOn(mountPoints: string[]): void {
  const on = (path: string) => mountPoints.some((m) => path === m || path.startsWith(`${m.replace(/\/$/, "")}/`));
  appState.externalPaths = appState.externalPaths.filter((p) => !on(p));
  const shown = appState.appInfo?.path;
  if (!shown || !on(shown)) return;
  const next = appState.externalPaths[0];
  if (next) showAppInFiles(rowForPath(next));
  else closeApp();
}

/** `handleAsPathOrDropped`: the apps join the queue of the files view; the first one is
 * shown when no app is. */
async function showApps(paths: string[]): Promise<void> {
  for (const path of paths) {
    if (await handledAsDiskImage(path)) {
      if (appState.externalPaths.length === 0 && !appState.appInfo) appState.externalMode = false;
      continue;
    }
    appState.externalMode = true;
    appState.currentPage = 0;
    if (!appState.externalPaths.includes(path)) appState.externalPaths = [...appState.externalPaths, path];
  }
  const first = appState.externalPaths[0];
  if (!appState.appInfo && first) showAppInFiles(rowForPath(first));
}

/** `confirmSettingsChange`: any app or web page can open a link, so a change of the settings
 * is asked first. */
async function confirmed(request: string): Promise<boolean> {
  const choice = await api.showAlert(
    "warning",
    t("Warning"),
    t("A link opened outside PwareCleaner is asking to change its settings:\n\n%@\n\nContinue only if you started this yourself.", request),
    [t("Okay"), t("Cancel")],
  );
  if (choice !== 0) console.warn(`DLM: settings change declined: ${request}`);
  return choice === 0;
}

/** The tabs of the settings, in their order (`CurrentTabView`). */
const SETTINGS_TABS = ["General", "Interface", "Folders", "Update.settingsTab", "Helper", "About"];
/** The English names of the tabs: a link names a tab in English whatever the language of the
 * window (the Swift app compared with the translated names only, so `name=Update` opened
 * nothing in French). */
const SETTINGS_TABS_EN = ["General", "Interface", "Folders", "Update", "Helper", "About"];

function page(key: string): void {
  const found = PAGES.find((p) => p.key === key);
  if (found) appState.currentPage = found.id;
}

async function handle(received: Received): Promise<void> {
  const request = received.request;
  const value = (request.value ?? {}) as Record<string, unknown>;
  switch (request.kind) {
    case "showApps":
      if (Array.isArray(request.value)) await showApps(request.value as string[]);
      break;
    case "refreshAppsList":
      await loadApps();
      break;
    case "openMainWindow":
      page("applications");
      break;
    case "openSettings": {
      const search = typeof value.page === "string" ? value.page.toLowerCase() : null;
      if (search === null) {
        await api.openSettings();
      } else {
        let index = SETTINGS_TABS_EN.findIndex((tab) => tab.toLowerCase().includes(search));
        if (index < 0) index = SETTINGS_TABS.findIndex((tab) => t(tab).toLowerCase().includes(search));
        if (index >= 0) await api.openSettings(index);
      }
      break;
    }
    case "openPermissions":
      appState.showPermissions = true;
      break;
    case "checkOrphanedFiles":
      page("orphans");
      break;
    case "checkDevEnv": {
      const search = typeof value.name === "string" ? value.name.toLowerCase() : null;
      if (search !== null) {
        const environments = await api.devEnvironments().catch(() => []);
        const match = environments.find((e) => e.name.toLowerCase().includes(search));
        if (match) appState.selectedEnvironment = match.name;
      }
      page("development");
      break;
    }
    case "appLipo":
      page("lipo");
      break;
    case "appsFolder": {
      const add = value.add === true;
      const path = String(value.path ?? "");
      if (await confirmed(`appsPaths ${add ? "add" : "remove"} ${path}`)) {
        await (add ? api.dropAppFolders([path]) : api.removeAppFolder(path)).catch((e: unknown) => console.error(e));
        await loadApps();
      }
      break;
    }
    case "orphanException": {
      const add = value.add === true;
      const path = String(value.path ?? "");
      if (await confirmed(`orphanedPaths ${add ? "add" : "remove"} ${path}`)) {
        await (add ? api.dropExclusions([path]) : api.removeExclusion(path)).catch((e: unknown) => console.error(e));
      }
      break;
    }
    case "resetSettings":
      if (await confirmed("resetSettings")) await api.resetSettings().catch((e: unknown) => console.error(e));
      break;
    case "checkUpdates":
      // As the Swift app: with the sheet, not forced (nothing when the frequency is Never).
      await api.selfUpdateCheck(true, false, false);
      break;
    default:
      console.warn("link not handled:", request.kind);
  }
}

/** One link at a time, in the order received (`processQueue`): an alert waits for the
 * previous one. */
let queue: Promise<void> = Promise.resolve();

async function takePending(): Promise<void> {
  const pending = await invoke<Received[]>("take_link_requests");
  for (const received of pending) queue = queue.then(() => handle(received)).catch((e: unknown) => console.error(e));
}

/** Takes the links received before the window was ready, then each new one. */
export async function startLinks(): Promise<void> {
  await listen<Received>("link-request", () => void takePending());
  await takePending();
}
