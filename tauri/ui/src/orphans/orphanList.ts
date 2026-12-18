// The order and the filter of the orphaned files (`filterAndSortFiles` of ZombieView.swift)
// and their "Safe to delete" badge (`isSafeOrphan` of Logic/Utilities.swift).
import type { ActivityRow, OrphanRow } from "../lib/api";
import type { SortOption } from "../files/fileList";

const lastComponent = (path: string) => path.split("/").filter((p) => p !== "").pop() ?? path;

/** Letters and digits only, lowercased (`matchFormat`); a name without any stays as it is. */
export function matchFormat(text: string): string {
  const formatted = [...text]
    .filter((c) => /[\p{L}\p{N}\p{M}]/u.test(c))
    .join("")
    .toLowerCase();
  return formatted === "" ? text : formatted;
}

/** Name: the file names as the search compares them; path: in the order of the language, case
 * ignored; size: largest first. Unlike the files of an app, apps do not come first. */
export function sortOrphans(rows: OrphanRow[], sort: SortOption, language: string): OrphanRow[] {
  if (sort === "size") return [...rows].sort((a, b) => b.size - a.size);
  if (sort === "path") {
    const collator = new Intl.Collator(language, { sensitivity: "accent", numeric: true });
    return [...rows].sort((a, b) => collator.compare(a.path, b.path));
  }
  const keyed = rows.map((row) => ({ row, key: matchFormat(lastComponent(row.path)) }));
  keyed.sort((a, b) => (a.key < b.key ? -1 : a.key > b.key ? 1 : 0));
  return keyed.map((k) => k.row);
}

/** The orphans whose file name (not the whole path) holds the text, case ignored. */
export function filterOrphans(rows: OrphanRow[], search: string, language: string): OrphanRow[] {
  if (search === "") return rows;
  const text = search.toLocaleLowerCase(language);
  return rows.filter((row) => lastComponent(row.path).toLocaleLowerCase(language).includes(text));
}

const DAY = 86_400_000;

/** Examined completely, not personal or shared data, and no activity for `days` days. */
export function isSafeOrphan(row: OrphanRow, days: number, now: number): boolean {
  const { activity } = row;
  if (!activity.complete || activity.lastActivity === null || row.warning !== null) return false;
  return activity.lastActivity * 1000 <= now - days * DAY;
}

/** Whole days since the last activity, as `Calendar.dateComponents([.day])` counts them. */
export function daysSince(activity: ActivityRow, now: number): number {
  return activity.lastActivity === null ? 0 : Math.max(0, Math.floor((now - activity.lastActivity * 1000) / DAY));
}
