// Stands in for the Rust crate, so that UI tests touch neither the user's
// data nor the system, and need not compile it.
import { signal } from "nsh";
import type {
  ChatMessage,
  ChatRequest,
  ChatState,
  PromptItem,
  QuickAskSettings,
  SettingsState,
  ShortcutAction,
  VoicePermissions,
  VoiceSettings,
  VoiceState,
  VoiceTimes,
} from "../../.nsh/types/promptpal-native";

const item = (id: string, title: string, content: string, pinned = false): PromptItem => ({
  id,
  title: title || "未命名 Prompt",
  writtenTitle: title,
  content,
  preview: content.replaceAll("\n", " "),
  pinned,
  uses: 0,
});

let items = [
  item("a", "Plan Mode", "先出方案\n再写代码", true),
  item("b", "Code Review", "检查边界条件"),
  item("c", "Debug Root Cause", "定位根因"),
  ...["四", "五", "六"].map((name) => item(name, `第${name}条`, `内容${name}`)),
];

export const promptsState = signal({ total: items.length, revision: 1, error: "" });
export const settingsState = signal<SettingsState>({
  pickerShortcut: "alt+space",
  quickAskShortcut: "alt+a",
  quickAsk: { baseUrl: "http://127.0.0.1:8000", apiKey: "", model: "qwen", systemPrompt: "简洁" },
  voice: {
    enabled: true,
    baseUrl: "http://127.0.0.1:8000",
    apiKey: "",
    model: "asr",
    language: "",
    holdDelayMs: 250,
    restoreClipboard: true,
    pauseMedia: true,
    polish: "light",
    polishModel: "",
    vocabulary: "",
    readScreen: false,
  },
  error: "",
});
export const voiceState = signal<VoiceState>({ phase: "idle", message: "", deliversHere: false });
export const uses: string[] = [];

export function setItems(next: PromptItem[]) {
  items = next;
  promptsState.set({ total: next.length, revision: promptsState().revision + 1, error: "" });
}

export const Prompts = {
  state: async () => promptsState,
  search: (query: string) => items.filter(({ title, content }) => (title + content).toLowerCase().includes(query.trim().toLowerCase())),
  async create() {
    setItems([item("new", "", ""), ...items]);
    return "new";
  },
  edit(id: string, title: string, content: string) {
    setItems(items.map((old) => (old.id === id ? { ...item(id, title, content, old.pinned) } : old)));
  },
  delete: (id: string) => setItems(items.filter((old) => old.id !== id)),
  togglePin: (id: string) => setItems(items.map((old) => (old.id === id ? { ...old, pinned: !old.pinned } : old))),
  recordUse(id: string) {
    uses.push(id);
  },
  file: () => "/tmp/prompts.json",
  revealFile() {},
  flush() {},
};

const DEFAULTS: Record<ShortcutAction, string> = { picker: "alt+space", quickAsk: "alt+a" };

export const Settings = {
  state: async () => settingsState,
  shortcutProblem: (action: ShortcutAction, shortcut: string) =>
    action === "picker" && shortcut === settingsState().quickAskShortcut ? "这个快捷键已经用于速问" : "",
  defaultShortcut: (action: ShortcutAction) => DEFAULTS[action],
  setShortcut(action: ShortcutAction, shortcut: string) {
    const key = action === "picker" ? "pickerShortcut" : "quickAskShortcut";
    settingsState.set({ ...settingsState(), [key]: shortcut });
  },
  setQuickAsk: (quickAsk: QuickAskSettings) => settingsState.set({ ...settingsState(), quickAsk }),
  setVoice: (voice: VoiceSettings) => settingsState.set({ ...settingsState(), voice }),
};

const permissions = signal<VoicePermissions>({ listening: true, active: true, pasting: false, screen: false, microphone: "notAsked" });
export const times = signal<VoiceTimes>({ transcribing: 0, polishing: 0 });
const level = signal({ level: 0 });
export const delivered = signal({ count: 0, text: "" });
export const deliversHere = signal(false);

export const Voice = {
  start() {},
  stop() {},
  state: async () => voiceState,
  level: async () => level,
  times: async () => times,
  delivered: async () => delivered,
  permissions: async () => permissions,
  deliverHere: (here: boolean) => deliversHere.set(here),
  shortcutPressed() {},
  refreshPermissions() {},
  requestListening() {},
  requestPasting() {},
  requestScreen: () => permissions.set({ ...permissions(), screen: true }),
  requestMicrophone() {},
};

// The messages as `promptpal-core` keeps them, with the pieces of the
// response as they are for the text.
const chatState = signal<ChatState>({ messages: [], generating: false, error: "" });
let lastId = 0;
const message = (fromUser: boolean, content: string): ChatMessage => ({
  id: ++lastId,
  fromUser,
  content,
  reasoning: "",
  streaming: !fromUser,
});
const awaits = (reply: number) => chatState().generating && chatState().messages.at(-1)?.id === reply;
const finish = (error = "") => {
  const messages = chatState()
    .messages.filter(({ streaming, content }) => !streaming || content !== "")
    .map((old) => ({ ...old, streaming: false }));
  chatState.set({ messages, generating: false, error });
};

export const Chat = {
  state: async () => chatState,
  async ask(question: string): Promise<ChatRequest | null> {
    finish();
    const reply = message(false, "");
    chatState.set({ messages: [...chatState().messages, message(true, question.trim()), reply], generating: true, error: "" });
    return { reply: reply.id, url: "http://model/chat", headers: [{ name: "Authorization", value: "Bearer key" }], body: question };
  },
  async receive(reply: number, text: string) {
    if (!awaits(reply)) return false;
    const messages = chatState().messages.map((old) => (old.id === reply ? { ...old, content: old.content + text } : old));
    chatState.set({ ...chatState(), messages });
    return true;
  },
  end: (reply: number) => awaits(reply) && finish(),
  refuse: (reply: number, status: number, body: string) => awaits(reply) && finish(`HTTP ${status}：${body}`),
  lose: (reply: number, why: string) => awaits(reply) && finish(`无法连接：${why}`),
  stop: () => finish(),
  reset: () => chatState.set({ messages: [], generating: false, error: "" }),
  dismissError: () => chatState.set({ ...chatState(), error: "" }),
};

export const Screen = { pointer: () => ({ x: 10, y: 10 }) };
