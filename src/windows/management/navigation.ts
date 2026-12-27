import { computed, signal } from "nsh";
import type { WindowRef } from "nsh/desktop";
import { type PromptItem, Prompts } from "promptpal-native";

export type SettingsPage = "general" | "shortcuts" | "quickAsk" | "voice";

const prompts = await Prompts.state();

export const visible = signal(false);
/** The page of the settings, or the prompts. */
export const page = signal<SettingsPage | "prompts">("prompts");
export const query = signal("");
const selected = signal("");
/** The prompt just added, whose title the user writes first. */
export const added = signal("");

const all = computed(() => {
  prompts().revision;
  return Prompts.search("");
});
export const matches = computed(() => {
  prompts().revision;
  return query().trim() === "" ? all() : Prompts.search(query());
});
/** The prompt in the editor: the selected one, else the first. */
export const current = computed<PromptItem | undefined>(() => all().find(({ id }) => id === selected()) ?? all()[0]);

let shown: WindowRef | undefined;
export const setWindow = (window: WindowRef) => {
  shown = window;
};

function show(next: SettingsPage | "prompts") {
  page.set(next);
  if (visible()) shown?.focus();
  else visible.set(true);
}

export function openManagement() {
  // The editor keeps its prompt while the list is sorted again.
  select(current()?.id ?? "");
  show("prompts");
}

export function openSettings() {
  show("general");
}

export async function createPrompt() {
  query.set("");
  const id = await Prompts.create();
  added.set(id);
  select(id);
  show("prompts");
}

export function select(id: string) {
  selected.set(id);
}

/** Selects the match before or after the current one. */
export function step(by: 1 | -1) {
  const at = matches().findIndex(({ id }) => id === current()?.id);
  const next = matches()[at < 0 ? 0 : at + by];
  if (next) select(next.id);
}

/** Removes the prompt in the editor and goes on with the one next to it. */
export function removeCurrent() {
  const prompt = current();
  if (!prompt) return;
  const at = matches().findIndex(({ id }) => id === prompt.id);
  const next = matches()[at + 1] ?? matches()[at - 1];
  Prompts.delete(prompt.id);
  select(next?.id ?? "");
}
