// Colours of Settings > Interface > Theme (Style/Theme.swift): hex text, and hue, saturation
// and brightness for the colour picker.

export type HSB = { hue: number; saturation: number; brightness: number };

/** `isValidHexColor`: "#" then six hexadecimal digits. */
export function isValidHex(text: string): boolean {
  return /^#[0-9a-fA-F]{6}$/.test(text.trim());
}

/** The five colours of a "Color String", trimmed. */
export function splitColors(text: string): string[] {
  return text.split(",").map((c) => c.trim());
}

/** `Color(hex:)` read as red, green, blue from 0 to 1 (the digits of the text, as 0xRRGGBB). */
function rgb(hex: string): [number, number, number] {
  const value = parseInt(hex.replace(/[^0-9a-fA-F]/g, "") || "0", 16) & 0xffffff;
  return [((value >> 16) & 0xff) / 255, ((value >> 8) & 0xff) / 255, (value & 0xff) / 255];
}

export function hsbFromHex(hex: string): HSB {
  const [r, g, b] = rgb(hex);
  const max = Math.max(r, g, b);
  const delta = max - Math.min(r, g, b);
  let hue = 0;
  if (delta > 0) {
    if (max === r) hue = ((g - b) / delta + 6) % 6;
    else if (max === g) hue = (b - r) / delta + 2;
    else hue = (r - g) / delta + 4;
    hue /= 6;
  }
  return { hue, saturation: max === 0 ? 0 : delta / max, brightness: max };
}

/** `hexString`, rounded to the nearest step (the Swift app truncated, so a colour saved again
 * and again grew darker). */
export function hexFromHsb({ hue, saturation, brightness }: HSB): string {
  const f = (n: number) => {
    const k = (n + hue * 6) % 6;
    return brightness - brightness * saturation * Math.max(0, Math.min(k, 4 - k, 1));
  };
  return "#" + [f(5), f(3), f(1)].map((c) => Math.round(Math.min(1, Math.max(0, c)) * 255).toString(16).padStart(2, "0")).join("");
}
