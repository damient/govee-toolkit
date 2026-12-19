// The decoder of a HEIC photo for a browser that does not open one. It is libheif (LGPL-3.0), served apart as
// `/heif/libheif.js` and loaded on the first HEIC photo: a user can replace the file.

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

/** True for the bytes of a HEIF file: an `ftyp` box with a HEIC or HEIF brand. */
export async function isHeic(file: Blob): Promise<boolean> {
  const head = new Uint8Array(await file.slice(0, 12).arrayBuffer());
  const text = String.fromCodePoint(...head.subarray(4, 12));
  return text.startsWith("ftyp") && ["heic", "heix", "heim", "heis", "mif1", "msf1"].includes(text.slice(4));
}

/** The first image of the file, turned as the camera held it. Throws when the decoder cannot read it. */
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
