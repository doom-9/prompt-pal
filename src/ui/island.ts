import type { Size, TopCenter } from "./screen";

/** The window the island moves in: its largest shape, with room to swing. */
export const STAGE = { width: 300, height: 150 };
/** The room for one line of text, and for each further one. */
const LINE = 34;
const NEXT_LINE = 17;
/** Longer texts are cut (`line-clamp-4`). */
export const MAX_LINES = 4;

/** On a screen without a notch: its width, and what is left free above it. */
const PILL_WIDTH = 200;
const GAP = 8;

export interface Island extends Size {
  top: number;
  /** What the notch hides of it. */
  header: number;
  radius: number;
}

/** The island with room for `lines` of text below the notch; closed with
 * none. It is as wide as the notch, so that it covers no menus. */
export function island({ notch }: Pick<TopCenter, "notch">, lines: number): Island {
  const top = notch ? 0 : GAP;
  const header = notch?.height ?? 0;
  if (lines === 0) {
    return notch
      ? // A bit smaller than the notch, so that none of it shows around it.
        { width: notch.width - 4, height: notch.height - 2, top, header, radius: 10 }
      : { width: LINE, height: LINE, top, header, radius: LINE / 2 };
  }
  const height = header + LINE + (lines - 1) * NEXT_LINE;
  return { width: notch?.width ?? PILL_WIDTH, height, top, header, radius: LINE / 2 };
}

/** How many lines `text` takes at `size` points in `width`. */
export function countLines(text: string, size: number, width: number) {
  // Chinese characters are as wide as they are high, others about half.
  const length = [...text].reduce((sum, letter) => sum + (letter > "\u2e80" ? 1 : 0.6), 0);
  return Math.min(MAX_LINES, Math.max(1, Math.ceil(length / Math.floor(width / size))));
}

/** The island as a `clipPath` of the stage. One that hangs from the screen's
 * edge has square corners there. */
export function clip({ width, height, top, radius }: Island) {
  const side = (STAGE.width - width) / 2;
  const upper = top > 0 ? radius : 0;
  return `inset(${top}px ${side}px ${STAGE.height - top - height}px ${side}px round ${upper}px ${upper}px ${radius}px ${radius}px)`;
}
