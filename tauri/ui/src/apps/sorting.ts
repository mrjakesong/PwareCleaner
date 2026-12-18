// The orders of the app list (`SortOption`), by number as the Swift app saves them.
import type { AppRow } from "../lib/api";

export const SORT_OPTIONS = [
  { id: 0, title: "App Name" },
  { id: 1, title: "App Size" },
  { id: 2, title: "Date Created" },
  { id: 3, title: "Date Added" },
  { id: 4, title: "Modified Date" },
  { id: 5, title: "Last Used Date" },
] as const;

const newestFirst = (date: (a: AppRow) => number | null) => (a: AppRow, b: AppRow) =>
  (date(b) ?? -Infinity) - (date(a) ?? -Infinity);

export function sortApps(apps: AppRow[], option: number): AppRow[] {
  const sorted = [...apps];
  switch (option) {
    case 1:
      return sorted.sort((a, b) => b.size - a.size);
    case 2:
      return sorted.sort(newestFirst((a) => a.creationDate));
    case 3:
      return sorted.sort((newestFirst((a) => a.dateAdded)));
    case 4:
      return sorted.sort(newestFirst((a) => a.contentChangeDate));
    case 5:
      return sorted.sort(newestFirst((a) => a.lastUsedDate));
    default:
      return sorted.sort((a, b) => (a.sortKey < b.sortKey ? -1 : a.sortKey > b.sortKey ? 1 : 0));
  }
}
