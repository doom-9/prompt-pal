import { computed, Text, View } from "nsh";
import { Window } from "nsh/desktop";
import { Voice } from "promptpal-native";
import { ORANGE, RED } from "../ui/colors";
import { Spinner } from "../ui/controls";
import { Icon } from "../ui/Icon";
import { atBottom } from "../ui/screen";
import { surface } from "../ui/surface";
import { VoiceBars } from "../ui/VoiceBars";

const SIZE = { width: 460, height: 76 };

const state = await Voice.state();
const visible = computed(() => state().phase !== "idle" && !state().deliversHere);

/** Not a component: those run once, and this follows `state`. */
function message() {
  switch (state().phase) {
    case "recording":
      return (
        <>
          <View style={{ width: 9, height: 9, borderRadius: 4.5, backgroundColor: RED }} />
          <Text class="text-sm font-medium text-foreground">正在录音…</Text>
          <VoiceBars />
          <Text class="text-xs text-muted-foreground">松开 ⌥ 识别</Text>
        </>
      );
    case "transcribing":
      return (
        <>
          <Spinner size={15} />
          <Text class="text-sm font-medium text-foreground">正在识别语音…</Text>
        </>
      );
    case "copied":
      return (
        <>
          <Icon name="check" size={15} />
          <Text class="text-sm font-medium text-foreground">已复制，按 ⌘V 粘贴</Text>
        </>
      );
    default:
      return (
        <>
          <Icon name="warning" size={15} color={ORANGE} />
          <Text class="line-clamp-2 text-sm font-medium text-foreground">{state().message}</Text>
        </>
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
