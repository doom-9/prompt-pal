import { mount } from "nsh";
import { Application, Tray } from "nsh/desktop";
import { Voice } from "promptpal-native";
import { VoiceHud } from "./src/windows/VoiceHud";
import { open as testOpen, VoiceTest } from "./src/windows/VoiceTest";
import icon from "./tray.svg";

Voice.start();

Tray.set({
  icon,
  tooltip: "PromptPal",
  menu: [
    { label: "显示测试窗口", onSelect: () => testOpen.set(true) },
    { type: "separator" },
    { label: "退出", onSelect: () => Application.quit() },
  ],
});

mount(() => (
  <>
    <VoiceTest />
    <VoiceHud />
  </>
));
Application.setQuitMode("explicit");
