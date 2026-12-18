// The filters, sort and quick filter of the File Search page (port of FileSearchModels.swift
// and of `sortedResults` in Views/FileSearchView.swift).
import { t } from "../lib/i18n.svelte";

export type SearchType = "filesAndFolders" | "filesOnly" | "foldersOnly";

export const SEARCH_TYPES: { id: SearchType; title: string; icon: string }[] = [
  { id: "filesAndFolders", title: "Files & Folders", icon: "doc.on.doc" },
  { id: "filesOnly", title: "Files Only", icon: "doc" },
  { id: "foldersOnly", title: "Folders Only", icon: "folder" },
];

export type NameMode = "contains" | "doesntContain" | "startsWith" | "endsWith" | "equals" | "regex";
export type ExtensionMode = "includes" | "excludes";
export type SizeMode = "greaterThan" | "lessThan" | "between" | "equals";
export type DateMode = "createdBefore" | "createdAfter" | "createdBetween" | "modifiedBefore" | "modifiedAfter" | "modifiedBetween";
export type KindMode = "file" | "folder" | "package" | "alias";
export type TagMode = "hasTag" | "hasAnyOfTags" | "hasAllOfTags" | "doesntHaveTag";
export type CommentMode = "contains" | "doesntContain" | "equals" | "isEmpty";

/** A filter as the search takes it (`FilterType`); `label` is the text of its chip for the
 * sizes and dates, written when it is added. */
export type SearchFilter =
  | { kind: "name"; mode: NameMode; value: string }
  | { kind: "extension"; mode: ExtensionMode; value: string }
  | { kind: "size"; mode: SizeMode; value: number; max: number | null; label: string }
  | { kind: "date"; mode: DateMode; start: number; end: number; label: string }
  | { kind: "kind"; mode: KindMode }
  | { kind: "tags"; mode: TagMode; value: string }
  | { kind: "comment"; mode: CommentMode; value: string };

export type FilterKind = SearchFilter["kind"];

/** The modes of each filter, with their `displayName`. */
export const MODES = {
  name: [
    ["contains", "Name contains"],
    ["doesntContain", "Name doesn't contain"],
    ["startsWith", "Name starts with"],
    ["endsWith", "Name ends with"],
    ["equals", "Name equals"],
    ["regex", "Name matches regex"],
  ],
  extension: [
    ["includes", "Extension is"],
    ["excludes", "Extension is not"],
  ],
  size: [
    ["greaterThan", "Size greater than"],
    ["lessThan", "Size less than"],
    ["between", "Size between"],
    ["equals", "Size equals"],
  ],
  date: [
    ["createdBefore", "Created before"],
    ["createdAfter", "Created after"],
    ["createdBetween", "Created between"],
    ["modifiedBefore", "Modified before"],
    ["modifiedAfter", "Modified after"],
    ["modifiedBetween", "Modified between"],
  ],
  kind: [
    ["file", "File"],
    ["folder", "Folder"],
    ["package", "Package"],
    ["alias", "Alias"],
  ],
  tags: [
    ["hasTag", "Has tag"],
    ["hasAnyOfTags", "Has any of tags"],
    ["hasAllOfTags", "Has all of tags"],
    ["doesntHaveTag", "Doesn't have tag"],
  ],
  comment: [
    ["contains", "Comment contains"],
    ["doesntContain", "Comment doesn't contain"],
    ["equals", "Comment equals"],
    ["isEmpty", "Comment is empty"],
  ],
} as const satisfies Record<FilterKind, readonly (readonly [string, string])[]>;

export function modeTitle(kind: FilterKind, mode: string): string {
  const found = (MODES[kind] as readonly (readonly [string, string])[]).find(([id]) => id === mode);
  return found ? t(found[1]) : mode;
}

/** `FilterType.id`: two filters alike are one. */
export function filterId(filter: SearchFilter): string {
  switch (filter.kind) {
    case "size":
      return `size_${filter.mode}_${filter.value}_${filter.max ?? 0}`;
    case "date":
      return `date_${filter.mode}_${filter.start}_${filter.end}`;
    case "kind":
      return `kind_${filter.mode}`;
    default:
      return `${filter.kind}_${filter.mode}_${filter.value}`;
  }
}

