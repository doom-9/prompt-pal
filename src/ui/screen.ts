import { type Display, displays } from "nsh/desktop";
import { Screen } from "promptpal-native";

export interface Size {
  width: number;
  height: number;
}

/** The screen the pointer is on. */
function activeScreen() {
  const { x, y } = Screen.pointer();
  const all = displays();
  const active = all.find(({ bounds: { origin, size } }) => {
    const inside = (at: number, start: number, length: number) => at >= start && at < start + length;
    return inside(x, origin.x, size.width) && inside(y, origin.y, size.height);
  });
  return active ?? all[0];
}

/** Where the voice HUD hangs from: the notch, or on a screen without one the
 * middle of its top, below the menu bar. */
export interface TopCenter {
  x: number;
  y: number;
  notch: Size | null;
}

export function topCenter({ bounds, visibleBounds, cutouts }: Pick<Display, "bounds" | "visibleBounds" | "cutouts">): TopCenter {
  const notch = cutouts[0];
  if (notch) return { x: notch.origin.x + notch.size.width / 2, y: bounds.origin.y, notch: notch.size };
  return { x: bounds.origin.x + bounds.size.width / 2, y: visibleBounds.origin.y, notch: null };
}

export function activeTopCenter() {
  const screen = activeScreen();
  return screen ? topCenter(screen) : null;
}

/** Where a window opens that the user looks for: a bit above the middle. */
export function nearTop(size: Size) {
  const area = activeScreen()?.visibleBounds;
  if (!area) return "center" as const;
  return {
    x: area.origin.x + (area.size.width - size.width) / 2,
    y: area.origin.y + (area.size.height - size.height) / 2 - area.size.height * 0.1,
  };
}
