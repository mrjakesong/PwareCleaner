// Native menus (SwiftUI `Menu` and `.contextMenu` are AppKit menus): built with Tauri's menu
// API and shown under the control or at the pointer.
import { CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu } from "@tauri-apps/api/menu";
import { LogicalPosition } from "@tauri-apps/api/dpi";

export type MenuEntry =
  | { header: string }
  | { separator: true }
  | { text: string; submenu: MenuEntry[]; enabled?: boolean }
  | { text: string; action: () => void; checked?: boolean; enabled?: boolean };

type Item = MenuItem | CheckMenuItem | PredefinedMenuItem | Submenu;

async function items(entries: MenuEntry[]): Promise<Item[]> {
  return Promise.all(
    entries.map(async (entry): Promise<Item> => {
      if ("separator" in entry) return PredefinedMenuItem.new({ item: "Separator" });
      if ("submenu" in entry) {
        return Submenu.new({ text: entry.text, enabled: entry.enabled ?? true, items: await items(entry.submenu) });
      }
      if ("header" in entry) return MenuItem.new({ text: entry.header, enabled: false });
      if (entry.checked !== undefined) {
        return CheckMenuItem.new({ text: entry.text, checked: entry.checked, enabled: entry.enabled ?? true, action: entry.action });
      }
      return MenuItem.new({ text: entry.text, enabled: entry.enabled ?? true, action: entry.action });
    }),
  );
}

async function build(entries: MenuEntry[]): Promise<Menu> {
  return Menu.new({ items: await items(entries) });
}

/** About the width of a menu of `entries` (texts in the menu font, with the margins of
 * AppKit's menus). */
function menuWidth(entries: MenuEntry[]): number {
  const context = document.createElement("canvas").getContext("2d");
  if (!context) return 0;
  context.font = "14px -apple-system, system-ui, sans-serif";
  let widest = 0;
  for (const entry of entries) {
    if ("separator" in entry) continue;
    const text = "header" in entry ? entry.header : entry.text;
    widest = Math.max(widest, context.measureText(text).width + ("submenu" in entry ? 24 : 0));
  }
  return widest + 48;
}

/** Shows a menu under `element` (a toolbar or menu button). A button near the right edge
 * opens its menu further left, so that the whole menu stays inside the window (seen with the
 * filter menu of the Services page, cut at the window's edge). */
export async function popupBelow(element: Element, entries: MenuEntry[]): Promise<void> {
  const rect = element.getBoundingClientRect();
  const menu = await build(entries);
  const x = Math.max(0, Math.min(rect.left, window.innerWidth - menuWidth(entries) - 8));
  await menu.popup(new LogicalPosition(x, rect.bottom + 4));
}

/** Shows a menu at the pointer (a context menu). */
export async function popupAt(event: MouseEvent, entries: MenuEntry[]): Promise<void> {
  event.preventDefault();
  const menu = await build(entries);
  await menu.popup(new LogicalPosition(event.clientX, event.clientY));
}
