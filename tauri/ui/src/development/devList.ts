// The rules of the Developer page that need no system (Views/DevelopmentView.swift): the
// search of the paths and the order of the pip packages.
import type { PipPackage } from "../lib/api";

/** `localizedCaseInsensitiveContains`. */
export function contains(text: string, search: string, language: string): boolean {
  const fold = (s: string) => s.normalize("NFKC").toLocaleLowerCase(language);
  return fold(text).includes(fold(search));
}

/** `PipSortOption`, in the order of its menu. */
export const PIP_SORTS = [
  { id: "name", title: "Name", icon: "list.bullet" },
  { id: "size", title: "Size", icon: "arrow.up.arrow.down" },
] as const;

export type PipSortId = (typeof PIP_SORTS)[number]["id"];

/** A package name as pip compares them (PEP 503), as core/dev_paths.rs. */
export function normalizedName(name: string): string {
  return name.toLowerCase().replace(/[-_.]+/g, "-");
}

/** By name, or by size, largest first (unknown sizes last). */
export function sortPip(packages: PipPackage[], sort: PipSortId, size: (p: PipPackage) => number | undefined, language: string): PipPackage[] {
  const collator = new Intl.Collator(language, { sensitivity: "base" });
  const byName = (a: PipPackage, b: PipPackage) => collator.compare(a.name, b.name);
  if (sort === "name") return [...packages].sort(byName);
  return [...packages].sort((a, b) => (size(b) ?? -1) - (size(a) ?? -1) || byName(a, b));
}
