// The menu bar (port of Logic/AppCommands.swift), built here to take the translations of the
// window.
import { listen } from "@tauri-apps/api/event";
import { Menu, MenuItem, PredefinedMenuItem, Submenu } from "@tauri-apps/api/menu";
import { api } from "./lib/api";
import { format, language, t } from "./lib/i18n.svelte";
import { PAGES, afterRestore, appState, refreshPage } from "./state.svelte";

const REPOSITORY = "https://github.com/mrjakesong/PwareCleaner";

/** "Navigate To": the pages, ⌘1 to ⌘0, under the names of the Swift menu. */
const NAVIGATION: [string, string][] = [
  ["applications", "Applications"],
  ["development", "Development"],
  ["fileSearch", "File Search"],
  ["homebrew", "Homebrew"],
  ["lipo", "App Lipo"],
  ["orphans", "Orphaned Files"],
  ["packages", "Packages"],
  ["plugins", "Plugins"],
  ["services", "Services"],
  ["updater", "Updater"],
];

let undoItem: MenuItem | undefined;
let historyItem: MenuItem | undefined;
let toolItems: MenuItem[] = [];
let helpMenu: Submenu | undefined;
let updaterLogItem: MenuItem | undefined;
let updaterHasLog = false;

/** Undo Removal is offered when a removal of this session can be put back; Delete History
 * when the history holds anything. */
export async function updateUndoItems(): Promise<void> {
  const [canUndo, records] = await Promise.all([api.canUndo(), api.historyRecords()]);
  await undoItem?.setEnabled(canUndo);
  await historyItem?.setEnabled(records.length > 0);
}

/** The Tools commands act on the files ticked in the files view. */
export async function updateToolItems(): Promise<void> {
  const enabled = appState.selectedFiles.length > 0;
  await Promise.all(toolItems.map((item) => item.setEnabled(enabled)));
}

/** Export Updater Debug Log works on the Updates page, when there is a log. The Swift app
 * showed it on that page only; inserting it into the Help menu when the page opens did not
 * show it on the Mac, so it stays in the menu, greyed out elsewhere. */
export async function updateDebugItems(): Promise<void> {
  if (!updaterLogItem) return;
  const onUpdater = PAGES.find((p) => p.id === appState.currentPage)?.key === "updater";
  await updaterLogItem.setEnabled(onUpdater && updaterHasLog);
}

/** "Export Debug Info...": the app of the files view with its files when one is shown. */
function exportDebugInfo(): void {
  const app = shownApp();
  const files = app && app.bundleIdentifier !== "" ? appState.foundFiles : [];
  api.exportDebugInfo(t("Select Folder"), app && app.bundleIdentifier !== "" ? app.path : null, files).catch((e: unknown) => console.error(e));
}

/** PwareCleaner › Uninstall PwareCleaner, after the warning of the Swift app. */
async function uninstallSelf(): Promise<void> {
  const choice = await api.showAlert("warning", t("Warning!"), t("PwareCleaner and all of its files will be cleanly removed, are you sure?"), [
    t("Uninstall"),
    t("Cancel"),
  ]);
  if (choice !== 0) return;
  try {
    await api.uninstallSelf();
  } catch (error) {
    await api.showAlert("warning", t("Uninstall PwareCleaner"), String(error), [t("OK")]);
  }
}

async function undoRemoval(): Promise<void> {
  try {
    if (await api.undoRemoval()) afterRestore();
  } catch (error) {
    await api.showAlert("warning", t("Undo Removal"), String(error), [t("OK")]);
  }
  await updateUndoItems();
}

function shownApp() {
  return appState.currentView === "files" ? appState.appInfo : null;
}

async function item(text: string, action: () => void, accelerator?: string): Promise<MenuItem> {
  return MenuItem.new({ text, action, ...(accelerator ? { accelerator } : {}) });
}

const separator = () => PredefinedMenuItem.new({ item: "Separator" });

