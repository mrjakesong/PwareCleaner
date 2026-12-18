// The schedules of the Auto Update section: hours as the Mac shows them (Logic/ClockFormat.swift),
// the names of the weekdays and AM/PM in the app's language, a new schedule, and which rows are
// changed or saved (HomebrewAutoUpdateManager.swift: isInEditMode, saveSchedule).
import type { BrewSchedule } from "../lib/api";

/** The hours a picker offers: 0 to 23, or 1 to 12 next to an AM/PM picker. */
export function hourChoices(twelveHour: boolean): number[] {
  return twelveHour ? Array.from({ length: 12 }, (_, i) => i + 1) : Array.from({ length: 24 }, (_, i) => i);
}

/** The hour shown for a stored hour from 0 to 23. */
export function shownHour(hour: number, twelveHour: boolean): number {
  if (!twelveHour) return hour;
  return hour % 12 === 0 ? 12 : hour % 12;
}

/** The stored hour (0 to 23) for a shown hour, and AM/PM on a 12-hour clock. */
export function storedHour(shown: number, pm: boolean, twelveHour: boolean): number {
  if (!twelveHour) return shown;
  return (shown % 12) + (pm ? 12 : 0);
}

export interface ClockSymbols {
  twelveHour: boolean;
  /** Sunday first, with a capital letter like the other words of the row. */
  weekdays: string[];
  am: string;
  pm: string;
}

function capitalized(text: string, language: string): string {
  return text.charAt(0).toLocaleUpperCase(language) + text.slice(1);
}

/** `Calendar.current.weekdaySymbols`, `amSymbol` and `pmSymbol`, in `language`. */
export function clockSymbols(language: string, twelveHour: boolean): ClockSymbols {
  const weekday = new Intl.DateTimeFormat(language, { weekday: "long" });
  // 1 January 2023 was a Sunday.
  const weekdays = Array.from({ length: 7 }, (_, day) => capitalized(weekday.format(new Date(2023, 0, 1 + day, 12)), language));
  const period = (hour: number, fallback: string) =>
    new Intl.DateTimeFormat(language, { hour: "numeric", hourCycle: "h12" })
      .formatToParts(new Date(2023, 0, 1, hour))
      .find((part) => part.type === "dayPeriod")?.value ?? fallback;
  return { twelveHour, weekdays, am: period(9, "AM"), pm: period(21, "PM") };
}

/** `ScheduleOccurrence()`: weekly, today, at the time it is now. */
export function newSchedule(now = new Date()): BrewSchedule {
  return {
    id: crypto.randomUUID().toUpperCase(),
    frequency: "Weekly",
    weekday: now.getDay(),
    hour: now.getHours(),
    minute: now.getMinutes(),
    isEnabled: true,
  };
}

/** Whether a row differs from its saved version (its switch aside, saved at once), or is new. */
export function isEditing(row: BrewSchedule, saved: BrewSchedule | undefined): boolean {
  if (!saved) return true;
  return (
    saved.frequency !== row.frequency ||
    saved.weekday !== row.weekday ||
    saved.dayOfMonth !== row.dayOfMonth ||
    saved.hour !== row.hour ||
    saved.minute !== row.minute
  );
}

/** What launchd and the settings get: the saved version of each saved row, in the order of the
 * rows, with its switch as shown. Changes not saved and new rows are left out. */
export function savedList(rows: BrewSchedule[], saved: BrewSchedule[]): BrewSchedule[] {
  return rows.flatMap((row) => {
    const original = saved.find((s) => s.id === row.id);
    return original ? [{ ...original, isEnabled: row.isEnabled }] : [];
  });
}
