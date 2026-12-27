import { platform } from "nsh";

// An explicit backdrop wins over glassEffect, so it is only set where there
// is no Liquid Glass (before macOS 26).
const hasGlass = platform.os === "macos" && Number.parseInt(platform.version, 10) >= 26;

/** What a floating window is made of; its style adds `glassEffect`. */
export const surface = {
  macos: hasGlass ? {} : { backdrop: { material: "hudWindow", blending: "behindWindow" } as const },
};

/** What a control that floats over a window's content is made of; its style
 * adds `glassEffect`. */
export const control = {
  macos: hasGlass ? {} : { backdrop: { material: "headerView", blending: "withinWindow" } as const },
};

/** What content lies on in a transparent window: a material, not glass. */
export const contentSurface = {
  macos: { backdrop: { material: "popover", blending: "behindWindow", state: "active" } as const },
};
