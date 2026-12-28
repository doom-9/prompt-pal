// The app's windows, with buttons for what happens outside of them.
import { mount, signal, Text, View } from "nsh";
import { Button } from "nsh/base";
import { Application, GlobalShortcut, Window } from "nsh/desktop";
import { delivered, deliversHere, setItems, settingsState, times, uses, voiceState } from "promptpal-native";
import { changeShortcut, onShortcut, shortcutLabel } from "./src/shortcuts";
import { Management } from "./src/windows/management/Management";
import { createPrompt, openManagement, openSettings } from "./src/windows/management/navigation";
import { Picker, togglePicker } from "./src/windows/Picker";
import { QuickAsk, toggleQuickAsk } from "./src/windows/QuickAsk";
import { VoiceHud } from "./src/windows/VoiceHud";

const log = signal<string[]>([]);
const registered = new Map<string, () => void>();

// Headless runs have no other apps: `alt+t` plays a shortcut one of them has.
Object.assign(GlobalShortcut, {
  register: async (shortcut: string, run: () => void) => {
    if (shortcut === "alt+t") return false;
    registered.set(shortcut, run);
    return true;
  },
  unregister: (shortcut: string) => {
    registered.delete(shortcut);
  },
});

let launches = false;
Object.assign(Application, {
  launchAtLogin: async () => launches,
  setLaunchAtLogin: async (enabled: boolean) => {
    launches = enabled;
  },
});

const show = (phase: typeof voiceState extends () => { phase: infer P } ? P : never, message = "", deliversHere = false) =>
  voiceState.set({ phase, message, deliversHere });

const STEPS: Record<string, () => unknown> = {
  recording: () => show("recording"),
  transcribing: () => show("transcribing"),
  polishing: () => show("polishing"),
  copied: () => show("copied"),
  failed: () => show("failed", "连接失败"),
  idle: () => show("idle"),
  "recording here": () => show("recording", "", true),
  "take time": () => times.set({ transcribing: 0.62, polishing: times().transcribing && 1.84 }),
  picker: () => togglePicker(),
  "quick ask": () => toggleQuickAsk(),
  manage: () => openManagement(),
  "say 你好": () => delivered.set({ count: delivered().count + 1, text: "你好" }),
  "no prompts": () => setItems([]),
  listen: () => onShortcut("picker", togglePicker),
  "listen taken": () => {
    settingsState.set({ ...settingsState(), pickerShortcut: "alt+t" });
    return onShortcut("picker", togglePicker);
  },
  "change to alt+p": () => changeShortcut("picker", "alt+p"),
  "change to alt+t": () => changeShortcut("picker", "alt+t"),
  "change to alt+a": () => changeShortcut("picker", "alt+a"),
  "press alt+space": () => registered.get("alt+space")?.(),
  "press alt+space twice": () => {
    registered.get("alt+space")?.();
    setTimeout(() => registered.get("alt+space")?.(), 50);
  },
  "press alt+p": () => registered.get("alt+p")?.(),
  report: () =>
    log.set([
      `uses ${uses.join()}`,
      `shortcuts ${[...registered.keys()].join()}`,
      `label ${shortcutLabel("picker")}`,
      `delivers here ${deliversHere()}`,
      `settings ${JSON.stringify(settingsState())}`,
      `launches ${launches}`,
    ]),
};

mount(() => (
  <>
    <Window id="main">
      <View>
        {Object.entries(STEPS).map(([name, run]) => (
          <Button testID={name} onPress={() => void run()}>
            <Text>{name}</Text>
          </Button>
        ))}
        <Text>{log().join("\n")}</Text>
      </View>
    </Window>
    <VoiceHud />
    <Management />
    <Picker onManage={openManagement} onCreate={createPrompt} />
    <QuickAsk onSettings={openSettings} />
  </>
));
