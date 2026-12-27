import { computed, createMotion, effect, reduceMotion, signal, Text, untracked, View } from "nsh";
import { Window } from "nsh/desktop";
import { Voice } from "promptpal-native";
import { GREEN, ORANGE, RED } from "../ui/colors";
import { Spinner } from "../ui/controls";
import { Icon } from "../ui/Icon";
import { clip, type Extent, island, STAGE, WING } from "../ui/island";
import { activeTopCenter, type TopCenter } from "../ui/screen";
import { VoiceBars } from "../ui/VoiceBars";

const WHITE = "#ffffff";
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

const content = computed<Extent>(() => (["recording", "transcribing"].includes(shown().phase) ? "compact" : "message"));
const shape = computed(() => island(place(), expanded() ? content() : "closed"));
/** Where the content is laid out: it does not move while the island does. */
const frame = computed(() => island(place(), content()));

/** Not a component: those run once, and this follows `shown`. */
function message() {
  const { phase, message } = shown();
  const { width, height, top, header } = frame();
  const { style } = createMotion({
    enter: { keyframes: { opacity: [0, 1], scale: [0.85, 1] }, duration: 220, delay: 60, easing: "easeOut" },
  });
  const box = { position: "absolute", left: (STAGE.width - width) / 2, width, ...style } as const;
  if (content() === "compact") {
    const wing = { width: WING, alignItems: "center", justifyContent: "center" } as const;
    const recording = phase === "recording";
    return (
      <View class="flex-row justify-between" style={{ ...box, top, height }} accessibilityLabel={recording ? "正在录音" : "正在识别语音"}>
        <View style={wing}>{recording ? <RecordingDot /> : <Spinner size={14} color={WHITE} />}</View>
        <View style={wing}>
          {recording ? <VoiceBars /> : <Text style={{ color: WHITE, fontSize: 11, fontWeight: "500" }}>识别中</Text>}
        </View>
      </View>
    );
  }
  const copied = phase === "copied";
  return (
    <View class="flex-row items-center justify-center gap-2.5 px-6" style={{ ...box, top: top + header, height: height - header }}>
      <Icon name={copied ? "check" : "warning"} size={15} color={copied ? GREEN : ORANGE} />
      <Text class="line-clamp-2 text-sm font-medium" style={{ color: WHITE, flexShrink: 1 }}>
        {copied ? "已复制，按 ⌘V 粘贴" : message}
      </Text>
    </View>
  );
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

/** What voice input does, in an island that grows out of the notch. */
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
