// The order, the filter and the groups of the files of an app (`updateSortedFiles`,
// `filteredFiles` and `categorizedFiles` of FilesView.swift and FileListView.swift, and
// FileCategory.swift).
import type { Category, FileRow } from "../lib/api";

export type SortOption = "name" | "path" | "size";

/** In the order of `SortOptionList.allCases`, with their titles and symbols. */
export const SORT_OPTIONS: { id: SortOption; title: string; icon: string }[] = [
  { id: "name", title: "Name", icon: "textformat" },
  { id: "path", title: "Path", icon: "folder" },
  { id: "size", title: "Size", icon: "number" },
];

const isApp = (file: FileRow) => file.path.endsWith(".app");

/** Size: largest first. Name and path: the apps first, then in the order of the language,
 * case ignored (`localizedCaseInsensitiveCompare`). */
export function sortFiles(files: FileRow[], sort: SortOption, language: string): FileRow[] {
  if (sort === "size") return [...files].sort((a, b) => b.size - a.size);
  const collator = new Intl.Collator(language, { sensitivity: "accent", numeric: true });
  const key = (f: FileRow) => (sort === "name" ? f.name : f.path);
  return [...files].sort((a, b) => {
    if (isApp(a) !== isApp(b)) return isApp(a) ? -1 : 1;
    return collator.compare(key(a), key(b));
  });
}

/** The files whose name or path holds the text, case ignored. */
export function filterFiles(files: FileRow[], search: string, language: string): FileRow[] {
  if (search === "") return files;
  const text = search.toLocaleLowerCase(language);
  return files.filter((f) => f.path.toLocaleLowerCase(language).includes(text));
}

/** The categories, in their order, with their titles and symbols (`FileCategory`). */
export const CATEGORIES: { id: Category; title: string; icon: string }[] = [
  { id: "application", title: "Application Bundles", icon: "app.fill" },
  { id: "preferences", title: "Preferences", icon: "gearshape.fill" },
  { id: "caches", title: "Caches", icon: "tray.fill" },
  { id: "applicationSupport", title: "Application Support", icon: "folder.fill" },
  { id: "containers", title: "Containers", icon: "cube.box.fill" },
  { id: "logs", title: "Logs", icon: "doc.text.fill" },
  { id: "launchAgents", title: "Launch Agents & Daemons", icon: "gearshape.2.fill" },
  { id: "savedState", title: "Saved Application State", icon: "clock.arrow.circlepath" },
  { id: "internetPlugins", title: "Internet Plug-Ins", icon: "network" },
  { id: "applicationScripts", title: "Application Scripts", icon: "applescript.fill" },
  { id: "systemFiles", title: "System Files", icon: "cpu.fill" },
  { id: "userFiles", title: "User Files", icon: "person.fill" },
  { id: "other", title: "Other", icon: "questionmark.folder.fill" },
];

export interface FileGroup<Row extends FileRow = FileRow> {
  category: { id: string; title: string; icon: string };
  files: Row[];
  totalSize: number;
}

/** The files grouped by category, in the order of the categories; each group keeps the order
 * of the list. */
export function groupFiles<Row extends FileRow>(files: Row[]): FileGroup<Row>[] {
  return CATEGORIES.map((category) => {
    const inGroup = files.filter((f) => f.category === category.id);
    return { category, files: inGroup, totalSize: sizeOf(inGroup) };
  }).filter((g) => g.files.length > 0);
}

/** What only Spotlight found, in one group after the files of the app: with the search of the
 * contents on, other apps' files that mention the app can be far more than its own. */
export function spotlightGroup(files: FileRow[]): FileGroup {
  return {
    category: { id: "spotlight", title: "Other files found by Spotlight", icon: "magnifyingglass" },
    files,
    totalSize: sizeOf(files),
  };
}

export const sizeOf = (files: FileRow[]) => files.reduce((sum, f) => sum + f.size, 0);

/** What "Select All" ticks (`automaticSelection`): every file but personal folders, shared
 * app data and loose Spotlight matches, plus the app itself wherever it is. Files in the
 * Trash, whose box cannot be ticked, are left out too. */
export function automaticSelection(files: FileRow[], appPath: string): FileRow[] {
  return files.filter((f) => !f.inTrash && (f.warning === null || f.path === appPath));
}

/** "5 seconds ago", "now" (`formatRelativeTime`: full words; under a second, "now"). */
export function relativeTime(date: number, now: number, language: string): string {
  const format = new Intl.RelativeTimeFormat(language, { numeric: "auto", style: "long" });
  const seconds = Math.floor((now - date) / 1000);
  if (seconds < 1) return format.format(0, "second");
  const units: [Intl.RelativeTimeFormatUnit, number][] = [
    ["year", 31_536_000],
    ["month", 2_592_000],
    ["week", 604_800],
    ["day", 86_400],
    ["hour", 3600],
    ["minute", 60],
  ];
  for (const [unit, length] of units) {
    if (seconds >= length) return new Intl.RelativeTimeFormat(language, { style: "long" }).format(-Math.floor(seconds / length), unit);
  }
  return new Intl.RelativeTimeFormat(language, { style: "long" }).format(-seconds, "second");
}
