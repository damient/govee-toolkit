import { type Json, isObject } from "./json.ts";

/** The server sends a comment every 15 s. A stream with nothing for this long is dead. */
const SILENCE_MS = 45_000;

function eventOf(line: string): Json | null {
  if (!line.startsWith("data:")) return null;
  try {
    const event: unknown = JSON.parse(line.slice(5));
    return isObject(event) ? event : null;
  } catch {
    return null;
  }
}

/** Each `data:` line of a stream of server-sent events. Throws when the stream goes silent. */
export async function* events(stream: ReadableStream<Uint8Array>, silence = SILENCE_MS): AsyncGenerator<Json> {
  const reader = stream.getReader();
  const decoder = new TextDecoder();
  let rest = "";
  try {
    for (;;) {
      const timer = setTimeout(() => {
        reader.cancel(new Error("the event stream is silent")).catch(() => null);
      }, silence);
      // The events come in order, one read at a time.
      // oxlint-disable-next-line no-await-in-loop
      const { done, value } = await reader.read().finally(() => {
        clearTimeout(timer);
      });
      if (done) return;
      const lines = (rest + decoder.decode(value, { stream: true })).split("\n");
      rest = lines.pop() ?? "";
      for (const line of lines) {
        const event = eventOf(line);
        if (event !== null) yield event;
      }
    }
  } finally {
    reader.cancel().catch(() => null);
  }
}
