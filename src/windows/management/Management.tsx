import { keymap, Text, View } from "nsh";
import { Window } from "nsh/desktop";
import { Prompts, Settings, Voice } from "promptpal-native";
import { ORANGE } from "../../ui/colors";
import { Icon } from "../../ui/Icon";
import { Editor } from "./Editor";
import { PushButton } from "./form";
import { createPrompt, openSettings, page, setWindow, step, visible } from "./navigation";
import { SettingsPages } from "./SettingsPages";
import { GAP, Sidebar, SIDEBAR } from "./Sidebar";

const prompts = await Prompts.state();
const settings = await Settings.state();

function Content() {
  const inPrompts = (run: () => void) => () => page() === "prompts" && run();
  keymap.bind("mod+n", createPrompt, { when: "always" });
  keymap.bind("mod+,", openSettings, { when: "always" });
  keymap.bind("mod+w", () => visible.set(false), { when: "always" });
  // Text fields keep these keys for themselves.
  keymap.bind("down", inPrompts(() => step(1)), { repeat: true });
  keymap.bind("up", inPrompts(() => step(-1)), { repeat: true });
  const error = () => [prompts().error, settings().error].filter(Boolean).join("\n");
  return (
    <View class="flex-1 bg-background">
      <View class="flex-1" style={{ marginLeft: SIDEBAR + GAP }}>
        {error() !== "" && (
          <View class="mx-3 mt-3 flex-row items-center gap-2 rounded-xl bg-foreground/5 px-4 py-2">
            <Icon name="warning" size={14} color={ORANGE} />
            <Text class="flex-1 select-text text-xs text-foreground">{error()}</Text>
            <PushButton label="打开目录" onPress={() => Prompts.revealFile()} />
          </View>
        )}
        {page() === "prompts" ? <Editor /> : <SettingsPages />}
      </View>
      <Sidebar />
    </View>
  );
}

/** Where the user edits prompts and changes settings. */
export function Management() {
  return (
    <Window
      ref={setWindow}
      id="management"
      title="PromptPal"
      titleBar={{ style: "hidden", height: 52, controlsOffset: { x: 21, y: 21 } }}
      defaultSize={{ width: 860, height: 580 }}
      minSize={{ width: 700, height: 460 }}
      restoreBounds
      open={visible()}
      onOpenChange={({ open }) => visible.set(open)}
      onFocusChange={({ focused }) => focused && Voice.refreshPermissions()}
    >
      <Content />
    </Window>
  );
}
