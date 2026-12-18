// The helper as the settings window shows it (HelperToolManager's `isHelperToolInstalled` and
// `message`): the Helper tab, the warning of its sidebar entry and its toolbar share it.
import { api, type CatalogText, type HelperState } from "../lib/api";

export const helper = $state({ installed: true, message: null as CatalogText | null });

function apply(state: HelperState) {
  helper.installed = state.installed;
  helper.message = state.message;
}

export async function refreshHelper(): Promise<void> {
  apply(await api.helperState("none"));
}

export async function setHelper(action: "install" | "uninstall"): Promise<void> {
  apply(await api.helperState(action));
}

/** "Nuclear Reset": the window asks first (`showCustomAlert`, style warning). */
export async function resetBackgroundTasks(title: string, message: string, ok: string, cancel: string): Promise<void> {
  const answer = await api.showAlert("warning", title, message, [ok, cancel]);
  if (answer !== 0) return;
  helper.message = { key: "Resetting BTM database...", args: [] };
  apply(await api.resetBackgroundTasks());
}
