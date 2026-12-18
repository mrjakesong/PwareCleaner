// The rules of the Browse section that need no system (Views/Brew/SearchInstallSection.swift and
// HomebrewManager.updateInstalledCategories): rows, search, order and categories.
import type { BrewAvailable, BrewInstalled } from "../lib/api";
import { contains } from "../development/devList";

/** A package as a row shows it (`HomebrewSearchResult`). */
export interface BrowseRow {
  name: string;
  displayName: string | null;
  description: string | null;
  version: string | null;
  isCask: boolean;
  tap: string | null;
}

export type Category = "outdated" | "formulae" | "casks";

export const CATEGORIES: Record<Category, { title: string; icon: string }> = {
  outdated: { title: "Outdated", icon: "arrow.triangle.2.circlepath" },
  formulae: { title: "Formulae", icon: "terminal" },
  casks: { title: "Casks", icon: "shippingbox" },
};

/** `BrewPackageSortOption`, in the order of its menu. */
export const SORTS = [
  { id: "name", title: "Name", icon: "list.bullet" },
  { id: "size", title: "Size", icon: "arrow.up.arrow.down" },
] as const;

export type SortId = (typeof SORTS)[number]["id"];

/** homebrew/core and homebrew/cask (a package without a tap is one of them): their packages
 * have details in Homebrew's API. */
export function isOfficialTap(tap: string | null): boolean {
  return tap === null || tap === "homebrew/core" || tap === "homebrew/cask";
}

/** `stripBrewRevisionSuffix`, as core/src/brew.rs `strip_revision`. */
export function stripRevision(version: string): string {
  return version.replace(/[^\p{L}\p{N}.].*$/u, "").replace(/[^\p{L}\p{N}]+$/u, "");
}

/** The search of the name, the name shown and the description. */
export function matches(row: BrowseRow, query: string, language: string): boolean {
  if (query === "") return true;
  return [row.name, row.displayName, row.description].some((text) => text !== null && contains(text, query, language));
}

/** An installed package as a row: a cask under its app's name when its app is known, else
 * the name of its file or of the API (`convertToSearchResult`). */
export function installedRow(pkg: BrewInstalled, appName: string | null, availableName: string | null): BrowseRow {
  return {
    name: pkg.name,
    displayName: (pkg.isCask ? appName : null) ?? pkg.displayName ?? availableName,
    description: pkg.description,
    version: pkg.version,
    isCask: pkg.isCask,
    tap: pkg.tap,
  };
}

export function availableRow(pkg: BrewAvailable, cask: boolean): BrowseRow {
  return { name: pkg.name, displayName: pkg.displayName, description: pkg.description, version: pkg.version, isCask: cask, tap: null };
}

/** By the name shown, or by size, largest first. */
export function sortRows(rows: BrowseRow[], sort: SortId, size: (row: BrowseRow) => number, language: string): BrowseRow[] {
  const collator = new Intl.Collator(language, { sensitivity: "base", numeric: false });
  const byName = (a: BrowseRow, b: BrowseRow) => collator.compare(a.displayName ?? a.name, b.displayName ?? b.name);
  if (sort === "name") return [...rows].sort(byName);
  return [...rows].sort((a, b) => size(b) - size(a) || byName(a, b));
}
