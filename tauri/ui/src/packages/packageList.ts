// The rules of the Packages page that need no system (Views/PackageView.swift): search, sort
// and the texts of a row.
import type { PackageRow } from "../lib/api";

/** `PackageSortOption`, in the order of its menu. */
export const SORTS = [
  { id: "name", title: "Name", icon: "list.bullet" },
  { id: "id", title: "ID", icon: "number" },
  { id: "installer", title: "Installer", icon: "app.badge" },
] as const;

export type SortId = (typeof SORTS)[number]["id"];

/** `localizedCaseInsensitiveContains`. */
function contains(text: string, search: string, language: string): boolean {
  const fold = (s: string) => s.normalize("NFKC").toLocaleLowerCase(language);
  return fold(text).includes(fold(search));
}

/** `filteredPackages`: the search (name, identifier, version), then the order; by installer,
 * the packages without one come last. */
export function filterPackages(packages: PackageRow[], search: string, sort: SortId, language: string): PackageRow[] {
  let list = packages;
  if (search !== "") {
    list = list.filter((p) => contains(p.displayName, search, language) || contains(p.id, search, language) || contains(p.version, search, language));
  }
  const collator = new Intl.Collator(language, { sensitivity: "base" });
  const byName = (a: PackageRow, b: PackageRow) => collator.compare(a.displayName, b.displayName);
  switch (sort) {
    case "name":
      return [...list].sort(byName);
    case "id":
      return [...list].sort((a, b) => collator.compare(a.id, b.id));
    case "installer":
      return [...list].sort((a, b) => {
        const first = a.installProcessName;
        const second = b.installProcessName;
        if (first === "" && second === "") return byName(a, b);
        if (first === "") return 1;
        if (second === "") return -1;
        return collator.compare(first, second);
      });
  }
}

/** The install location as shown: "/" added in front when PackageKit gives it without. */
export function locationPath(location: string): string {
  return location.startsWith("/") ? location : `/${location}`;
}

/** `formatGroupName`: Apple's prefixes taken off. */
export function groupName(group: string): string {
  return group.replaceAll("com.apple.group.", "").replaceAll("com.apple.", "");
}

/** The files of the Uninstall sheet that the filter keeps. */
export function filterFiles(files: string[], search: string, language: string): string[] {
  return search === "" ? files : files.filter((f) => contains(f, search, language));
}
