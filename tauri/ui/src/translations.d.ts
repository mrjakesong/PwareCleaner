declare module "virtual:translations" {
  /** The languages of the string catalog, the source language ("en") included. */
  export const languages: string[];
  /** The texts of a language: key (English text) → text, or its plural forms. */
  export function load(language: string): Promise<Record<string, string | Record<string, string>>>;
}
