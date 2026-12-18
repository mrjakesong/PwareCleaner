// Texts of the window: the keys and translations of the Swift app's string catalog
// (ui/plugins/translations.ts). `t("No apps found")` is `String(localized: "No apps found")`.
import { languages, load } from "virtual:translations";
import { api } from "./api";

const state = $state<{ language: string; table: Record<string, string | Record<string, string>> }>({
  language: "en",
  table: {},
});

/** The first of the user's languages the catalog has, as Bundle.preferredLocalizations picks:
 * the whole tag, then without the region, then the language alone; English otherwise. */
export function pickLanguage(preferred: string[], available: string[]): string {
  const byLower = new Map(available.map((l) => [l.toLowerCase(), l]));
  for (const tag of preferred) {
    const parts = tag.split(/[-_]/);
    for (let n = parts.length; n > 0; n--) {
      const found = byLower.get(parts.slice(0, n).join("-").toLowerCase());
      if (found) return found;
    }
    // Chinese without a script: Hong Kong and Taiwan write traditional characters.
    if (parts[0]?.toLowerCase() === "zh") {
      const region = parts[parts.length - 1]?.toUpperCase();
      return region === "HK" || region === "MO" ? "zh-HK" : region === "TW" ? "zh-Hant" : "zh-Hans";
    }
  }
  return "en";
}

export async function loadLanguage(): Promise<void> {
  let preferred: string[] = [];
  try {
    preferred = await api.preferredLanguages();
  } catch {
    preferred = [...navigator.languages];
  }
  state.language = pickLanguage(preferred, languages);
  state.table = await load(state.language);
  document.documentElement.lang = state.language;
}

export function language(): string {
  return state.language;
}

/** `%@`, `%lld`, `%d`, `%.0f`, `%1$@` (positional) and `%%`, as String(format:) reads them. */
export function format(text: string, args: readonly unknown[]): string {
  let next = 0;
  return text.replace(/%(?:(\d+)\$)?(@|lld|ld|d|\.\d+f|f|%)/g, (_, position: string | undefined, spec: string) => {
    if (spec === "%") return "%";
    const index = position ? Number(position) - 1 : next++;
    const value = args[index];
    if (spec.endsWith("f")) {
      const digits = spec.startsWith(".") ? Number(spec.slice(1, -1)) : 6;
      return new Intl.NumberFormat(state.language, { minimumFractionDigits: digits, maximumFractionDigits: digits }).format(Number(value));
    }
    if (spec === "@") return String(value ?? "");
    return new Intl.NumberFormat(state.language, { maximumFractionDigits: 0 }).format(Number(value));
  });
}

/** The text of `key` in the user's language; arguments fill its `%@`/`%lld`. A text with
 * plural forms picks its form from the first number among the arguments. */
export function t(key: string, ...args: unknown[]): string {
  const entry = state.table[key] ?? key;
  if (typeof entry === "string") return args.length ? format(entry, args) : entry;
  const count = Number(args.find((a) => typeof a === "number") ?? 0);
  const form = new Intl.PluralRules(state.language).select(count);
  return format(entry[form] ?? entry.other ?? key, args);
}
