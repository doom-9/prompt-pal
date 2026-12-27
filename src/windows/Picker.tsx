import { Clipboard, computed, keymap, List, signal, Text, View, type ListRef } from "nsh";
import { Button, Input } from "nsh/base";
import { Window } from "nsh/desktop";
import { type PromptItem, Prompts } from "promptpal-native";
import { accent, onAccent } from "../ui/accent";
import { Icon } from "../ui/Icon";
import { nearTop } from "../ui/screen";
import { surface } from "../ui/surface";

const SIZE = { width: 640, height: 440 };
/** The prompts ⌘1 to ⌘5 copy. */
const QUICK = 5;

const prompts = await Prompts.state();
const visible = signal(false);
const query = signal("");
const selected = signal(0);

const matches = computed(() => {
  prompts().revision;
  return Prompts.search(query());
});

export function togglePicker() {
  query.set("");
  selected.set(0);
  visible.set(!visible());
}

export function hidePicker() {
  visible.set(false);
}

function copy(index: number) {
  const prompt = matches()[index];
  if (!prompt) return;
  Clipboard.writeText(prompt.content);
  hidePicker();
  Prompts.recordUse(prompt.id);
}

function Row(props: { prompt: PromptItem; index: number }) {
  const isSelected = () => props.index === selected();
  const color = () => (isSelected() ? onAccent() : undefined);
  return (
    <Button
      accessibilityLabel={props.prompt.title}
      onPress={() => copy(props.index)}
      class="mx-2 h-14 flex-row items-center gap-3 rounded-2xl px-3"
      style={{ backgroundColor: isSelected() ? accent() : "transparent", borderCurve: "continuous" }}
    >
      <Icon name={props.prompt.pinned ? "pin" : "text"} size={16} color={color() ?? (props.prompt.pinned ? accent() : undefined)} />
      <View class="flex-1 gap-0.5">
        <Text class="line-clamp-1 text-sm font-semibold text-foreground" style={{ color: color() }}>
          {props.prompt.title}
        </Text>
        <Text class="line-clamp-1 text-xs text-muted-foreground" style={{ color: color() }}>
          {props.prompt.preview}
        </Text>
      </View>
      {props.index < QUICK && (
        <Text class="text-xs font-medium text-muted-foreground" style={{ color: color() }}>
          {keymap.label(`mod+${props.index + 1}`)}
        </Text>
      )}
    </Button>
  );
}

function Hint(props: { keys: string; label: string; onPress?: () => void }) {
  const text = <Text class="text-xs text-muted-foreground">{`${props.keys} ${props.label}`}</Text>;
  return props.onPress ? <Button onPress={props.onPress}>{text}</Button> : text;
}

function Content(props: PickerProps) {
  let list: ListRef | undefined;
  const composing = signal(false);

  const move = (by: number) => {
    const next = Math.max(0, Math.min(matches().length - 1, selected() + by));
    selected.set(next);
    if (matches().length > 0) list?.scrollToIndex({ index: next, viewPosition: 0.5, animated: true });
  };
  const leaveFor = (open: () => void) => () => {
    hidePicker();
    open();
  };
  const manage = leaveFor(props.onManage);
  const create = leaveFor(props.onCreate);

  // The input method needs these keys while it composes.
  const bind = (key: string, run: () => void, repeat = false) =>
    keymap.bind(key, () => composing() || run(), { when: "always", repeat });
  bind("down", () => move(1), true);
  bind("up", () => move(-1), true);
  bind("enter", () => copy(selected()));
  bind("mod+n", create);
  bind("mod+,", manage);
  for (let index = 0; index < QUICK; index++) bind(`mod+${index + 1}`, () => copy(index));

  return (
    <View
      {...surface}
      style={{ flex: 1, borderRadius: 26, borderCurve: "continuous", glassEffect: "regular", overflow: "hidden" }}
    >
      <View class="flex-row items-center gap-3 px-5 pb-3 pt-4" desktop={{ windowDrag: true }}>
        <Icon name="search" size={20} />
        <Input
          testID="search"
          autoFocus
          value={query()}
          onChange={({ value }) => {
            query.set(value);
            selected.set(0);
            list?.scrollToOffset({ offset: 0, animated: false });
          }}
          onCompositionChange={(event) => composing.set(event.composing)}
          placeholder="搜索 Prompt…"
          class="flex-1 text-xl text-foreground"
        />
        {query() !== "" && (
          <Button testID="clear" accessibilityLabel="清空搜索" onPress={() => query.set("")}>
            <Icon name="clear" size={18} />
          </Button>
        )}
      </View>
      <List
        ref={(node) => {
          list = node;
        }}
        each={matches()}
        keyExtractor={(prompt) => prompt.id}
        estimatedItemSize={56}
        style={{ flex: 1 }}
        empty={() => (
          <Text class="py-24 text-center text-sm text-muted-foreground">
            {prompts().total === 0 ? `还没有 Prompt，按 ${keymap.label("mod+n")} 新建一条` : "没有匹配的 Prompt"}
          </Text>
        )}
      >
        {(prompt, index) => <Row prompt={prompt()} index={index()} />}
      </List>
      <View class="flex-row items-center gap-4 px-5 pb-4 pt-3">
        <Hint keys="↵" label="复制" />
        <Hint keys={`${keymap.label("mod+1")}–${QUICK}`} label="快捷复制" />
        <View class="flex-1" />
        <Hint keys={keymap.label("mod+n")} label="新建" onPress={create} />
        <Hint keys={keymap.label("mod+,")} label="管理" onPress={manage} />
        <Hint keys="Esc" label="关闭" />
      </View>
    </View>
  );
}

interface PickerProps {
  onManage: () => void;
  onCreate: () => void;
}

/** Finds a prompt and copies it, over whatever app is in front. */
export function Picker(props: PickerProps) {
  return (
    <Window
      id="picker"
      kind="popup"
      title="快速选择"
      transparent
      defaultSize={SIZE}
      // Reads `visible` to find the screen in use each time it opens.
      defaultPosition={visible() ? nearTop(SIZE) : "center"}
      open={visible()}
      onOpenChange={({ open }) => visible.set(open)}
    >
      <Content {...props} />
    </Window>
  );
}
