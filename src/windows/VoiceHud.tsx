import { computed, createMotion, effect, reduceMotion, signal, Text, untracked, View } from "nsh";
import { Window } from "nsh/desktop";
import { Voice, type VoicePhase } from "promptpal-native";
import { GREEN, ORANGE, RED } from "../ui/colors";
import { Spinner } from "../ui/controls";
import { Icon } from "../ui/Icon";
import { clip, countLines, island, STAGE } from "../ui/island";
import { activeTopCenter, type TopCenter } from "../ui/screen";
import { VoiceBars } from "../ui/VoiceBars";

const WHITE = "#ffffff";
const FONT_SIZE = 12;
const PADDING = 16;
/** An icon and the gap beside it. */
const ICON_ROOM = 22;
const WORDS = {
  idle: "",
  recording: "正在录音",
  transcribing: "正在识别…",
  polishing: "正在润色…",
  copied: "已复制，按 ⌘V 粘贴",
};
/** Swings a little past its size as it opens, and does not as it closes. */
const OPENING = "spring(380, 29)";
const CLOSING = "spring(420, 41)";
const CLOSING_TIME = 420;
/** The window shows the closed island first, for the opening to start from. */
const FIRST_FRAME = 30;

const state = await Voice.state();
const visible = computed(() => state().phase !== "idle" && !state().deliversHere);

const place = signal<TopCenter>({ x: 0, y: 0, notch: null });
const opened = signal(false);
const expanded = signal(false);
/** What the island says: the last of it stays while it closes. */
const shown = signal(state());

let step: ReturnType<typeof setTimeout> | undefined;
effect(() => {
  clearTimeout(step);
  if (visible()) {
    shown.set(state());
    const isOpen = untracked(opened);
    if (!isOpen) {
      place.set(activeTopCenter() ?? place());
      opened.set(true);
    }
    step = setTimeout(() => expanded.set(true), isOpen ? 0 : FIRST_FRAME);
  } else {
    expanded.set(false);
    step = setTimeout(() => opened.set(false), CLOSING_TIME);
  }
});

/** What the island says beside its icon. */
const words = computed(() => {
  const { phase, message } = shown();
  return phase === "failed" ? message : WORDS[phase];
});
/** The island as it is open: the content does not move while it swings. */
const frame = computed(() => {
  const width = island(place(), 1).width - 2 * PADDING - ICON_ROOM;
  return island(place(), countLines(words(), FONT_SIZE, width));
});
const shape = computed(() => (expanded() ? frame() : island(place(), 0)));

/** Not a component: those run once, and this follows `shown`. */
function message() {
  const { phase } = shown();
  const { width, height, top, header } = frame();
  const { style } = createMotion({
    enter: { keyframes: { opacity: [0, 1], scale: [0.85, 1] }, duration: 220, delay: 60, easing: "easeOut" },
  });
  const isRecording = phase === "recording";
  return (
    <View
      class={`flex-row items-center gap-2 ${isRecording ? "justify-between" : "justify-center"}`}
      style={{
        position: "absolute",
        left: (STAGE.width - width) / 2,
        top: top + header,
        width,
        height: height - header,
        paddingHorizontal: PADDING,
        ...style,
      }}
    >
      {icon(phase)}
      <Text class="line-clamp-4" style={{ color: WHITE, fontSize: FONT_SIZE, lineHeight: 17, fontWeight: "500", flexShrink: 1 }}>
        {words()}
      </Text>
      {isRecording && <VoiceBars />}
    </View>
  );
}

function icon(phase: VoicePhase) {
  switch (phase) {
    case "recording":
      return <RecordingDot />;
    case "copied":
      return <Icon name="check" size={14} color={GREEN} />;
    case "failed":
      return <Icon name="warning" size={14} color={ORANGE} />;
    default:
      return <Spinner size={13} color={WHITE} />;
  }
}

function RecordingDot() {
  return (
    <View
      style={{
        width: 9,
        height: 9,
        borderRadius: 4.5,
        backgroundColor: RED,
        animationName: reduceMotion() ? "none" : "pulse",
        animationDuration: 1400,
        animationIterationCount: "infinite",
        animationFrameRate: 30,
      }}
    />
  );
}

/** What voice input does, in an island that grows down from the notch. */
export function VoiceHud() {
  return (
    <Window
      id="voice-hud"
      kind="overlay"
      // Above the menu bar, which the notch is part of.
      level="screenSaver"
      defaultSize={STAGE}
      defaultPosition={{ x: place().x - STAGE.width / 2, y: place().y }}
      open={opened()}
    >
      <View
        style={{
          ...STAGE,
          backgroundColor: "#000000",
          clipPath: clip(shape()),
          // Without a notch to come out of, it fades in and out.
          opacity: expanded() || place().notch ? 1 : 0,
          transitionProperty: reduceMotion() ? "opacity" : "clip-path, opacity",
          transitionTimingFunction: expanded() ? OPENING : CLOSING,
        }}
      >
        <View style={{ ...STAGE, opacity: expanded() ? 1 : 0, transitionProperty: "opacity", transitionDuration: 120 }}>{message()}</View>
      </View>
    </Window>
  );
}
