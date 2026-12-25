import { mount } from "svelte";
import "./lib/base.css";
import App from "./App.svelte";
import SettingsApp from "./settings/SettingsApp.svelte";
import DebugConsoleApp from "./debugconsole/DebugConsoleApp.svelte";
import { loadLanguage } from "./lib/i18n.svelte";
import { followPrefs, loadPrefs } from "./lib/prefs.svelte";
import { startLinks } from "./links";
import { installMenu } from "./appMenu";
import { startConsole } from "./lib/console.svelte";
import { startUpdater } from "./updater/updaterState.svelte";
import { followSelfUpdate } from "./selfupdate/selfUpdate.svelte";
import { showStartupPage } from "./state.svelte";

await Promise.all([loadLanguage(), loadPrefs()]);
followPrefs().catch((error: unknown) => console.error(error));
// The updates of the app itself: its sheet in the main window, its tab in the settings.
if (location.hash !== "#console") followSelfUpdate().catch((error: unknown) => console.error(error));
// The settings window loads the same page with #settings, the debug console with #console;
// only the main window takes the links and builds the menu bar.
if (location.hash === "#settings") {
  mount(SettingsApp, { target: document.getElementById("app")! });
} else if (location.hash === "#console") {
  mount(DebugConsoleApp, { target: document.getElementById("app")! });
} else {
  showStartupPage();
  mount(App, { target: document.getElementById("app")! });
  startLinks().catch((error: unknown) => console.error(error));
  installMenu().catch((error: unknown) => console.error(error));
  startConsole().catch((error: unknown) => console.error(error));
  startUpdater().catch((error: unknown) => console.error(error));
}
