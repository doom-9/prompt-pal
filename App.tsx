import { effect, mount } from "nsh";
import { Application, Tray } from "nsh/desktop";
import { Prompts, Settings, Voice } from "promptpal-native";
import { stop } from "./src/chat";
import { onShortcut, say, shortcutLabel } from "./src/shortcuts";
import { Management } from "./src/windows/management/Management";
import { createPrompt, openManagement, openSettings } from "./src/windows/management/navigation";
import { hidePicker, Picker, togglePicker } from "./src/windows/Picker";
import { hideQuickAsk, QuickAsk, toggleQuickAsk } from "./src/windows/QuickAsk";
import { VoiceHud } from "./src/windows/VoiceHud";
import icon from "./tray.svg";

// Only one of the two is open at a time.
const pick = () => {
  hideQuickAsk();
  togglePicker();
};
const quickAsk = () => {
  hidePicker();
  toggleQuickAsk();
};

mount(() => (
  <>
    <Management />
    <VoiceHud />
    <Picker onManage={openManagement} onCreate={createPrompt} />
    <QuickAsk onSettings={openSettings} />
  </>
));
Application.setQuitMode("explicit");

effect(() => {
  Tray.set({
    icon,
    tooltip: `PromptPal（${shortcutLabel("picker")}）`,
    menu: [
      { label: "打开快速选择", onSelect: pick },
      { label: "速问本地大模型", onSelect: quickAsk },
      { type: "separator" },
      { label: "管理 Prompt…", onSelect: openManagement },
      { label: "新建 Prompt…", onSelect: createPrompt },
      { label: "设置…", onSelect: openSettings },
      { type: "separator" },
      { label: "退出 PromptPal", onSelect: () => Application.quit() },
    ],
  });
});

// The user opened the app again, as from Finder: it has no other window.
Application.on("reopen", openManagement);

Application.on("quit", () => {
  Prompts.flush();
  stop();
  Voice.stop();
  // Paused media needs a moment to be told to play on.
  return new Promise<void>((done) => setTimeout(done, 100));
});

Voice.start();

await onShortcut("picker", pick);
await onShortcut("quickAsk", quickAsk);
const errors = [(await Prompts.state())().error, (await Settings.state())().error].filter(Boolean);
if (errors.length > 0) await say("部分数据读取失败", `${errors.join("\n")}\n无法识别的原文件已改名保留在同一文件夹。`);
