import { keymap } from "nsh";
import { AlertDialog } from "nsh/base";
import { GlobalShortcut } from "nsh/desktop";
import { Settings, type ShortcutAction, Voice } from "promptpal-native";

const settings = await Settings.state();

const ACTIONS: Record<ShortcutAction, { name: string; shortcut: () => string }> = {
  picker: { name: "快速选择", shortcut: () => settings().pickerShortcut },
  quickAsk: { name: "速问", shortcut: () => settings().quickAskShortcut },
};

const handlers: Partial<Record<ShortcutAction, () => void>> = {};

/** The shortcut of `action` as the system shows it: `⌥Space`. */
export const shortcutLabel = (action: ShortcutAction) => keymap.label(ACTIONS[action].shortcut());

/** Runs `run` when the user presses the shortcut of `action`, in any app. */
export async function onShortcut(action: ShortcutAction, run: () => void) {
  handlers[action] = run;
  if (!(await register(action, ACTIONS[action].shortcut()))) {
    await say(
      `${ACTIONS[action].name}快捷键注册失败`,
      `${shortcutLabel(action)} 可能已被系统或其他应用占用，请在设置里换一个。`,
    );
  }
}

/** Gives `action` another shortcut. The old one stays when that fails. */
export async function changeShortcut(action: ShortcutAction, next: string) {
  const old = ACTIONS[action].shortcut();
  if (next === old || next === "") return;
  const problem = Settings.shortcutProblem(action, next);
  if (problem) return say("不能使用这个快捷键", problem);
  if (!(await register(action, next))) {
    return say("快捷键注册失败", `${keymap.label(next)} 可能已被系统或其他应用占用，已保留原来的快捷键。`);
  }
  GlobalShortcut.unregister(old);
  Settings.setShortcut(action, next);
}

function register(action: ShortcutAction, shortcut: string) {
  return GlobalShortcut.register(shortcut, () => {
    // It may hold Option, which would start a recording.
    Voice.shortcutPressed();
    handlers[action]?.();
  });
}

export async function say(title: string, description: string) {
  await AlertDialog.show({ title, description, actions: [{ id: "ok", label: "好" }] });
}
