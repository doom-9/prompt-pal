import { View } from "nsh";
import { Voice } from "promptpal-native";
import { RED } from "./colors";

const WEIGHTS = [0.55, 1, 0.85, 0.65];

const level = await Voice.level();

/** How loud the user speaks. */
export function VoiceBars() {
  return (
    <View class="h-4 flex-row items-center gap-1">
      {WEIGHTS.map((weight) => (
        <View
          style={{
            width: 3,
            height: Math.max(4, 14 * Math.min(1, Math.max(0.15, level().level * weight))),
            borderRadius: 1.5,
            backgroundColor: RED,
          }}
        />
      ))}
    </View>
  );
}
