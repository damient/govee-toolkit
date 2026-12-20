// libheif (LGPL-3.0) loads from `/heif/libheif.js` on the first HEIC photo. Do not bundle it: a user must be able to replace the file.

const DECODER = "/heif/libheif.js";

interface HeifImage {
  get_width: () => number;
  get_height: () => number;
  display: (target: ImageData, done: (result: ImageData | null) => void) => void;
}

interface Heif {
  HeifDecoder: new () => { decode: (bytes: Uint8Array) => HeifImage[] };
}

const isObject = (v: unknown): v is Record<string, unknown> => typeof v === "object" && v !== null;

function isHeif(v: unknown): v is Heif {
  return isObject(v) && typeof v.HeifDecoder === "function";
}

function isFactory(v: unknown): v is () => unknown {
  return typeof v === "function";
}

let loaded: Promise<Heif> | null = null;

async function load(): Promise<Heif> {
  const module: unknown = await import(DECODER);
  const factory = isObject(module) ? module.default : undefined;
  const lib = isFactory(factory) ? factory() : undefined;
  if (!isHeif(lib)) throw new Error("no HEIC decoder");
  return lib;
}

export async function isHeic(file: Blob): Promise<boolean> {
  const head = new Uint8Array(await file.slice(0, 12).arrayBuffer());
  const text = String.fromCodePoint(...head.subarray(4, 12));
  return text.startsWith("ftyp") && ["heic", "heix", "heim", "heis", "mif1", "msf1"].includes(text.slice(4));
}

/** Throws when the decoder cannot read the file. */
export async function decodeHeic(file: Blob): Promise<ImageBitmap> {
  loaded ??= load();
  const lib = await loaded;
  const image = new lib.HeifDecoder().decode(new Uint8Array(await file.arrayBuffer()))[0];
  if (!image) throw new Error("no image in the file");
  const [width, height] = [image.get_width(), image.get_height()];
  const pixels = await new Promise<ImageData | null>((resolve) => {
    image.display(new ImageData(width, height), resolve);
  });
  if (!pixels) throw new Error("the image does not decode");
  return createImageBitmap(pixels);
}
