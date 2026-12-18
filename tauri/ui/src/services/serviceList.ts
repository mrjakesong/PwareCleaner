// The rules of the Services page that need no system (Views/DaemonView.swift): kinds, filters,
// search, status texts and colours, orphan texts.
import type { ServiceOrphanReason, ServiceRow } from "../lib/api";
import { t } from "../lib/i18n.svelte";

/** `LaunchItemType`: title, symbol and colour of each kind. */
export const KINDS = {
  agent: { title: "Launch Agent", icon: "person.circle", color: "var(--blue)" },
  daemon: { title: "Launch Daemon", icon: "gear.circle", color: "var(--purple)" },
  service: { title: "XPC Service", icon: "network.circle", color: "var(--teal)" },
} as const;

/** `LaunchItemFilter`, in the order of its menu. */
export const FILTERS = [
  { id: "all", title: "All", icon: "list.bullet" },
  { id: "loaded", title: "Loaded.filter", icon: "checkmark.circle" },
  { id: "unloaded", title: "Unloaded", icon: "xmark.circle" },
  { id: "running", title: "Running", icon: "play.circle" },
  { id: "agents", title: "Launch Agents", icon: "person.circle" },
  { id: "daemons", title: "Launch Daemons", icon: "gear.circle" },
  { id: "services", title: "XPC Services", icon: "network" },
  { id: "orphaned", title: "Orphaned", icon: "exclamationmark.triangle" },
] as const;

export type FilterId = (typeof FILTERS)[number]["id"];

export const isLoaded = (row: ServiceRow) => row.status !== "Not Loaded";

/** Apple's services are never listed. */
export const listed = (rows: ServiceRow[]) => rows.filter((r) => !r.label.startsWith("com.apple."));

/** `localizedCaseInsensitiveContains`: no case, no width; accents count. */
function contains(text: string, search: string, language: string): boolean {
  const fold = (s: string) => s.normalize("NFKC").toLocaleLowerCase(language);
  return fold(text).includes(fold(search));
}

/** `filteredItems`: the search (label, property list, app), then the filter. */
export function filterServices(rows: ServiceRow[], search: string, filter: FilterId, language: string): ServiceRow[] {
  let items = listed(rows);
  if (search !== "") {
    items = items.filter(
      (r) => contains(r.label, search, language) || contains(r.path, search, language) || (r.bundlePath !== null && contains(r.bundlePath, search, language)),
    );
  }
  switch (filter) {
    case "all":
      return items;
    case "loaded":
      return items.filter(isLoaded);
    case "unloaded":
      return items.filter((r) => !isLoaded(r));
    case "running":
      return items.filter((r) => r.statusInfo.isRunning);
    case "agents":
      return items.filter((r) => r.kind === "agent");
    case "daemons":
      return items.filter((r) => r.kind === "daemon");
    case "services":
      return items.filter((r) => r.kind === "service");
    case "orphaned":
      return items.filter((r) => r.orphanReason !== null);
  }
}

/** Red for an error, green when running, blue when loaded, orange otherwise. */
export function statusColor(row: ServiceRow): string {
  if (row.statusInfo.isError) return "var(--red)";
  if (row.statusInfo.isRunning) return "var(--green)";
  if (isLoaded(row)) return "var(--blue)";
  return "var(--orange)";
}

/** `LaunchStatusInfo.text`. A status launchctl printed as text is shown as is. */
export function statusText(row: ServiceRow): string {
  const { key, arg } = row.statusInfo;
  if (key === "%@") return arg ?? "";
  return arg === null ? t(key) : t(key, arg);
}

/** `OrphanServiceRemover.describe`. */
export function orphanText(reason: ServiceOrphanReason): string {
  switch (reason.kind) {
    case "emptyDefinition":
      return t("Orphaned: this property list defines no service");
    case "missingProgram":
      return t("Orphaned: %@ no longer exists", reason.detail);
    case "missingApp":
      return t("Orphaned: no app with the identifier %@ is left", reason.detail);
    case "unusedUpdater":
      return t("Orphaned: no %@ app is left for this updater", reason.detail);
  }
}
