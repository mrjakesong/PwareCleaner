// The rules of the Plugins page that need no system (Views/PluginsView.swift): sorting,
// search, and the symbol and colour of each category.
import type { PluginRow } from "../lib/api";

/** `PluginSortOption`, in the order of its menu. */
export const SORTS = [
  { id: "name", title: "Name", icon: "list.bullet" },
  { id: "category", title: "Category", icon: "folder.fill" },
  { id: "size", title: "Size", icon: "arrow.up.arrow.down" },
  { id: "dateModified", title: "Date Modified", icon: "clock" },
] as const;

export type SortId = (typeof SORTS)[number]["id"];

/** `localizedCaseInsensitiveContains`. */
function contains(text: string, search: string, language: string): boolean {
  const fold = (s: string) => s.normalize("NFKC").toLocaleLowerCase(language);
  return fold(text).includes(fold(search));
}

/** `filteredPlugins`: the search (name, path, category), then the order. Sorting by size
 * uses the sizes measured so far: the Swift page sorted on a size it never filled in, so
 * that order did nothing. */
export function filterPlugins(
  plugins: PluginRow[],
  search: string,
  sort: SortId,
  sizes: Map<string, number>,
  language: string,
): PluginRow[] {
  let list = plugins;
  if (search !== "") {
    list = list.filter((p) => contains(p.name, search, language) || contains(p.path, search, language) || contains(p.category, search, language));
  }
  const collator = new Intl.Collator(language, { sensitivity: "base" });
  const byName = (a: PluginRow, b: PluginRow) => collator.compare(a.name, b.name);
  switch (sort) {
    case "name":
      return [...list].sort(byName);
    case "category":
      return [...list].sort((a, b) => collator.compare(a.category, b.category) || byName(a, b));
    case "size":
      return [...list].sort((a, b) => (sizes.get(b.path) ?? 0) - (sizes.get(a.path) ?? 0));
    case "dateModified":
      return [...list].sort((a, b) => (b.dateModified ?? 0) - (a.dateModified ?? 0));
  }
}

/** The plug-ins by category, categories in order of their names (`groupedPlugins.keys.sorted()`). */
export function groupPlugins(plugins: PluginRow[]): [string, PluginRow[]][] {
  const groups = new Map<string, PluginRow[]>();
  for (const plugin of plugins) {
    const group = groups.get(plugin.category);
    if (group) group.push(plugin);
    else groups.set(plugin.category, [plugin]);
  }
  return [...groups.entries()].sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0));
}

/** `iconForCategory`: the symbol of a category's header. */
export const CATEGORY_ICONS: Record<string, string> = {
  Audio: "music.note",
  PreferencePanes: "gearshape.2",
  QuickLook: "eye",
  "Screen Savers": "photo.on.rectangle.angled",
  "Internet Plug-Ins": "network",
  "Core Image": "camera.filters",
  ColorPickers: "paintpalette",
  Fonts: "textformat",
  Dictionaries: "book.closed",
  Automator: "gearshape.arrow.triangle.2.circlepath",
  "Safari Extensions": "safari",
  "Motion Templates": "film",
  Spotlight: "magnifyingglass",
  Services: "gear",
  "Address Book": "person.crop.rectangle",
  "Contextual Menu": "contextualmenu.and.cursorarrow",
  "Input Methods": "keyboard",
  Widgets: "square.grid.2x2",
};

/** `pluginIcon` and `pluginColor` of a row. */
export function rowLook(category: string): { icon: string; color: string } {
  const looks: Record<string, [string, string]> = {
    Audio: ["waveform", "--purple"],
    PreferencePanes: ["gearshape", "--blue"],
    QuickLook: ["magnifyingglass", "--green"],
    "Screen Savers": ["display", "--orange"],
    "Internet Plug-Ins": ["globe", "--red"],
    ColorPickers: ["paintpalette", "--pink"],
    Fonts: ["textformat", "--brown"],
    "Safari Extensions": ["safari", "--cyan"],
    Widgets: ["square.grid.3x3", "--teal"],
  };
  const [icon, color] = looks[category] ?? ["puzzlepiece", "--gray"];
  return { icon, color: `var(${color})` };
}
