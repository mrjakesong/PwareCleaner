// What the pages that move files to the Trash share: the question of Settings > General >
// Confirmation alerts, and the alert shown when something stayed in its place.
import { api } from "./api";
import { t } from "./i18n.svelte";
import { getPref } from "./prefs.svelte";

/** With Confirmation alerts on, asks before files are removed; true when the removal goes on.
 * The Swift app asked for the files of an app and the orphaned files only: File Search,
 * Plugins, Packages and Developer removed at once whatever the setting said. */
export async function confirmedRemoval(): Promise<boolean> {
  if (!getPref("settings.general.confirmAlert")) return true;
  return (await api.showAlert("warning", t("Warning"), t("Are you sure you want to remove these files?"), [t("Okay"), t("Cancel")])) === 0;
}

/** Says that some of the items (one or several names) could not be removed. */
export async function showRemovalFailure(names: string[]): Promise<void> {
  const message =
    names.length === 1
      ? t("Failed to delete '%@'. It may require additional permissions or may not exist.", names[0]!)
      : t("Failed to delete some selected files. They may require additional permissions or may not exist.");
  await api.showAlert("critical", t("Deletion Failed"), message, [t("Okay")]);
}

/** The path is one of `paths`, or lies in one of them. */
export function isInside(path: string, paths: ReadonlySet<string>): boolean {
  for (let end = path.length; end > 0; end = path.lastIndexOf("/", end - 1)) {
    if (paths.has(path.slice(0, end))) return true;
  }
  return false;
}
