import { Chat, type ChatRequest } from "promptpal-native";

/** How long the server may say nothing. A long reply takes longer than this,
 * but keeps coming. */
const SILENCE = 120_000;

let running: AbortController | undefined;

/** Asks the model; `Chat.state` follows the reply. */
export async function ask(question: string) {
  // Asked first: the reply before it is stopped, so that its request failing
  // is no error.
  const asked = Chat.ask(question);
  running?.abort();
  const request = await asked;
  if (!request) return;
  const connection = new AbortController();
  running = connection;
  let silence: ReturnType<typeof setTimeout> | undefined;
  const heard = () => {
    clearTimeout(silence);
    silence = setTimeout(() => {
      Chat.lose(request.reply, "等待超时");
      connection.abort();
    }, SILENCE);
  };
  heard();
  try {
    await receive(request, connection.signal, heard);
  } catch (error) {
    // Ignored once the reply was stopped.
    Chat.lose(request.reply, error instanceof Error ? error.message : String(error));
  } finally {
    clearTimeout(silence);
    connection.abort();
  }
}

/** Stops the reply that still comes and keeps what came of it. */
export function stop() {
  Chat.stop();
  running?.abort();
}

/** Starts a new conversation. */
export function reset() {
  Chat.reset();
  running?.abort();
}

async function receive({ reply, url, headers, body }: ChatRequest, signal: AbortSignal, heard: () => void) {
  const response = await fetch(url, {
    method: "POST",
    headers: Object.fromEntries(headers.map(({ name, value }) => [name, value])),
    body,
    signal,
  });
  if (!response.ok) {
    Chat.refuse(reply, response.status, await response.text());
    return;
  }
  const pieces = response.body?.pipeThrough(new TextDecoderStream()).getReader();
  for (;;) {
    const piece = await pieces?.read();
    if (!piece || piece.done) break;
    heard();
    if (!(await Chat.receive(reply, piece.value))) return;
  }
  Chat.end(reply);
}
