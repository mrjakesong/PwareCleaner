// The notes of a release, written in GitHub's Markdown, cut into lines and pieces of text to
// show. Never made into HTML: what is not known here stays as it is written.

/** A run of text in one style; `link` is a web address (http or https, nothing else). */
export type Piece = { text: string; bold?: boolean; italic?: boolean; code?: boolean; link?: string };
export type Line =
  | { kind: "header" | "text" | "quote"; pieces: Piece[] }
  /** `marker` is "•", or the number as written; `level` counts from 0. */
  | { kind: "item"; marker: string; level: number; pieces: Piece[] }
  | { kind: "code"; pieces: Piece[] }
  | { kind: "rule" };

type Style = Omit<Piece, "text">;

/** A line longer than this is shown as it is written: looking for marks that never close takes
 * longer and longer. */
const LONGEST = 2000;

/** In order: an escaped character, code, a link, bold (two ways), italic (two ways), a web
 * address, an issue ("#12"). */
const INLINE =
  /\\(?<escaped>[!-/:-@[-`{-~])|(?<ticks>`{1,3})(?<code>.+?)(?<!`)\k<ticks>(?!`)|\[(?<label>[^\]]+)\]\((?<target>https?:\/\/[^\s)]+)(?:\s+"[^"]*")?\)|\*\*(?=\S)(?<bold>.+?)(?<=\S)\*\*(?!\*)|(?<!\w)__(?=\S)(?<bold2>.+?)(?<=\S)__(?!\w)|(?<![\w*])\*(?=[^\s*])(?<italic>.+?)(?<=[^\s*])\*(?![\w*])|(?<![\w_])_(?=[^\s_])(?<italic2>.+?)(?<=[^\s_])_(?![\w_])|(?<address>https?:\/\/[^\s<>"]+)|(?<![\w/#&])#(?<issue>\d+)\b/g;

/** An address in a sentence ends before the punctuation that follows it. */
function withoutPunctuation(address: string): string {
  let end = address.replace(/[.,;:!?*_'"]+$/, "");
  while (end.endsWith(")") && end.split(")").length > end.split("(").length) end = end.slice(0, -1);
  return end;
}

function pieces(text: string, repository: string, style: Style = {}): Piece[] {
  const result: Piece[] = [];
  const add = (piece: string, more: Style = {}) => {
    if (piece !== "") result.push({ text: piece, ...style, ...more });
  };
  if (text.length > LONGEST) return [{ text, ...style }];
  let last = 0;
  for (const match of text.matchAll(INLINE)) {
    // Inside an address cut short below.
    if (match.index < last) continue;
    add(text.slice(last, match.index));
    last = match.index + match[0].length;
    const found = match.groups!;
    const bold = found["bold"] ?? found["bold2"];
    const italic = found["italic"] ?? found["italic2"];
    if (found["escaped"] !== undefined) add(found["escaped"]);
    else if (found["code"] !== undefined) add(found["code"], { code: true });
    else if (found["label"] !== undefined) result.push(...pieces(found["label"], repository, { ...style, link: found["target"]! }));
    else if (bold !== undefined) result.push(...pieces(bold, repository, { ...style, bold: true }));
    else if (italic !== undefined) result.push(...pieces(italic, repository, { ...style, italic: true }));
    // Inside a link, an address or a number leads where the link leads.
    else if (style.link !== undefined) add(match[0]);
    else if (found["issue"] !== undefined) add(match[0], { link: `${repository}/issues/${found["issue"]}` });
    else {
      const address = withoutPunctuation(match[0]);
      last = match.index + address.length;
      // As on GitHub, a change of this project is written "#12".
      const change = address.startsWith(`${repository}/`) ? /^\/(?:pull|issues)\/(\d+)$/.exec(address.slice(repository.length)) : null;
      add(change ? `#${change[1]}` : address, { link: address });
    }
  }
  add(text.slice(last));
  return result;
}

export function notesLines(body: string, repository: string): Line[] {
  const lines: Line[] = [];
  let inCode = false;
  // Pictures are left out, as AlinFoundation did, and the comments of the author.
  const text = body.replace(/<!--[\s\S]*?-->/g, "").replace(/!\[[^\]]*\]\([^)]*\)/g, "");
  for (const line of text.split(/\r?\n/)) {
    if (/^\s*(```|~~~)/.test(line)) {
      inCode = !inCode;
      continue;
    }
    if (inCode) {
      lines.push({ kind: "code", pieces: [{ text: line, code: true }] });
      continue;
    }
    if (line.trim() === "") continue;
    const header = /^#{1,6}\s+(.*?)(?:\s+#+)?\s*$/.exec(line);
    const item = /^(\s*)(?:[-*+]|(\d+)[.)])\s+(?:\[[ xX]\]\s+)?(.*)$/.exec(line);
    const quote = /^\s*>\s?(.*)$/.exec(line);
    if (header) lines.push({ kind: "header", pieces: pieces(header[1]!, repository) });
    else if (/^\s*([-*_])(\s*\1){2,}\s*$/.test(line)) lines.push({ kind: "rule" });
    else if (item) {
      // Two spaces per level, or a tab.
      const level = Math.min(5, Math.floor(item[1]!.replaceAll("\t", "  ").length / 2));
      lines.push({ kind: "item", marker: item[2] === undefined ? "•" : `${item[2]}.`, level, pieces: pieces(item[3]!, repository) });
    } else if (quote) lines.push({ kind: "quote", pieces: pieces(quote[1]!, repository) });
    else lines.push({ kind: "text", pieces: pieces(line.trim(), repository) });
  }
  return lines;
}
