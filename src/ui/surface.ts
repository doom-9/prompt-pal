import { platform } from "nsh";

// An explicit backdrop wins over glassEffect, so it is only set where there
// is no Liquid Glass (before macOS 26).
const hasGlass = platform.os === "macos" && Number.parseInt(platform.version, 10) >= 26;

/** What a floating surface is made of; its style adds `glassEffect`. */
export const surface = {
  macos: hasGlass ? {} : { backdrop: { material: "hudWindow", blending: "behindWindow" } as const },
};