/** `displayText`: the text of a chip. */
export function filterText(filter: SearchFilter): string {
  switch (filter.kind) {
    case "kind":
      return t("Kind: %@", modeTitle("kind", filter.mode));
    case "size":
    case "date":
      return `${modeTitle(filter.kind, filter.mode)}: ${filter.label}`;
    default:
      // "Comment is empty" has no value to show (the Swift chip ended with ": ").
      return filter.value === "" ? modeTitle(filter.kind, filter.mode) : `${modeTitle(filter.kind, filter.mode)}: ${filter.value}`;
  }
}

/** One item found. */
export interface SearchRow {
  path: string;
  name: string;
  isDirectory: boolean;
  size: number;
  modified: number | null;
  modifiedText: string;
}

/** `URL.pathExtension`. */
export function extensionOf(name: string): string {
  const dot = name.lastIndexOf(".");
  return dot <= 0 ? "" : name.slice(dot + 1);
}

/** The Type column: "Folder", the extension in capitals, or "File". */
export function typeText(row: SearchRow): string {
  if (row.isDirectory) return t("Folder");
  const extension = extensionOf(row.name);
  return extension === "" ? t("File") : extension.toUpperCase();
}

export type SortColumn = "name" | "type" | "size" | "dateModified";

/** The rows in the order of the table, then those the quick filter keeps (name or path). */
export function sortedRows(rows: SearchRow[], column: SortColumn, ascending: boolean, quickFilter: string, language: string): SearchRow[] {
  const collator = new Intl.Collator(language, { numeric: true, sensitivity: "base" });
  const types = new Map<SearchRow, string>();
  const type = (row: SearchRow) => {
    let text = types.get(row);
    if (text === undefined) {
      text = typeText(row);
      types.set(row, text);
    }
    return text;
  };
  const compare = (a: SearchRow, b: SearchRow): number => {
    switch (column) {
      case "name":
        return collator.compare(a.name, b.name);
      case "type":
        return collator.compare(type(a), type(b));
      case "size":
        return a.size - b.size;
      case "dateModified":
        return (a.modified ?? 0) - (b.modified ?? 0);
    }
  };
  let list = rows.slice().sort((a, b) => (ascending ? compare(a, b) : compare(b, a)));
  const wanted = quickFilter.toLocaleLowerCase(language);
  if (wanted !== "") {
    list = list.filter((r) => r.name.toLocaleLowerCase(language).includes(wanted) || r.path.toLocaleLowerCase(language).includes(wanted));
  }
  return list;
}

/** `formatElapsedTime`: m:ss. */
export function elapsedText(seconds: number): string {
  const whole = Math.floor(seconds);
  return `${Math.floor(whole / 60)}:${String(whole % 60).padStart(2, "0")}`;
}

/** The parts of the path bar: "/" then each folder, with the path it opens. */
export function pathParts(path: string): { name: string; path: string }[] {
  const parts = [{ name: "/", path: "/" }];
  let current = "";
  for (const part of path.split("/").filter((p) => p !== "")) {
    current += `/${part}`;
    parts.push({ name: part, path: current });
  }
  return parts;
}

/** Seconds since 1970 of the beginning of a day ("YYYY-MM-DD", local time), and of the day
 * `after` days later. */
export function dayStart(day: string, after = 0): number {
  const [year, month, date] = day.split("-").map(Number);
  return new Date(year ?? 1970, (month ?? 1) - 1, (date ?? 1) + after).getTime() / 1000;
}

/** Today, as a date field writes it. */
export function today(): string {
  const now = new Date();
  return `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, "0")}-${String(now.getDate()).padStart(2, "0")}`;
}

/** A number typed in a size field ("1.5" or "1,5"); null when it is not one. */
export function parseNumber(text: string): number | null {
  const trimmed = text.trim().replace(",", ".");
  if (!/^\d+(\.\d+)?$/.test(trimmed)) return null;
  return Number(trimmed);
}
