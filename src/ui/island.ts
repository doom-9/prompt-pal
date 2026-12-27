import type { Size, TopCenter } from "./screen";

/** The window the island moves in: its largest shape, with room to swing. */
export const STAGE = { width: 480, height: 140 };

/** What shows beside the notch, on either side. */
export const WING = 54;

const MESSAGE = { width: 380, height: 48 };
const PILL = { width: 132, height: 36 };
/** Between the menu bar and the island of a screen without a notch. */
const GAP = 8;

export type Extent = "closed" | "compact" | "message";

export interface Island extends Size {
  top: number;
  /** Above the message: as tall as the notch, which hides what is there. */
  header: number;
  radius: number;
}

export function island({ notch }: Pick<TopCenter, "notch">, extent: Extent): Island {
  if (!notch) {
    const size = extent === "message" ? MESSAGE : PILL;
    const width = extent === "closed" ? PILL.height : size.width;
    return { width, height: size.height, top: GAP, header: 0, radius: size.height / 2 };
  }
  const compact = notch.width + 2 * WING;
  switch (extent) {
    // A bit smaller than the notch, so that none of it shows around it.
    case "closed":
      return { width: notch.width - 4, height: notch.height - 2, top: 0, header: notch.height, radius: 10 };
    case "compact":
      return { width: compact, height: notch.height, top: 0, header: notch.height, radius: 12 };
    case "message":
      return {
        width: Math.max(compact, MESSAGE.width),
        height: notch.height + MESSAGE.height,
        top: 0,
        header: notch.height,
        radius: 24,
      };
  }
}

/** The island as a `clipPath` of the stage. One that hangs from the screen's
 * edge has square corners there. */
export function clip({ width, height, top, radius }: Island) {
  const side = (STAGE.width - width) / 2;
  const upper = top > 0 ? radius : 0;
  return `inset(${top}px ${side}px ${STAGE.height - top - height}px ${side}px round ${upper}px ${upper}px ${radius}px ${radius}px)`;
}
