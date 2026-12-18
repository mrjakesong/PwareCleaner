// Choosing apps in the list (the buttons of AppListItems.swift and GridAppItem.swift).
import type { AppRow } from "../lib/api";
import { appState, closeApp, showAppInFiles } from "../state.svelte";

/** A click on an app: shows it, or closes it when it is the one shown. */
export function toggleApp(app: AppRow): void {
  if (appState.appInfo?.path === app.path) closeApp();
  else showAppInFiles(app);
}

/** The multi-select tick of an app. */
export function toggleTicked(app: AppRow): void {
  if (!appState.externalPaths.includes(app.path)) {
    const wasEmpty = appState.externalPaths.length === 0;
    appState.externalPaths = [...appState.externalPaths, app.path];
    if (wasEmpty && appState.currentView !== "files") {
      appState.multiMode = true;
      showAppInFiles(app);
    }
  } else {
    appState.externalPaths = appState.externalPaths.filter((p) => p !== app.path);
    if (appState.externalPaths.length === 0) appState.multiMode = false;
  }
}
