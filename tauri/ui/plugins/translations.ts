// The texts of the window come from the app's string catalog
// (tauri/resources/Localizable.xcstrings, started from the Swift app's catalog): the same
// keys (the English text) and the same translations, in the same 22 languages. One module per language, loaded on demand:
//   import { languages, load } from "virtual:translations";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import type { Plugin } from "vite";

const CATALOG = fileURLToPath(new URL("../../resources/Localizable.xcstrings", import.meta.url));
const ID = "virtual:translations";
const RESOLVED = "\0" + ID;

type Unit = { stringUnit?: { value: string } };
type Localization = Unit & { variations?: { plural?: Record<string, Unit> } };
type Catalog = { sourceLanguage: string; strings: Record<string, { localizations?: Record<string, Localization> }> };

/** A text, or its plural forms (one, few, many, other… as Intl.PluralRules names them). */
export type Entry = string | Record<string, string>;

function entry(localization: Localization): Entry | undefined {
  const plural = localization.variations?.plural;
  if (plural) {
    const forms: Record<string, string> = {};
    for (const [form, unit] of Object.entries(plural)) {
      if (unit.stringUnit) forms[form] = unit.stringUnit.value;
    }
    return forms;
  }
  return localization.stringUnit?.value;
}

export function translations(): Plugin {
  let catalog: Catalog | undefined;
  const read = (): Catalog => (catalog ??= JSON.parse(readFileSync(CATALOG, "utf8")) as Catalog);
  const languages = (): string[] => {
    const found = new Set<string>([read().sourceLanguage]);
    for (const text of Object.values(read().strings)) {
      for (const language of Object.keys(text.localizations ?? {})) found.add(language);
    }
    return [...found].sort();
  };
  return {
    name: "pware-translations",
    resolveId(id) {
      return id === ID || id.startsWith(ID + "/") ? "\0" + id : undefined;
    },
    load(id) {
      if (id === RESOLVED) {
        this.addWatchFile(CATALOG);
        const list = languages();
        const loaders = list.map((l) => `${JSON.stringify(l)}: () => import(${JSON.stringify(ID + "/" + l)})`).join(",\n");
        return `export const languages = ${JSON.stringify(list)};\nconst loaders = {${loaders}};\nexport function load(language) { return loaders[language]().then((m) => m.default); }\n`;
      }
      if (id.startsWith(RESOLVED + "/")) {
        const language = id.slice(RESOLVED.length + 1);
        const table: Record<string, Entry> = {};
        for (const [key, text] of Object.entries(read().strings)) {
          const localization = text.localizations?.[language];
          const value = localization && entry(localization);
          if (value !== undefined && value !== key) table[key] = value;
        }
        return `export default ${JSON.stringify(table)};\n`;
      }
      return undefined;
    },
  };
}
