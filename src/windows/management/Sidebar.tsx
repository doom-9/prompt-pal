import { computed, keymap, List, Text, View, type JSX } from "nsh";
import { Button, Input } from "nsh/base";
import type { PromptItem } from "promptpal-native";
import { accent, onAccent } from "../../ui/accent";
import { Icon, type IconName } from "../../ui/Icon";
import { control } from "../../ui/surface";
import { current, matches, openManagement, openSettings, page, query, select, type SettingsPage, step } from "./navigation";

export const SIDEBAR = 240;
/** Between the glass and the window's edges. */
export const GAP = 8;

export const PAGES: { id: SettingsPage; icon: IconName; label: string }[] = [
  { id: "general", icon: "general", label: "通用" },
  { id: "shortcuts", icon: "keyboard", label: "快捷键" },
  { id: "quickAsk", icon: "sparkle", label: "速问" },
  { id: "voice", icon: "waveform", label: "语音输入" },
];

type Row = { id: string; heading: string } | { id: string; prompt: PromptItem };

/** The matches under headings, once some of them are pinned. */
const rows = computed<Row[]>(() => {
  const toRow = (prompt: PromptItem) => ({ id: prompt.id, prompt });
  const pinned = matches().filter((prompt) => prompt.pinned);
  const others = matches().filter((prompt) => !prompt.pinned);
  if (pinned.length === 0) return others.map(toRow);
  return [
    { id: "pinned", heading: "置顶" },
    ...pinned.map(toRow),
    ...(others.length > 0 ? [{ id: "others", heading: "其他" }, ...others.map(toRow)] : []),
  ];
});

function Entry(props: {
  icon: IconName;
  label: string;
  onPress: () => void;
  isSelected?: boolean;
  note?: string;
  testID?: string;
}) {
  const color = () => (props.isSelected ? onAccent() : undefined);
  return (
    <Button
      testID={props.testID}
      selected={props.isSelected}
      onPress={props.onPress}
      class={`h-8 flex-row items-center gap-2 rounded-lg px-2.5 ${props.isSelected ? "" : "hover:bg-foreground/5"}`}
      style={{ backgroundColor: props.isSelected ? accent() : undefined }}
    >
      <Icon name={props.icon} size={14} color={color()} />
      <Text class="line-clamp-1 flex-1 text-sm text-foreground" style={{ color: color() }}>
        {props.label}
      </Text>
      {props.note && (
        <Text class="text-xs text-muted-foreground" style={{ color: color() }}>
          {props.note}
        </Text>
      )}
    </Button>
  );
}

function PromptEntry(props: { prompt: PromptItem }) {
  return (
    <Entry
      icon={props.prompt.pinned ? "pin" : "text"}
      label={props.prompt.title}
      note={props.prompt.uses > 0 ? String(props.prompt.uses) : undefined}
      isSelected={props.prompt.id === current()?.id}
      onPress={() => select(props.prompt.id)}
    />
  );
}

function Search() {
  // Up and Down leave the field alone and move through the list.
  let bindings: (() => void)[] = [];
  const bind = () => {
    unbind();
    bindings = [
      keymap.bind("down", () => step(1), { when: "always", repeat: true }),
      keymap.bind("up", () => step(-1), { when: "always", repeat: true }),
    ];
  };
  const unbind = () => {
    for (const remove of bindings) remove();
    bindings = [];
  };
  let composing = false;
  return (
    <View class="mx-3 h-8 flex-row items-center gap-2 rounded-full bg-foreground/5 px-3">
      <Icon name="search" size={13} />
      <Input
        testID="filter"
        value={query()}
        onChange={({ value }) => query.set(value)}
        onFocus={() => composing || bind()}
        onBlur={unbind}
        // The input method needs these keys while it composes.
        onCompositionChange={(event) => {
          composing = event.composing;
          if (composing) unbind();
          else bind();
        }}
        placeholder="搜索"
        class="flex-1 text-sm text-foreground"
      />
      {query() !== "" && (
        <Button testID="clear-filter" accessibilityLabel="清空搜索" onPress={() => query.set("")}>
          <Icon name="clear" size={14} />
        </Button>
      )}
    </View>
  );
}

function PromptList() {
  return (
    <View class="flex-1 gap-2">
      <Search />
      <List
        each={rows()}
        keyExtractor={(row) => row.id}
        estimatedItemSize={34}
        contentStyle={{ paddingHorizontal: 8, paddingBottom: 8, gap: 2 }}
        style={{ flex: 1 }}
        empty={() => (
          <Text class="py-10 text-center text-xs text-muted-foreground">
            {query() === "" ? "还没有 Prompt" : "没有匹配的 Prompt"}
          </Text>
        )}
      >
        {(row) => <View>{entry(row())}</View>}
      </List>
      <View class="px-2 pb-2">
        <Entry testID="open-settings" icon="settings" label="设置" onPress={openSettings} />
      </View>
    </View>
  );
}

function entry(row: Row) {
  return "prompt" in row ? (
    <PromptEntry prompt={row.prompt} />
  ) : (
    <Text class="px-2.5 pb-1 pt-2 text-xs font-semibold text-muted-foreground">{row.heading}</Text>
  );
}

function SettingsList() {
  return (
    <View class="flex-1 gap-0.5 px-2">
      <Entry testID="back" icon="back" label="返回 Prompt" onPress={openManagement} />
      <View class="h-2" />
      {PAGES.map(({ id, icon, label }) => (
        <Entry
          testID={`page-${id}`}
          icon={icon}
          label={label}
          isSelected={page() === id}
          onPress={() => page.set(id)}
        />
      ))}
    </View>
  );
}

/** The glass that floats at the left of the window. */
export function Sidebar(): JSX.Element {
  return (
    <View
      {...control}
      class="absolute"
      style={{
        left: GAP,
        top: GAP,
        bottom: GAP,
        width: SIDEBAR,
        borderRadius: 14,
        borderCurve: "continuous",
        glassEffect: "regular",
        overflow: "hidden",
      }}
    >
      {/* The window's buttons are here. */}
      <View class="h-11" desktop={{ windowDrag: true }} />
      {page() === "prompts" ? <PromptList /> : <SettingsList />}
    </View>
  );
}
