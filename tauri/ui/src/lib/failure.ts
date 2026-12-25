// An action of the window that failed is said to the person: the Swift app, and this one at
// first, only wrote it to the console, so nothing seemed to happen.
import { api } from "./api";
import { t } from "./i18n.svelte";

/** Shows the reason of a failure. */
export async function showFailure(error: unknown): Promise<void> {
  console.error(error);
  await api.showAlert("critical", t("Action Failed"), String(error), [t("Okay")]);
}
