import { computed, Text, View } from "nsh";
import { Window } from "nsh/desktop";
import { Voice } from "promptpal-native";
import { atBottom } from "../ui/screen";
import { surface } from "../ui/surface";

const SIZE = { width: 460, height: 76 };
const BARS = [0.55, 1, 0.85, 0.65];

const state = await Voice.state();
const level = await Voice.level();
const visible = computed(() => state().phase !== "idle" && !state().deliversHere);

function Bars() {
  return (
    <View class="h-4 flex-row items-center gap-1">
      {BARS.map((weight) => (
        <View
          style={{
            width: 3,
            height: Math.max(4, 14 * Math.min(1, Math.max(0.15, level().level * weight))),
            borderRadius: 1.5,
            backgroundColor: "#ff3b30",
          }}
        />
      ))}
    </View>
  );
}

/** Not a component: those run once, and this follows `state`. */
function message() {
  switch (state().phase) {
    case "recording":
      return (
        <>
          <View style={{ width: 9, height: 9, borderRadius: 4.5, backgroundColor: "#ff3b30" }} />
          <Text class="text-sm font-medium text-foreground">正在录音…</Text>
          <Bars />
          <Text class="text-xs text-muted-foreground">松开 ⌥ 识别</Text>
        </>
      );
    case "transcribing":
      return <Text class="text-sm font-medium text-foreground">正在识别语音…</Text>;
    case "copied":
      return <Text class="text-sm font-medium text-foreground">已复制，按 ⌘V 粘贴</Text>;
    default:
      return (
        <Text class="line-clamp-2 text-sm font-medium text-foreground">
          {state().message}
        </Text>
      );
  }
}

/** What voice input does, at the bottom of the screen. */
export function VoiceHud() {
  return (
    <Window
      id="voice-hud"
      kind="overlay"
      defaultSize={SIZE}
      // Reads `visible` to find the screen in use each time it opens.
      defaultPosition={visible() ? atBottom(SIZE, 48) : "center"}
      open={visible()}
    >
      <View style={{ flex: 1, alignItems: "center", justifyContent: "center" }}>
        <View
          {...surface}
          class="flex-row items-center gap-3"
          style={{ minHeight: 44, borderRadius: 22, paddingHorizontal: 20, paddingVertical: 8, glassEffect: "regular", overflow: "hidden" }}
        >
          {message()}
        </View>
      </View>
    </Window>
  );
}
