import { displays } from "nsh/desktop";
import { Screen } from "promptpal-native";

interface Size {
  width: number;
  height: number;
}

/** What windows may cover of the screen the pointer is on. */
function activeArea() {
  const { x, y } = Screen.pointer();
  const all = displays();
  const active = all.find(({ bounds: { origin, size } }) => {
    const inside = (at: number, start: number, length: number) => at >= start && at < start + length;
    return inside(x, origin.x, size.width) && inside(y, origin.y, size.height);
  });
  return (active ?? all[0])?.visibleBounds;
}

/** Where a window opens: centred, `above` points from the screen's bottom. */
export function atBottom(size: Size, above: number) {
  const area = activeArea();
  if (!area) return "center" as const;
  return {
    x: area.origin.x + (area.size.width - size.width) / 2,
    y: area.origin.y + area.size.height - size.height - above,
  };
}

/** Where a window opens that the user looks for: a bit above the middle. */
export function nearTop(size: Size) {
  const area = activeArea();
  if (!area) return "center" as const;
  return {
    x: area.origin.x + (area.size.width - size.width) / 2,
    y: area.origin.y + (area.size.height - size.height) / 2 - area.size.height * 0.1,
  };
}
