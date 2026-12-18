// The texts of versions of the Updates page (buildVersionText of UpdateRowViewSidebar.swift
// and UpdateDetailView.swift).
import type { UpdateRow, UpdateSource } from "../lib/api";

/** `stripBrewRevisionSuffix` (core/src/brew.rs `strip_revision`): the version up to the first
 * character that is neither a letter, a digit nor a dot ("1.2,abc" and "1.2_1" are "1.2"). */
export function stripRevision(version: string): string {
  const end = version.search(/[^\p{L}\p{N}.]/u);
  const kept = end === -1 ? version : version.slice(0, end);
  return kept.replace(/[^\p{L}\p{N}]+$/u, "");
}

export function shown(version: string, source: UpdateSource): string {
  return source === "Homebrew" ? stripRevision(version) : version;
}

/** A build number cut after `length` characters. */
export function shortBuild(build: string | null, length: number): string | null {
  if (build === null) return null;
  return build.length > length ? build.slice(0, length) + "..." : build;
}

/** A piece of a version text, with its colour. */
export type Piece = { text: string; tone: "old" | "new" | "secondary" | "plain" };

/** The version of a row of the list: installed → available. */
export function rowVersion(row: UpdateRow): Piece[] {
  if (row.source === "Unsupported" || row.source === "Current") return [{ text: row.app.version, tone: "secondary" }];
  if (row.availableVersion === null) return [{ text: row.app.version, tone: "plain" }];
  return [
    { text: shown(row.app.version, row.source), tone: "old" },
    { text: " → ", tone: "secondary" },
    { text: shown(row.availableVersion, row.source), tone: "new" },
  ];
}

/** The version of the detail view, with the build numbers of Sparkle. `buildWord` is the
 * translated "build". */
export function detailVersion(row: UpdateRow, buildWord: string): Piece[] {
  if (row.source === "Current" || row.availableVersion === null) return [{ text: row.app.version, tone: "plain" }];
  const installed = shown(row.app.version, row.source);
  const available = shown(row.availableVersion, row.source);
  if (row.source !== "Sparkle") {
    return [
      { text: installed, tone: "old" },
      { text: " → ", tone: "plain" },
      { text: available, tone: "new" },
    ];
  }
  const installedBuild = shortBuild(row.app.buildNumber, 6);
  const availableBuild = shortBuild(row.availableBuild, 6);
  const pieces: Piece[] = [{ text: installed, tone: "old" }];
  if (installedBuild !== null) pieces.push({ text: ` (${installedBuild})`, tone: "secondary" });
  if (available === "" && availableBuild !== null) {
    pieces.push({ text: ` → ${buildWord} `, tone: "plain" }, { text: availableBuild, tone: "new" });
    return pieces;
  }
  pieces.push({ text: " → ", tone: "plain" }, { text: available, tone: "new" });
  if (installed !== "" && installed === available) {
    pieces.push({ text: " (", tone: "plain" });
    if (availableBuild !== null) pieces.push({ text: availableBuild, tone: "secondary" });
    pieces.push({ text: ")", tone: "plain" });
  } else if (availableBuild !== null) {
    pieces.push({ text: ` (${availableBuild})`, tone: "secondary" });
  }
  return pieces;
}
