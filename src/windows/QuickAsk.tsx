import { Clipboard, computed, effect, keymap, List, signal, Text, untracked, View, type InputRef, type ListRef } from "nsh";
import { Button, Collapsible, Input, TextView } from "nsh/base";
import { Window } from "nsh/desktop";
import { Chat, type ChatMessage, Settings, Voice } from "promptpal-native";
import { ask, reset, stop } from "../chat";
import { accent, onAccent } from "../ui/accent";
import { ORANGE, RED } from "../ui/colors";
import { GlassGroup, IconButton, Spinner } from "../ui/controls";
import { Icon } from "../ui/Icon";
import { nearTop } from "../ui/screen";
import { contentSurface, control } from "../ui/surface";
import { VoiceBars } from "../ui/VoiceBars";

const SIZE = { width: 640, height: 480 };
/** What the floating bars cover of the messages. */
const TOP = 64;
const BOTTOM = 76;

const chat = await Chat.state();
const settings = await Settings.state();
const voice = await Voice.state();
const delivered = await Voice.delivered();

const visible = signal(false);
const draft = signal("");
/** The replies whose reasoning is shown. Not kept in the rows: the list uses
 * those again for other messages. */
const unfolded = signal<readonly number[]>([]);
const copied = signal<number | undefined>(undefined);

const model = computed(() => settings().quickAsk.model.trim() || "未配置模型");
/** Voice input is about this window. */
const listening = computed(() => voice().deliversHere && voice().phase !== "idle");

// Text spoken while the window is open is a question.
effect(() => Voice.deliverHere(visible()));
let heard = untracked(delivered).count;
effect(() => {
  const { count, text } = delivered();
  if (count === heard) return;
  heard = count;
  if (untracked(visible)) void ask(text);
});

function clear() {
  reset();
  draft.set("");
  unfolded.set([]);
}

export function toggleQuickAsk() {
  clear();
  visible.set(!visible());
}

export function hideQuickAsk() {
  if (!visible()) return;
  visible.set(false);
  clear();
}

function send() {
  const question = draft();
  if (question.trim() === "") return;
  draft.set("");
  void ask(question);
}

function copy({ id, content }: ChatMessage) {
  Clipboard.writeText(content);
  copied.set(id);
  setTimeout(() => copied() === id && copied.set(undefined), 1500);
}

function fold(id: number) {
  const shown = unfolded();
  unfolded.set(shown.includes(id) ? shown.filter((other) => other !== id) : [...shown, id]);
}

function Question(props: { message: ChatMessage }) {
  return (
    <View class="flex-row justify-end pl-20">
      <View class="px-4 py-2" style={{ backgroundColor: accent(), borderRadius: 18, borderCurve: "continuous" }}>
        <Text class="select-text text-sm" style={{ color: onAccent() }}>
          {props.message.content}
        </Text>
      </View>
    </View>
  );
}

function Reasoning(props: { message: ChatMessage }) {
  const isOpen = () => unfolded().includes(props.message.id);
  const isThinking = () => props.message.streaming && props.message.content === "";
  return (
    <Collapsible
      open={isOpen()}
      content={
        <Text class="select-text pl-5 pt-1 text-xs leading-5 text-muted-foreground">
          {props.message.reasoning.trim()}
        </Text>
      }
    >
      <Button
        testID="reasoning"
        expanded={isOpen()}
        onPress={() => fold(props.message.id)}
        class="flex-row items-center gap-1.5 self-start"
      >
        {isThinking() ? (
          <Spinner size={13} />
        ) : (
          <View style={{ transform: [{ rotate: isOpen() ? "90deg" : "0deg" }] }}>
            <Icon name="chevron" size={13} />
          </View>
        )}
        <Text class="text-xs font-medium text-muted-foreground">{isThinking() ? "正在思考…" : "思考过程"}</Text>
      </Button>
    </Collapsible>
  );
}

