// A photo shows as a JPEG of 1600 px on its long side, turned as the camera held it. It stays in the browser: the server
// gets its size alone. A HEIC photo that the browser does not open goes through `heic.ts`.

import { Failure } from "../../../../core/http.ts";
import { focal35 } from "./exif.ts";
import { decodeHeic, isHeic } from "./heic.ts";
import { element } from "../../../../core/dom.ts";
import { t } from "../../../../core/i18n.ts";
import { loading } from "../../../../components/loading/loading.ts";

const LONG_SIDE = 1600;
const QUALITY = 0.9;

export interface Photo {
  jpeg: Blob;
  /** An object URL of `jpeg`: revoke it with `drop`. */
  url: string;
  width: number;
  height: number;
  /** The 35 mm equivalent focal length from the EXIF block, or `null`. */
  focal: number | null;
}

/** Throws a `Failure` with the code `trace_photo_read` when the browser cannot decode the file. */
export async function readPhoto(file: File): Promise<Photo> {
  const focal = focal35(file).catch(() => null);
  const bitmap = await decode(file);
  const k = Math.min(1, LONG_SIDE / Math.max(bitmap.width, bitmap.height));
  const [width, height] = [Math.round(bitmap.width * k), Math.round(bitmap.height * k)];
  const canvas = document.createElement("canvas");
  Object.assign(canvas, { width, height });
  canvas.getContext("2d")?.drawImage(bitmap, 0, 0, width, height);
  bitmap.close();
  const jpeg = await new Promise<Blob | null>((resolve) => {
    canvas.toBlob(resolve, "image/jpeg", QUALITY);
  });
  if (!jpeg) throw new Failure("refused", `${file.name}: no JPEG`, "trace_photo_read");
  return { jpeg, url: URL.createObjectURL(jpeg), width, height, focal: await focal };
}

async function decode(file: File): Promise<ImageBitmap> {
  try {
    return await createImageBitmap(file, { imageOrientation: "from-image" });
  } catch (error) {
    let fault: unknown = error;
    try {
      if (await isHeic(file)) return await decodeHeic(file);
    } catch (heic) {
      fault = heic;
    }
    throw new Failure("refused", `${file.name}: ${fault instanceof Error ? fault.message : String(fault)}`, "trace_photo_read");
  }
}

export function drop(photo: Photo | null): void {
  if (photo) URL.revokeObjectURL(photo.url);
}

/** A drop zone with a button that opens the file picker. `pick` opens the picker from another button. `busy` shows the wait while a photo is read. */
export function uploader(read: (file: File) => void): { node: HTMLElement; pick: () => void; busy: (on: boolean) => void } {
  const input = element("input", "");
  Object.assign(input, { type: "file", accept: "image/*,.heic,.heif", hidden: true });
  input.addEventListener("change", () => {
    const file = input.files?.[0];
    input.value = "";
    if (file) read(file);
  });
  const pick = (): void => {
    input.click();
  };
  const button = element("button", "button primary", t("stage.trace.upload"));
  button.type = "button";
  button.autofocus = true;
  button.addEventListener("click", pick);
  const node = element("div", "trace-drop");
  node.addEventListener("dragover", (event) => {
    event.preventDefault();
    node.classList.add("over");
  });
  node.addEventListener("dragleave", () => {
    node.classList.remove("over");
  });
  node.addEventListener("drop", (event) => {
    event.preventDefault();
    node.classList.remove("over");
    const file = event.dataTransfer?.files[0];
    if (file) read(file);
  });
  const idle = [button, element("span", "trace-drop-hint", t("stage.trace.drop")), input];
  node.append(...idle);
  const busy = (on: boolean): void => {
    node.replaceChildren(...(on ? [loading({ text: t("stage.trace.reading") }), input] : idle));
  };
  return { node, pick, busy };
}
