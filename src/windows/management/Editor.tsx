import { Clipboard, computed, signal, Text, untracked, View } from "nsh";
import { Button, Input } from "nsh/base";
import { Prompts } from "promptpal-native";
import { accent, onAccent } from "../../ui/accent";
import { GlassGroup, IconButton } from "../../ui/controls";
import { Icon } from "../../ui/Icon";
import { added, createPrompt, current, removeCurrent } from "./navigation";

const copied = signal("");

function copy() {
  const prompt = current();
  if (!prompt) return;
  Clipboard.writeText(prompt.content);
  copied.set(prompt.id);
  setTimeout(() => copied() === prompt.id && copied.set(""), 1500);
}

function Toolbar() {
  const isCopied = () => copied() !== "" && copied() === current()?.id;
  const isPinned = () => current()?.pinned === true;
  const togglePin = () => {
    const prompt = current();
    if (prompt) Prompts.togglePin(prompt.id);
  };
  return (
    <View class="h-14 flex-row items-center justify-end gap-2 px-3" desktop={{ windowDrag: true }}>
      {current() && (
        <>
          <GlassGroup>
            <IconButton testID="copy" name={isCopied() ? "check" : "copy"} label={isCopied() ? "已复制" : "复制"} onPress={copy} />
            <IconButton
              testID="pin"
              name="pin"
              label={isPinned() ? "取消置顶" : "置顶"}
              color={isPinned() ? accent() : undefined}
              onPress={togglePin}
            />
          </GlassGroup>
          <GlassGroup>
            <IconButton testID="delete" name="trash" label="删除" onPress={removeCurrent} />
          </GlassGroup>
        </>
      )}
      <GlassGroup class="" tint={accent()}>
        <Button testID="create" onPress={createPrompt} class="h-9 items-center justify-center px-4">
          <Text class="text-sm font-semibold" style={{ color: onAccent() }}>
            新建
          </Text>
        </Button>
      </GlassGroup>
    </View>
  );
}

/** Made anew for each prompt, so that undo never brings back the text of
 * another one. */
function Fields(props: { id: string }) {
  const id = untracked(() => props.id);
  const prompt = untracked(current);
  const title = signal(prompt?.writtenTitle ?? "");
  const content = signal(prompt?.content ?? "");
  const isNew = untracked(added) === id;
  if (isNew) added.set("");
  const save = () => Prompts.edit(id, title(), content());
  return (
    <View class="flex-1 gap-3 px-6 pb-5">
      <Input
        testID="title"
        accessibilityLabel="标题"
        autoFocus={isNew}
        value={title()}
        onChange={({ value }) => {
          title.set(value);
          save();
        }}
        placeholder="未命名 Prompt"
        class="text-xl font-semibold text-foreground"
      />
      <Input
        testID="content"
        accessibilityLabel="内容"
        multiline
        autoCorrect={false}
        value={content()}
        onChange={({ value }) => {
          content.set(value);
          save();
        }}
        placeholder="在这里写 Prompt 的内容"
        class="flex-1 font-mono text-sm leading-6 text-foreground"
      />
    </View>
  );
}

const editing = computed(() => current()?.id ?? "");

/** Not a component: those run once, and this follows `editing`. */
function fields() {
  const id = editing();
  if (id !== "") return <Fields id={id} />;
  return (
    <View class="flex-1 items-center justify-center gap-3 pb-14">
      <Icon name="text" size={32} />
      <Text class="text-sm text-muted-foreground">还没有 Prompt，点右上角的“新建”写一条</Text>
    </View>
  );
}

/** Shows the selected prompt and saves what the user changes. */
export function Editor() {
  return (
    <View class="flex-1">
      <Toolbar />
      {fields()}
    </View>
  );
}
