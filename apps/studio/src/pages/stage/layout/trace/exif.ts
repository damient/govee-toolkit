// `FocalLengthIn35mmFilm` (tag 0xA405) of the EXIF block of a JPEG or a HEIC photo. A phone writes it for each lens.

/** The APP1 segment comes first in a JPEG of a phone: the head of the file holds it. */
const HEAD = 256 * 1024;
const EXIF_IFD = 0x8769;
const FOCAL_35 = 0xa405;

/** The value of `tag` in the IFD at `at`, as a SHORT or a LONG, or `null`. */
function entry(view: DataView, tiff: number, at: number, tag: number, le: boolean): number | null {
  if (tiff + at + 2 > view.byteLength) return null;
  const n = view.getUint16(tiff + at, le);
  for (let i = 0; i < n; i += 1) {
    const e = tiff + at + 2 + i * 12;
    if (e + 12 > view.byteLength) return null;
    if (view.getUint16(e, le) !== tag) continue;
    const type = view.getUint16(e + 2, le);
    if (type === 3) return view.getUint16(e + 8, le);
    if (type === 4) return view.getUint32(e + 8, le);
    return null;
  }
  return null;
}

/** The focal length in the TIFF block at `tiff`. */
function fromTiff(view: DataView, tiff: number): number | null {
  if (tiff + 8 > view.byteLength) return null;
  const le = view.getUint16(tiff) === 0x4949;
  const ifd0 = view.getUint32(tiff + 4, le);
  const exif = entry(view, tiff, ifd0, EXIF_IFD, le);
  const mm = exif === null ? null : entry(view, tiff, exif, FOCAL_35, le);
  return mm !== null && mm > 0 ? mm : null;
}

/** A HEIC photo keeps "Exif\0\0" and a TIFF header in an item of its own, in the head of a phone photo. */
function heicFocal(view: DataView): number | null {
  for (let at = 0; at + 10 <= view.byteLength; at += 1) {
    if (view.getUint32(at) !== 0x45786966 || view.getUint16(at + 4) !== 0) continue;
    const order = view.getUint32(at + 6);
    if (order === 0x4d4d002a || order === 0x49492a00) return fromTiff(view, at + 6);
  }
  return null;
}

/** The 35 mm equivalent focal length in mm, or `null` for a file that does not give it. */
export async function focal35(file: Blob): Promise<number | null> {
  const view = new DataView(await file.slice(0, HEAD).arrayBuffer());
  if (view.byteLength < 4) return null;
  if (view.getUint16(0) !== 0xffd8) return heicFocal(view);
  let at = 2;
  while (at + 4 <= view.byteLength && view.getUint8(at) === 0xff) {
    const marker = view.getUint8(at + 1);
    const length = view.getUint16(at + 2);
    // "Exif\0\0", then the TIFF header.
    if (marker === 0xe1 && at + 10 <= view.byteLength && view.getUint32(at + 4) === 0x45786966) return fromTiff(view, at + 10);
    if (marker === 0xda) return null;
    at += 2 + length;
  }
  return null;
}
