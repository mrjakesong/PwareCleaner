// The colours of the window (port of Style/Theme.swift): five colours for dark and five for
// light, the user's own from Settings > Interface when set.
import { getPref } from "./prefs.svelte";

const DARK = ["#1a1b1f", "#2d2e33", "#ffffff", "#929292", "#419cff"];
const LIGHT = ["#fdfcfa", "#f6f5f2", "#1e1e1e", "#676767", "#0068da"];
const NAMES = ["primary-bg", "secondary-bg", "primary-text", "secondary-text", "accent"];

const scheme = $state({ dark: matchMedia("(prefers-color-scheme: dark)").matches });
matchMedia("(prefers-color-scheme: dark)").addEventListener("change", (e) => (scheme.dark = e.matches));

export function isDark(): boolean {
  return scheme.dark;
}

/** Five colours: the custom ones where given, the defaults for the rest. */
export function colors(dark: boolean): string[] {
  const defaults = dark ? DARK : LIGHT;
  const custom = getPref(dark ? "settings.interface.customDarkColors" : "settings.interface.customLightColors");
  if (!custom) return defaults;
  const given = custom.split(",").map((c) => c.trim());
  return defaults.map((d, i) => (given[i] ? hex(given[i]) : d));
}

/** `Color(hex:)`: the hexadecimal digits of the text, as 0xRRGGBB. */
function hex(text: string): string {
  const digits = text.replace(/[^0-9a-fA-F]/g, "");
  const value = parseInt(digits || "0", 16) & 0xffffff;
  return "#" + value.toString(16).padStart(6, "0");
}

/** Sets the colours on the page as CSS variables (--primary-bg, --secondary-bg,
 * --primary-text, --secondary-text, --accent). */
export function applyTheme(): void {
  const root = document.documentElement.style;
  colors(scheme.dark).forEach((color, i) => root.setProperty(`--${NAMES[i]}`, color));
  root.setProperty("color-scheme", scheme.dark ? "dark" : "light");
  document.documentElement.dataset.scheme = scheme.dark ? "dark" : "light";
}
