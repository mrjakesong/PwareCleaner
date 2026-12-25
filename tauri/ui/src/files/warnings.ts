// Why an item is listed without being selected (`UserContentWarningBadge`, and the reasons the
// search of an app's files adds): the label VoiceOver reads and the help of the warning sign.
// The files view and the orphaned files show the same sign.
import type { FileRow } from "../lib/api";

export const warnings: Record<NonNullable<FileRow["warning"]>, { label: string; help: string }> = {
  personal: {
    label: "Personal folder: not selected automatically, check before deleting",
    help: "This item is in a personal folder (Documents, Desktop, home…). It may contain your own files, so it is not selected automatically. Check its contents before selecting it.",
  },
  loose: {
    label: "Found by Spotlight in another app's files: not selected automatically",
    help: "Only Spotlight found this item, because its content or details mention the app. It lies among the files of another app, so it is not selected automatically. Check before selecting it.",
  },
  shared: {
    label: "Shared app data: not selected automatically",
    help: "This is a Group Container: data shared by apps of the same developer. No installed app claims it, but it is not selected automatically. Check before selecting it.",
  },
  // Another copy of the app is installed: that copy, and what both copies use.
  copy: {
    label: "Another copy of the app is installed: not selected automatically",
    help: "Another copy of this app is installed elsewhere. This item is that copy, or something it still uses, so it is not selected automatically. Check before selecting it.",
  },
  // Found by the search itself on a name that only resembles the app's.
  guess: {
    label: "Uncertain match: not selected automatically",
    help: "The name of this item only resembles the app's: it holds a part of its name or identifier, or a word another installed app uses too. It may belong to another app, so it is not selected automatically. Check before selecting it.",
  },
};
