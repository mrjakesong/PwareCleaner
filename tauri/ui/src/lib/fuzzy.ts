// Port of Logic/FuzzySearch.swift: every letter of the query must be found, in order;
// runs of consecutive letters weigh more. Accented letters also match their plain form.

interface Character {
  content: string;
  normalised: string;
}

/** `String.normalise()`: lower case, and the ASCII form of each character (the Swift app
 * used a lossy ASCII conversion; here the accents are taken off). */
function normalise(text: string): Character[] {
  return [...text.toLowerCase()].map((c) => {
    const plain = c.normalize("NFD").replace(/[\u0300-\u036f]/g, "");
    return { content: c, normalised: /^[\x00-\x7f]*$/.test(plain) ? plain : "?" };
  });
}

/** The length of the prefix of `query` at `index` that is this character, if any. */
function prefixLength(query: string, character: Character, index: number): number | undefined {
  const rest = query.slice(index);
  for (const prefix of [character.content, character.normalised]) {
    if (prefix && rest.startsWith(prefix)) return prefix.length;
  }
  return undefined;
}

/** The weight of `text` for `query`: 0 when not every letter of the query is found. */
export function fuzzyWeight(text: string, query: string): number {
  const search = query.toLowerCase();
  let total = 0;
  let patternIndex = 0;
  let current = 0;
  let matched = 0;
  let run = 0;
  for (const character of normalise(text)) {
    const length = prefixLength(search, character, patternIndex);
    if (length !== undefined) {
      patternIndex += length;
      current += 1;
      run += 1;
    } else {
      current = 0;
      matched += run;
      run = 0;
    }
    total += current;
  }
  matched += run;
  return [...search].length === matched ? total : 0;
}

/** The items whose text matches, heaviest first (`fuzzySearch(query:)`). */
export function fuzzySearch<T>(items: T[], query: string, text: (item: T) => string): T[] {
  return items
    .map((item) => ({ item, weight: fuzzyWeight(text(item), query) }))
    .filter((r) => r.weight > 0)
    .sort((a, b) => b.weight - a.weight)
    .map((r) => r.item);
}