function Reply(props: { message: ChatMessage }) {
  const isWaiting = () => props.message.streaming && props.message.content === "" && props.message.reasoning === "";
  const isDone = () => !props.message.streaming && props.message.content !== "";
  const isCopied = () => copied() === props.message.id;
  return (
    <View class="gap-2 pr-6">
      {props.message.reasoning !== "" && <Reasoning message={props.message} />}
      {isWaiting() && (
        <View class="flex-row items-center gap-2">
          <Spinner size={14} />
          <Text class="text-sm text-muted-foreground">正在等待模型回复…</Text>
        </View>
      )}
      {props.message.content !== "" && (
        <TextView
          markdown={props.message.content}
          // Images would be fetched as soon as the model names one.
          options={{ streaming: props.message.streaming, preserveLineBreaks: true, html: false, images: false, math: false }}
          selectable
          links="open"
          codeBlockActions={[{ id: "copy" }]}
          class="text-sm text-foreground"
        />
      )}
      {isDone() && (
        <Button
          testID="copy-reply"
          accessibilityLabel="复制回复"
          onPress={() => copy(props.message)}
          class="flex-row items-center gap-1.5 self-start rounded-md py-1 pr-2 hover:opacity-70"
        >
          <Icon name={isCopied() ? "check" : "copy"} size={13} />
          <Text class="text-xs text-muted-foreground">{isCopied() ? "已复制" : "复制"}</Text>
        </Button>
      )}
    </View>
  );
}

function Welcome() {
  return (
    <View class="flex-1 items-center justify-center gap-3 px-10">
      <View class="size-14 items-center justify-center rounded-full bg-foreground/10">
        <Icon name="waveform" size={26} color={accent()} />
      </View>
      <Text class="text-base font-semibold text-foreground">按住 ⌥ 说话，松开自动发送</Text>
      <Text class="text-center text-xs text-muted-foreground">
        也可以直接在下方输入文字 · 窗口开着时支持连续追问 · Esc 关闭即清空
      </Text>
    </View>
  );
}

/** Not a component: those run once, and this follows `voice`. */
function voiceStatus() {
  switch (voice().phase) {
    case "recording":
      return (
        <>
          <View style={{ width: 8, height: 8, borderRadius: 4, backgroundColor: RED }} />
          <Text class="flex-1 text-xs font-medium text-foreground">正在录音… 松开 ⌥ 发送给模型</Text>
          <VoiceBars />
        </>
      );
    case "transcribing":
      return (
        <>
          <Spinner size={13} />
          <Text class="flex-1 text-xs font-medium text-foreground">正在识别语音…</Text>
        </>
      );
    default:
      return (
        <>
          <Icon name="warning" size={13} color={ORANGE} />
          <Text class="line-clamp-2 flex-1 text-xs font-medium text-foreground">{voice().message}</Text>
        </>
      );
  }
}

