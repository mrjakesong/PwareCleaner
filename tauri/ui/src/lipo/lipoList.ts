// The rules of the Lipo page that need no system (Views/LipoView/LipoView.swift): which apps
// are shown and in which order.
import type { AppRow } from "../lib/api";

export const SORTS = [
  { id: "name", title: "Name", icon: "list.bullet" },
  { id: "savings", title: "Savings Size", icon: "arrow.down.circle" },
  { id: "binary", title: "Bundle Size", icon: "doc.circle" },
] as const;

export type SortId = (typeof SORTS)[number]["id"];

export interface Estimate {
  size: number;
  savings: number;
}

/** The saving as a share of the app's size, in whole percent (as Swift: rounded down). */
export function percent(app: AppRow, estimate: Estimate | undefined): number {
  return estimate && app.size > 0 ? Math.floor((estimate.savings / app.size) * 100) : 0;
}

function contains(text: string, search: string, language: string): boolean {
  const fold = (s: string) => s.normalize("NFKC").toLocaleLowerCase(language);
  return fold(text).includes(fold(search));
}

/** `universalApps`: excluded apps out, the search, apps without saving hidden once measured
 * (unless shown in the settings), the 1 MB filter, then the order. */
export function visibleApps(
  apps: AppRow[],
  options: {
    excluded: Set<string>;
    search: string;
    estimates: Map<string, Estimate>;
    showZero: boolean;
    minSavings: boolean;
    sort: SortId;
    language: string;
  },
): AppRow[] {
  const { excluded, search, estimates, showZero, minSavings, sort, language } = options;
  let list = apps.filter((a) => !excluded.has(a.path));
  if (search !== "") list = list.filter((a) => contains(a.name, search, language) || contains(a.path, search, language));
  if (!showZero && estimates.size > 0) list = list.filter((a) => !estimates.has(a.path) || percent(a, estimates.get(a.path)) > 0);
  if (minSavings && estimates.size > 0) list = list.filter((a) => (estimates.get(a.path)?.savings ?? 0) >= 1024 * 1024);
  const collator = new Intl.Collator(language, { sensitivity: "base" });
  switch (sort) {
    case "name":
      return [...list].sort((a, b) => collator.compare(a.name, b.name));
    case "savings":
      return [...list].sort((a, b) => (estimates.get(b.path)?.savings ?? 0) - (estimates.get(a.path)?.savings ?? 0));
    case "binary":
      return [...list].sort((a, b) => b.size - a.size);
  }
}
