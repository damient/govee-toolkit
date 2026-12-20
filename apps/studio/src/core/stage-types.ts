/** Metres. `x` along the width, `y` along the depth, `z` up. */
export type Vec3 = [number, number, number];

export type BlockKind = "screen" | "shelf" | "chair" | "sofa" | "tree" | "camera";

/** The shape of a plain block inside its `size`. Absent: a box. */
export type BlockShape = "cylinder" | "sphere";

/** The shape of the crown of a `tree` inside its box. A cone points up. */
export type Foliage = "round" | "cone" | "cylinder" | "box";

/** What covers the crown of a `tree`. */
export type Leaf = "broad" | "needle";

export interface Block {
  id: string;
  label: string;
  color: string;
  /** The corner nearest to the origin. */
  position: Vec3;
  size: Vec3;
  /** `screen`: the screen that DreamView maps. A room holds one at most. Absent: a plain block. */
  kind?: BlockKind;
  /** The direction of the front, on the floor, or the aim of a `camera`. Absent: the block faces the middle of the room. */
  facing?: Vec3;
  /** The shelf count of a `shelf`, 1 to 20. Absent: 4. */
  levels?: number;
  /** A `tree` with leaves. Absent: `true`. */
  leaves?: boolean;
  /** The shape of the crown of a `tree`. Absent: `round`. */
  foliage?: Exclude<Foliage, "round">;
  /** What covers the crown of a `tree`. Absent: `broad` leaves. */
  leaf?: "needle";
  /** The shape of a plain block. Absent: a box. */
  shape?: BlockShape;
  /** The wall thickness of a hollow `cylinder`, in metres, below half of its thinner side. Absent: a full cylinder. */
  wall?: number;
  /** The trunk height of a `tree` under its crown, in metres, 0 to the height of `size`. Absent: 35 % of that height. */
  trunk?: number;
  /** The vertical field of view of a `camera`, in degrees, 10 to 150. Absent: 60. */
  fov?: number;
  /** A `camera` with an upright 9:16 frame. Absent: 16:9. */
  portrait?: true;
}

/** The lens of a camera block for one scene. */
export interface Lens {
  /** Degrees, 10 to 150. */
  fov: number;
  portrait?: true;
}

/** A lamp carries `up` and `facing`. A strip carries `path`, 25 cm between joints, joint 0 is segment 1. */
export interface Placed {
  device: string;
  position?: Vec3;
  up?: Vec3;
  facing?: Vec3;
  path?: Vec3[];
  /** A chain of lights: the front of each light, one per joint of `path`. */
  facings?: Vec3[];
  /** A `path` traced from photos: any spacing and any direction, off the 25 cm grid. */
  free?: true;
  /** The place of each joint of a free `path` along the light: 0 at the first LED, 1 at the last one, in order. */
  along?: number[];
}

export type Floor = "flat" | "gravel" | "grass";

export interface Stage {
  room: string;
  size: Vec3;
  /** An outdoor area: the views draw the ground and no walls. */
  outdoor?: boolean;
  /** The look of the floor. Without it, the floor is flat. */
  floor?: Floor;
  objects: Block[];
  lights: Placed[];
}

export interface Pixel {
  pos: Vec3;
  kind: string;
  light: string;
  /** The ring of a lamp that holds the pixel: the pixels of one ring circle the axis of the lamp. */
  ring?: number;
}

/** `stream`: layers of effects. `cues`: native commands at a time. The mode of a scene is fixed at its creation. */
export type SceneMode = "stream" | "cues";

export interface SceneRef {
  id: string;
  name: string;
  room: string;
  mode: SceneMode;
  favorite: boolean;
  /** When the player last loaded the scene, in milliseconds since the Unix epoch, or `null`. */
  played: number | null;
  /** Why the server cannot read the file, or `null`. `room` is empty then. */
  error: string | null;
}

/** A scene with no track: it plays in silence for `duration` seconds. */
export interface FreeSceneRef extends SceneRef {
  duration: number;
}

export interface Track {
  id: string;
  title: string;
  /** Seconds. */
  duration: number;
  scenes: SceneRef[];
  /** Why the server cannot read the track, or `null`. */
  error: string | null;
}

export interface Param {
  key: string;
  type: string;
  default: unknown;
  min?: number;
  max?: number;
  step?: number;
  options?: string[];
  /** `null` is the unset value. */
  optional?: boolean;
}

export interface Effect {
  id: string;
  name: string;
  params: Param[];
}

/** An imported `.luau` script and the effects of its manifest. */
export interface Module {
  id: string;
  name: string;
  version: string;
  effects: Effect[];
  /** Why the server cannot read the module, or `null`. */
  error: string | null;
}

export interface Library {
  tracks: Track[];
  scenes: FreeSceneRef[];
  effects: Module[];
}

/** A layer of a scene. The keys that Studio does not edit stay as they are. */
export interface Layer {
  [key: string]: unknown;
  id: string;
  row: string;
  effect: string;
  from?: number;
  to?: number;
  fade?: number | [number, number];
  opacity?: number;
  blend?: string;
  sharp?: boolean;
  params?: Record<string, unknown>;
}

/** The values of a cue: the keys of `POST /api/apply`, without `ids` and `music`. One Look key at most. */
export interface CueSet {
  power?: boolean;
  brightness?: number;
  color?: string;
  /** Kelvin. */
  color_temp?: number;
  segment?: { zones: number[]; color: string } | { colors: string[] };
  gradient?: boolean;
  /** A name or a code, as text, of the scenes of the model. */
  scene?: string;
  hue?: number;
  draw?: string[];
}

/** A cue of a `cues` scene. The keys that Studio does not edit stay as they are. */
export interface Cue {
  [key: string]: unknown;
  id: string;
  row: string;
  /** Seconds. */
  at: number;
  /** Device IDs. Missing: every light of the room. */
  only?: string[];
  label?: string;
  set: CueSet;
}

export interface Row {
  id: string;
  label: string;
}

export interface Scene {
  [key: string]: unknown;
  name: string;
  room: string;
  /** Seconds. A scene with no track gives it, a scene of a track does not. */
  duration?: number;
  /** Missing: `stream`. */
  mode?: SceneMode;
  rows?: Row[];
  /** Empty in a `cues` scene. */
  layers: Layer[];
  cues?: Cue[];
  /** By camera block id. It replaces the lens of the room for this scene. */
  lenses?: Record<string, Lens>;
}

export interface Section {
  start: number;
  end: number;
  label: string;
}

export interface Music {
  duration: number;
  fps: number;
  beats: number[];
  sections: Section[];
  /** The band names of `series`. */
  bands: string[];
  /** The event kinds of `events`. */
  events: string[];
  /** 0 to 255, one value per frame. */
  rms: number[];
}

export interface Fixture {
  id: string;
  name: string | null;
  sku: string | null;
  family: string | null;
  /** The product category of a listed model, for example `LED Bulbs`. `null` for a device file. */
  category: string | null;
  /** `geometry.length_m` of its device file or of its listing row: a strip needs it to draw its chain. */
  length: number | null;
  /** `geometry.units` and `geometry.spacing_m`: separate lights on one cable, at most `spacing` metres apart. */
  chain: { units: number; spacing: number } | null;
}