function Content(props: QuickAskProps) {
  let list: ListRef | undefined;
  let input: InputRef | undefined;

  const restart = () => {
    clear();
    input?.focus();
  };
  const openSettings = () => {
    hideQuickAsk();
    props.onSettings();
  };
  keymap.bind("mod+k", restart, { when: "always" });
  keymap.bind("mod+,", openSettings, { when: "always" });
  keymap.bind("mod+w", hideQuickAsk, { when: "always" });

  // A new question shows, wherever the user had scrolled to.
  const count = computed(() => chat().messages.length);
  effect(() => {
    if (count() > 0) list?.scrollToEnd({ animated: true });
  });
  const canSend = () => draft().trim() !== "";

  return (
    <View {...contentSurface} style={{ flex: 1, borderRadius: 26, borderCurve: "continuous", overflow: "hidden" }}>
      {count() === 0 ? (
        <Welcome />
      ) : (
        <List
          ref={(node) => {
            list = node;
          }}
          each={chat().messages}
          keyExtractor={(message) => String(message.id)}
          estimatedItemSize={80}
          maintainVisibleContentPosition={{ autoscrollToBottomThreshold: 40 }}
          contentStyle={{ paddingTop: TOP, paddingBottom: BOTTOM, paddingHorizontal: 20, gap: 16 }}
          scrollbarInset={{ top: TOP, bottom: BOTTOM }}
          style={{ flex: 1 }}
        >
          {(message) => (
            <View>{message().fromUser ? <Question message={message()} /> : <Reply message={message()} />}</View>
          )}
        </List>
      )}

      <View class="absolute left-3 right-3 top-3 flex-row items-center gap-2" desktop={{ windowDrag: true }}>
        <GlassGroup class="gap-2 px-4">
          <Icon name="sparkle" size={15} color={accent()} />
          <Text class="text-sm font-semibold text-foreground">速问</Text>
          <Text class="line-clamp-1 max-w-64 text-xs text-muted-foreground">{model()}</Text>
        </GlassGroup>
        <View class="flex-1" />
        <GlassGroup>
          {count() > 0 && (
            <IconButton testID="restart" name="restart" label={`新对话 ${keymap.label("mod+k")}`} onPress={restart} />
          )}
          <IconButton testID="settings" name="settings" label={`设置 ${keymap.label("mod+,")}`} onPress={openSettings} />
          <IconButton testID="close" name="close" label="关闭并清空 Esc" onPress={hideQuickAsk} />
        </GlassGroup>
      </View>

      <View class="absolute bottom-3 left-3 right-3 gap-2">
        {chat().error !== "" && (
          <View {...control} class="flex-row items-center gap-2 px-4 py-2" style={BANNER}>
            <Icon name="warning" size={14} color={ORANGE} />
            <Text class="line-clamp-3 flex-1 select-text text-xs text-foreground">{chat().error}</Text>
            <Button testID="dismiss" accessibilityLabel="关闭提示" onPress={() => Chat.dismissError()}>
              <Icon name="close" size={13} />
            </Button>
          </View>
        )}
        {listening() && (
          <View {...control} class="flex-row items-center gap-2 px-4 py-2" style={BANNER}>
            {voiceStatus()}
          </View>
        )}
        <View
          {...control}
          class="h-12 flex-row items-center gap-2 pl-5 pr-2"
          style={{ borderRadius: 24, glassEffect: "regular", overflow: "hidden" }}
        >
          <Input
            ref={(node) => {
              input = node;
            }}
            testID="question"
            autoFocus
            value={draft()}
            onChange={({ value }) => draft.set(value)}
            submitBehavior="submit"
            onSubmit={send}
            placeholder="按住 ⌥ 说话，或直接输入问题…"
            class="flex-1 text-sm text-foreground"
          />
          <Button
            testID={chat().generating ? "stop" : "send"}
            accessibilityLabel={chat().generating ? "停止生成" : "发送"}
            disabled={!chat().generating && !canSend()}
            onPress={() => (chat().generating ? stop() : send())}
            class="size-8 items-center justify-center rounded-full disabled:opacity-40"
            style={{ backgroundColor: chat().generating ? RED : accent() }}
          >
            <Icon
              name={chat().generating ? "stop" : "send"}
              size={16}
              color={chat().generating ? "#ffffff" : onAccent()}
            />
          </Button>
        </View>
      </View>
    </View>
  );
}

const BANNER = { borderRadius: 18, borderCurve: "continuous", glassEffect: "regular", overflow: "hidden" } as const;

interface QuickAskProps {
  onSettings: () => void;
}

/** Asks the local model, over whatever app is in front. Closing it ends the
 * conversation. */
export function QuickAsk(props: QuickAskProps) {
  return (
    <Window
      id="quick-ask"
      kind="popup"
      title="速问"
      transparent
      // The user looks things up in other windows meanwhile.
      closeOnBlur={false}
      defaultSize={SIZE}
      // Reads `visible` to find the screen in use each time it opens.
      defaultPosition={visible() ? nearTop(SIZE) : "center"}
      open={visible()}
      onOpenChange={({ open }) => !open && hideQuickAsk()}
    >
      <Content {...props} />
    </Window>
  );
}
