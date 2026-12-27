import { accentColor, computed } from "nsh";

/** What marks the selection: the color the user chose in the system. */
export const accent = computed(() => accentColor() ?? "#007aff");

/** What reads well on `accent`: black on the light ones, such as yellow. */
export const onAccent = computed(() => {
  const channel = (at: number) => Number.parseInt(accent().slice(at, at + 2), 16);
  const brightness = (channel(1) * 299 + channel(3) * 587 + channel(5) * 114) / 1000;
  return brightness > 170 ? "#000000" : "#ffffff";
});
