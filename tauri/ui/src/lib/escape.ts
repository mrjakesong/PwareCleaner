// The Escape key closes what was opened last: a sheet, a drawer, a panel. One list for the
// window, so that with two of them open (a sheet over the first warning of a page) one press
// closes the one on top only.
const opened: { close: () => void }[] = [];

function keydown(event: KeyboardEvent) {
  // Escape that ends the entry of an input method is not for the sheet.
  if (event.key !== "Escape" || event.defaultPrevented || event.isComposing) return;
  const top = opened.at(-1);
  if (!top) return;
  event.preventDefault();
  top.close();
}

/** From now on Escape calls `close`, until the function returned is called: made to be the
 * body of an `$effect`. */
export function closesOnEscape(close: () => void): () => void {
  const entry = { close };
  if (opened.length === 0) window.addEventListener("keydown", keydown);
  opened.push(entry);
  return () => {
    opened.splice(opened.indexOf(entry), 1);
    if (opened.length === 0) window.removeEventListener("keydown", keydown);
  };
}
