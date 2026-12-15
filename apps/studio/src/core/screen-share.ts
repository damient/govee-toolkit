// `docs/dreamview.md`, "Browser screen".

import { Failure, socketUrl } from "./http.ts";
import { fieldsOf } from "./read.ts";
import { server } from "./prefs.ts";

export const BROWSER = "browser";

/** Capture needs https or the computer of the server. A phone browser cannot capture. */
/** The desktop app captures its screen itself. A browser shares its screen in the web version only. */
export function browserScreen(): boolean {
  const facts = server();
  return facts === undefined || facts.desktop === null || !facts.local;
}

export const canShare = (): boolean =>
  window.isSecureContext && typeof (navigator.mediaDevices as MediaDevices | undefined)?.getDisplayMedia === "function";

const OPEN_MS = 5000;
const RETRY_MS = 1000;
/** The server closes a replaced link or a link that breaks the protocol with this code. */
const POLICY = 1008;
/** Above this backlog, skip the frame: a slow link drops frames, not the newest one. */
const BACKLOG = 512 * 1024;
const MAX_SIDE = 512;

// A hidden tab runs its timers once a second at most. A timer in a worker keeps its rate.
const TICKER = "let t=0;onmessage=(e)=>{clearInterval(t);if(e.data>0)t=setInterval(()=>postMessage(0),e.data)}";

class Share {
  private socket: WebSocket | null = null;
  private width: number | null = null;
  private closed = false;
  private frame = new Uint8Array(0);
  private readonly video = document.createElement("video");
  private readonly canvas = document.createElement("canvas");
  private readonly context = this.canvas.getContext("2d", { willReadFrequently: true });
  private readonly ticker: Worker;
  private readonly stream: MediaStream;
  private readonly ended: () => void;

  constructor(stream: MediaStream, ended: () => void) {
    this.stream = stream;
    this.ended = ended;
    const script = URL.createObjectURL(new Blob([TICKER], { type: "text/javascript" }));
    this.ticker = new Worker(script);
    URL.revokeObjectURL(script);
    this.ticker.addEventListener("message", () => {
      this.send();
    });
    this.video.muted = true;
    this.video.playsInline = true;
    this.video.srcObject = stream;
    void this.video.play();
    for (const track of stream.getVideoTracks()) {
      track.addEventListener("ended", () => {
        this.end();
      });
    }
  }

  /** The server takes the frames only after its first message. */
  open(): Promise<void> {
    return new Promise((resolve, reject) => {
      const socket = new WebSocket(socketUrl("/api/dreamview/screen"));
      socket.binaryType = "arraybuffer";
      this.socket = socket;
      const late = setTimeout(() => {
        reject(new Failure("offline"));
        socket.close();
      }, OPEN_MS);
      socket.addEventListener("message", (message: MessageEvent<unknown>) => {
        clearTimeout(late);
        resolve();
        if (typeof message.data === "string") this.asked(message.data);
      });
      socket.addEventListener("close", (event) => {
        clearTimeout(late);
        reject(new Failure("refused", event.reason));
        this.dropped(event);
      });
    });
  }

  close(): void {
    this.closed = true;
    this.ticker.terminate();
    this.socket?.close();
    for (const track of this.stream.getTracks()) track.stop();
    this.video.srcObject = null;
  }

  private end(): void {
    if (this.closed) return;
    this.close();
    this.ended();
  }

  /** A dropped link opens again. A link that the server refuses ends the share. */
  private dropped(event: CloseEvent): void {
    if (this.closed) return;
    this.width = null;
    if (event.code === POLICY) {
      this.end();
      return;
    }
    setTimeout(() => {
      if (!this.closed) this.open().catch(() => null);
    }, RETRY_MS);
  }

  private asked(data: string): void {
    let body: unknown;
    try {
      body = JSON.parse(data);
    } catch {
      return;
    }
    const field = fieldsOf(body);
    if (field === null) return;
    const width = field("width");
    const fps = field("fps");
    this.width = typeof width === "number" ? Math.min(width, MAX_SIDE) : null;
    const rate = typeof fps === "number" && fps > 0 && this.width !== null ? 1000 / fps : 0;
    // A worker takes no target origin: the second argument is the list of transferred objects.
    this.ticker.postMessage(rate, []);
  }

  private send(): void {
    const { socket, width, video, context } = this;
    if (width === null || socket?.readyState !== WebSocket.OPEN || context === null) return;
    if (socket.bufferedAmount > BACKLOG || video.videoWidth === 0) return;
    const height = Math.max(1, Math.min(MAX_SIDE, Math.round((width * video.videoHeight) / video.videoWidth)));
    // A new size clears the canvas and its context.
    if (this.canvas.width !== width || this.canvas.height !== height) {
      this.canvas.width = width;
      this.canvas.height = height;
      this.frame = new Uint8Array(4 + width * height * 3);
      const head = new DataView(this.frame.buffer);
      head.setUint16(0, width, true);
      head.setUint16(2, height, true);
    }
    const { frame } = this;
    context.drawImage(video, 0, 0, width, height);
    const rgba = context.getImageData(0, 0, width, height).data;
    for (let from = 0, to = 4; from < rgba.length; from += 4, to += 3) {
      frame[to] = rgba[from] ?? 0;
      frame[to + 1] = rgba[from + 1] ?? 0;
      frame[to + 2] = rgba[from + 2] ?? 0;
    }
    socket.send(frame);
  }
}

let share: Share | null = null;

/** `false` when the user closes the picker. Call it from a click: the browser shows the picker only then. */
export async function shareScreen(ended: () => void): Promise<boolean> {
  if (share !== null) return true;
  let stream: MediaStream;
  try {
    stream = await navigator.mediaDevices.getDisplayMedia({ video: true, audio: false });
  } catch (error) {
    if (error instanceof DOMException && error.name === "NotAllowedError") return false;
    throw error;
  }
  const next = new Share(stream, () => {
    share = null;
    ended();
  });
  try {
    await next.open();
  } catch (error) {
    next.close();
    throw error;
  }
  share = next;
  return true;
}

export function stopShare(): void {
  share?.close();
  share = null;
}
