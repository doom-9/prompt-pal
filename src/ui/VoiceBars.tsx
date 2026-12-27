import { View } from "nsh";
import { Voice } from "promptpal-native";
import { RED } from "./colors";

const WEIGHTS = [0.55, 1, 0.85, 0.65];
const HEIGHT = 16;

const level = await Voice.level();

/** How loud the user speaks. */
export function VoiceBars() {
  const cut = (weight: number) => (HEIGHT - Math.max(4, HEIGHT * Math.min(1, level().level * weight))) / 2;
  return (
    <View class="flex-row items-center gap-1">
      {WEIGHTS.map((weight) => (
        <View
          style={{
            width: 3,
            height: HEIGHT,
            backgroundColor: RED,
            clipPath: `inset(${cut(weight)}px 0px ${cut(weight)}px 0px round 1.5px)`,
            transitionProperty: "clip-path",
            transitionDuration: 110,
            transitionTimingFunction: "ease-out",
          }}
        />
      ))}
    </View>
  );
}
