// Release notes come from other people's servers: they are rebuilt from an allow-list before
// being shown (the Swift app let NSAttributedString read the HTML, without scripts but with
// remote images and styles). Only text and these tags are kept; links keep only an http(s)
// address, opened by the default browser.

const KEPT = new Set([
  "p", "br", "ul", "ol", "li", "h1", "h2", "h3", "h4", "h5", "h6", "b", "strong", "i", "em", "u",
  "code", "pre", "blockquote", "a", "hr", "small", "sub", "sup", "del", "s", "dl", "dt", "dd",
]);
/** Elements whose content is dropped with them. */
const DROPPED = new Set(["script", "style", "head", "title", "iframe", "object", "embed", "noscript", "template", "svg", "math", "form", "button", "select", "textarea", "img", "video", "audio", "picture", "canvas"]);

function copy(node: Node, into: Node, document: Document): void {
  for (const child of Array.from(node.childNodes)) {
    if (child.nodeType === Node.TEXT_NODE) {
      into.appendChild(document.createTextNode(child.textContent ?? ""));
      continue;
    }
    if (child.nodeType !== Node.ELEMENT_NODE) continue;
    const element = child as Element;
    const name = element.tagName.toLowerCase();
    if (DROPPED.has(name)) continue;
    if (!KEPT.has(name)) {
      // Other elements (div, span, table…) keep their content; a block one ends a line.
      copy(element, into, document);
      if (["div", "tr", "table", "section", "article", "header", "footer"].includes(name)) into.appendChild(document.createElement("br"));
      continue;
    }
    const kept = document.createElement(name);
    if (name === "a") {
      const href = element.getAttribute("href") ?? "";
      if (/^https?:\/\//i.test(href)) kept.setAttribute("href", href);
    }
    copy(element, kept, document);
    into.appendChild(kept);
  }
}

/** The HTML of release notes, with only text, simple formatting and http(s) links. */
export function sanitizeHtml(html: string): string {
  const parsed = new DOMParser().parseFromString(html, "text/html");
  const output = document.implementation.createHTMLDocument("");
  const container = output.createElement("div");
  copy(parsed.body, container, output);
  return container.innerHTML;
}

/** The plain text of notes, when their HTML holds a single line (`lineCount == 1`). */
export function textLines(html: string): number {
  const parsed = new DOMParser().parseFromString(html, "text/html");
  return (parsed.body.innerText || parsed.body.textContent || "").split("\n").filter((l) => l.trim() !== "").length;
}
