import { language } from "./i18n.ts";

type Names = Record<string, string>;

export interface MusicChoice {
  value: number;
  names: Names;
}

/** One control of a transfer effect. A `rgb` value is packed as `0xRRGGBB`. */
export interface MusicParam {
  control: string;
  kind: "int" | "switch" | "choice" | "rgb";
  names: Names;
  /** Empty unless `kind` is `choice`. */
  options: MusicChoice[];
  min: number;
  max: number;
  default: number;
}

export interface FrameControls {
  kind: "frame";
  color: boolean;
  /** The labels of the choice between on the beat and in fades, or `null` without it. */
  soft: { names: Names; options: MusicChoice[] } | null;
}

/** An effect that needs the chunked transfer: a color list and its params. */
export interface TransferControls {
  kind: "transfer";
  colors: { range: [number, number]; default: string[] };
  params: MusicParam[];
}

export interface MusicEffect {
  /** The value that `Change.music.effect` takes. */
  code: number;
  /** The id of the library, or `null` for a model that no table names. */
  effect: string | null;
  /** By language code, or `null` with no `effect`. */
  names: Names | null;
  controls: FrameControls | TransferControls;
}

export interface MusicFeatures {
  /** In the order of the phone controller. Empty when the light lists none. */
  effects: MusicEffect[];
  /** The bounds of `Change.music.sensitivity`, or `null` without the argument. */
  sensitivity: [number, number] | null;
  color: boolean;
}

export interface MusicChange {
  effect: number;
  sensitivity?: number;
  /** `#RRGGBB`, a frame effect only. Missing: the light picks the colors. */
  color?: string;
  /** In fades, a frame effect only. */
  soft?: boolean;
  /** The color list of a transfer effect. Missing: the default list. */
  colors?: string[];
  params?: Record<string, number>;
}

/** A `music_change` of a status, or a `music` of a saved scene. `null` when it does not parse. */
export function readMusicChange(value: unknown): MusicChange | null {
  if (!isRecord(value) || typeof value["effect"] !== "number") return null;
  const music: MusicChange = { effect: value["effect"] };
  const { sensitivity, color, soft, colors, params } = value;
  if (typeof sensitivity === "number") music.sensitivity = sensitivity;
  if (typeof color === "string") music.color = color;
  if (typeof soft === "boolean") music.soft = soft;
  if (Array.isArray(colors) && colors.every((item) => typeof item === "string")) music.colors = colors;
  if (isRecord(params)) {
    music.params = Object.fromEntries(Object.entries(params).filter((pair): pair is [string, number] => typeof pair[1] === "number"));
  }
  return music;
}

const isPair = (value: unknown): value is [number, number] =>
  Array.isArray(value) && value.length === 2 && value.every((item) => typeof item === "number");

function names(value: unknown): Names | null {
  if (typeof value !== "object" || value === null) return null;
  const entries = Object.entries(value).filter((pair): pair is [string, string] => typeof pair[1] === "string");
  return entries.length > 0 ? Object.fromEntries(entries) : null;
}

const PLAIN: FrameControls = { kind: "frame", color: false, soft: null };
const KINDS = ["int", "switch", "choice", "rgb"] as const;

const isRecord = (value: unknown): value is Record<string, unknown> => typeof value === "object" && value !== null;

function choices(value: unknown): MusicChoice[] {
  if (!Array.isArray(value)) return [];
  return value.flatMap((item: unknown) => {
    if (!isRecord(item) || typeof item["value"] !== "number") return [];
    const labels = names(item["names"]);
    return labels === null ? [] : [{ value: item["value"], names: labels }];
  });
}

function readParam(value: unknown): MusicParam | null {
  if (!isRecord(value)) return null;
  const { control, kind, min, max } = value;
  const labels = names(value["names"]);
  const known = KINDS.find((item) => item === kind);
  const start = value["default"];
  if (typeof control !== "string" || known === undefined || labels === null) return null;
  if (typeof min !== "number" || typeof max !== "number" || typeof start !== "number") return null;
  return { control, kind: known, names: labels, options: choices(value["options"]), min, max, default: start };
}

function readTransfer(value: Record<string, unknown>): TransferControls | null {
  const colors = value["colors"];
  if (!isRecord(colors) || !isPair(colors["range"]) || !Array.isArray(colors["default"])) return null;
  const list = colors["default"].filter((item: unknown): item is string => typeof item === "string");
  const params = Array.isArray(value["params"]) ? value["params"] : [];
  return {
    kind: "transfer",
    colors: { range: colors["range"], default: list },
    params: params.flatMap((item: unknown) => readParam(item) ?? []),
  };
}

/** A field that does not read falls back to the frame with nothing. */
function readControls(value: unknown): FrameControls | TransferControls {
  if (!isRecord(value)) return PLAIN;
  if (value["kind"] === "transfer") return readTransfer(value) ?? PLAIN;
  const soft = value["soft"];
  const labels = isRecord(soft) ? names(soft["names"]) : null;
  return {
    kind: "frame",
    color: value["color"] === true,
    soft: isRecord(soft) && labels !== null ? { names: labels, options: choices(soft["options"]) } : null,
  };
}

function readEffect(value: unknown): MusicEffect | null {
  if (typeof value !== "object" || value === null || !("code" in value) || typeof value.code !== "number") return null;
  const id = "effect" in value && typeof value.effect === "string" ? value.effect : null;
  return {
    code: value.code,
    effect: id,
    names: "names" in value ? names(value.names) : null,
    controls: readControls("controls" in value ? value.controls : null),
  };
}

/** `null` without a `music` entry, or when the light lists no effect. */
export function musicFeatures(value: unknown): MusicFeatures | null {
  if (typeof value !== "object" || value === null) return null;
  const list = "effects" in value && Array.isArray(value.effects) ? value.effects : [];
  const effects = list.flatMap((item: unknown) => readEffect(item) ?? []);
  if (effects.length === 0) return null;
  return {
    effects,
    sensitivity: "sensitivity" in value && isPair(value.sensitivity) ? value.sensitivity : null,
    color: "color" in value && value.color === true,
  };
}

/** The name in the language of the page, else in English. */
export function localName(labels: Names): string {
  return labels[language()] ?? labels["en"] ?? "";
}

/** `null` for an effect with no name. */
export function effectName(effect: MusicEffect): string | null {
  return effect.names === null ? null : localName(effect.names);
}
