// The console of the window (GlobalConsoleManager.swift): what the pages write as they work,
// shown at the bottom of the window; open or closed and its height are kept
// (settings.console.state).
import { listen } from "@tauri-apps/api/event";
import { api } from "./api";
import { t } from "./i18n.svelte";
import { getPref, jsonFromBytes } from "./prefs.svelte";

/** The English titles of the pages (`CurrentPage.title`), which tag the lines. */
export type ConsoleSource = "Apps" | "Developer" | "File Search" | "Homebrew" | "Lipo" | "Orphans" | "Packages" | "Plugins" | "Services" | "Updater";
const SOURCES: ConsoleSource[] = ["Apps", "Developer", "File Search", "Homebrew", "Lipo", "Orphans", "Packages", "Plugins", "Services", "Updater"];

/** `GlobalConsoleManager.shared.appendOutput("<text>\n", source: <page>.title)`. */
export function consoleLine(source: ConsoleSource, text: string): void {
  void api.consoleAppend(`${text}\n`, source).catch(() => {});
}

const MAX_LINES = 2000;

export const consoleState = $state({ output: "", show: false, height: 200 });

function save(): void {
  void api.prefsSetJsonData("settings.console.state", { isOpen: consoleState.show, height: consoleState.height });
}

export async function startConsole(): Promise<void> {
  await api.consoleSetTitles(Object.fromEntries(SOURCES.map((s) => [s, t(s)]))).catch(() => {});
  const saved = jsonFromBytes<{ isOpen?: boolean; height?: number }>(getPref("settings.console.state"), {});
  consoleState.show = saved.isOpen ?? false;
  consoleState.height = Math.min(Math.max(saved.height ?? 200, 150), 400);
  consoleState.output = await api.consoleOutput().catch(() => "");
  await listen<string>("console-append", (event) => {
    let output = consoleState.output + event.payload;
    const lines = output.split("\n");
    if (lines.length > MAX_LINES + 1) output = lines.slice(lines.length - MAX_LINES - 1).join("\n");
    consoleState.output = output;
  });
  await listen("console-cleared", () => (consoleState.output = ""));
}

export function toggleConsole(): void {
  consoleState.show = !consoleState.show;
  save();
}

/** Opening the info sidebar closes the console (files view, Lipo, orphaned files). */
export function closeConsole(): void {
  if (!consoleState.show) return;
  consoleState.show = false;
  save();
}

export function setConsoleHeight(height: number): void {
  consoleState.height = Math.min(Math.max(height, 150), 400);
  save();
}