export async function installMenu(): Promise<void> {
  // The system's titles (Edit, Window, Cut, Hide %@…) as macOS translates them for SwiftUI's
  // menus, in the language of the window; English when the table cannot be read.
  const [system, about] = await Promise.all([
    api.systemMenuTitles(language()).catch(() => ({}) as Record<string, string>),
    api.aboutInfo().catch(() => null),
  ]);
  const name = about?.name ?? "PwareCleaner";
  const sys = (title: string, ...args: unknown[]) => format(system[title] ?? title, args);
  const predefined = (kind: "Services" | "Hide" | "HideOthers" | "ShowAll" | "Quit" | "CloseWindow" | "Cut" | "Copy" | "Paste" | "SelectAll" | "Fullscreen" | "Minimize" | "Zoom" | "BringAllToFront", text: string) =>
    PredefinedMenuItem.new({ item: kind, text });

  const appMenu = await Submenu.new({
    text: name,
    items: [
      // About opens the About tab of the settings, as in the Swift app.
      await item(t("About %@", name), () => void api.openSettings(5)),
      await separator(),
      await item(t("Settings…"), () => void api.openSettings(), "CmdOrCtrl+,"),
      await item(t("Check for Updates"), () => void api.selfUpdateCheck(true, true, false), "CmdOrCtrl+U"),
      await item(t("Uninstall PwareCleaner"), () => void uninstallSelf()),
      await separator(),
      await predefined("Services", sys("Services")),
      await separator(),
      await predefined("Hide", sys("Hide %@", name)),
      await predefined("HideOthers", sys("Hide Others")),
      await predefined("ShowAll", sys("Show All")),
      await separator(),
      await predefined("Quit", sys("Quit %@", name)),
    ],
  });

  const fileMenu = await Submenu.new({ text: sys("File"), items: [await predefined("CloseWindow", sys("Close"))] });

  undoItem = await item(t("Undo Removal"), () => void undoRemoval(), "CmdOrCtrl+Z");
  historyItem = await item(t("Delete History"), () => (appState.showDeleteHistory = true), "CmdOrCtrl+Shift+Y");
  const editMenu = await Submenu.new({
    text: sys("Edit"),
    items: [
      undoItem,
      await separator(),
      historyItem,
      await separator(),
      await predefined("Cut", sys("Cut")),
      await predefined("Copy", sys("Copy")),
      await predefined("Paste", sys("Paste")),
      await predefined("SelectAll", sys("Select All")),
    ],
  });

  const navigate = await Submenu.new({
    text: t("Navigate To"),
    items: await Promise.all(
      NAVIGATION.map(([key, title], index) => {
        const page = PAGES.find((p) => p.key === key)!;
        return item(t(title), () => (appState.currentPage = page.id), `CmdOrCtrl+${(index + 1) % 10}`);
      }),
    ),
  });
  const viewMenu = await Submenu.new({
    text: sys("View"),
    items: [navigate, await separator(), await predefined("Fullscreen", sys("Enter Full Screen"))],
  });

  toolItems = [
    await item(
      t("Bundle Files..."),
      () => {
        const app = shownApp();
        if (app && appState.selectedFiles.length > 0) {
          api.bundleFiles(app.name, appState.selectedFiles).catch((e: unknown) => console.error(e));
        }
      },
      "CmdOrCtrl+B",
    ),
    await item(
      t("Export File Paths..."),
      () => {
        const app = shownApp();
        if (app && app.bundleIdentifier !== "") {
          api.exportFilePaths(app.name, app.version, appState.selectedFiles, t("Select Folder")).catch((e: unknown) => console.error(e));
        }
      },
      "CmdOrCtrl+E",
    ),
    await item(
      t("Copy File Paths"),
      () => {
        if (shownApp()?.bundleIdentifier) void api.copyFilePaths(appState.selectedFiles);
      },
      "CmdOrCtrl+Alt+C",
    ),
  ];
  const toolsMenu = await Submenu.new({
    text: t("Tools"),
    items: [await item(t("Refresh"), refreshPage, "CmdOrCtrl+R"), ...toolItems],
  });

  const windowMenu = await Submenu.new({
    text: sys("Window"),
    items: [
      await predefined("Minimize", sys("Minimize")),
      await predefined("Zoom", sys("Zoom")),
      await separator(),
      await predefined("BringAllToFront", sys("Bring All to Front")),
    ],
  });

  const open = (url: string) => () => void api.openPath(url);
  updaterLogItem = await item(
    t("Export Updater Debug Log..."),
    () => void api.exportUpdaterDebugLog(t("Select Folder")).catch((e: unknown) => console.error(e)),
    "CmdOrCtrl+Shift+U",
  );
  updaterHasLog = await api.updaterHasDebugLog().catch(() => false);
  helpMenu = await Submenu.new({
    text: sys("Help"),
    items: [
      await item(t("Debug Console"), () => void api.openDebugConsole(), "CmdOrCtrl+D"),
      await item(t("Export Debug Info..."), exportDebugInfo, "CmdOrCtrl+Shift+I"),
      updaterLogItem,
      await separator(),
      await item(t("View Repository"), open(REPOSITORY)),
      await item(t("View Releases"), open(`${REPOSITORY}/releases`)),
      await item(t("View Issues"), open(`${REPOSITORY}/issues`)),
      await separator(),
      await item(t("Submit New Issue"), open(`${REPOSITORY}/issues/new/choose`)),
    ],
  });

  const menu = await Menu.new({ items: [appMenu, fileMenu, editMenu, viewMenu, toolsMenu, windowMenu, helpMenu] });
  await menu.setAsAppMenu();
  await windowMenu.setAsWindowsMenuForNSApp();
  await helpMenu.setAsHelpMenuForNSApp();
  await Promise.all([updateUndoItems(), updateToolItems(), updateDebugItems()]);
  await listen<boolean>("updater-debug-log", (event) => {
    updaterHasLog = event.payload;
    void updateDebugItems();
  });
}
