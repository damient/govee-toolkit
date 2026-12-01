import { type TrackFiles, importEffect, importTrack } from "../../core/library.ts";
import { ask } from "../../components/modal/modal.ts";
import { faultToast, toast } from "../../components/toast/toast.ts";
import { t } from "../../core/i18n.ts";

const AUDIO = ["mp3", "wav", "flac", "ogg", "m4a"];
const ACCEPT = [...AUDIO, "json", "luau"].map((ext) => `.${ext}`).join(",");

const extension = (file: File): string => file.name.slice(file.name.lastIndexOf(".") + 1).toLowerCase();
const base = (file: File): string => file.name.toLowerCase();

/** The work of a pick: the track, when the files hold one, and the effect modules. */
interface Batch {
  track: TrackFiles | null;
  effects: File[];
  /** A `music.json` came without its audio file. */
  partial: boolean;
}

async function titleOf(file: File | undefined): Promise<string | undefined> {
  if (file === undefined) return undefined;
  try {
    const body: unknown = JSON.parse(await file.text());
    return typeof body === "object" && body !== null && "title" in body && typeof body.title === "string" ? body.title : undefined;
  } catch {
    return undefined;
  }
}

/** Sort the files of a pick. Each `.json` other than `music.json` and `track.json` is a scene. An audio file alone is a track that plays alone. */
async function sort(files: File[]): Promise<Batch> {
  const audio = files.find((file) => AUDIO.includes(extension(file)));
  const music = files.find((file) => base(file) === "music.json");
  const scenes = files.filter((file) => extension(file) === "json" && !["music.json", "track.json"].includes(base(file)));
  const effects = files.filter((file) => extension(file) === "luau");
  if (audio === undefined) return { track: null, effects, partial: music !== undefined };
  const title = await titleOf(files.find((file) => base(file) === "track.json"));
  const named = title === undefined ? {} : { title };
  return { track: { audio, ...(music === undefined ? {} : { music }), scenes, ...named }, effects, partial: false };
}

/** Import the batch. Each part reports in its own toast. Answer `true` when one part went in. */
async function send(batch: Batch): Promise<boolean> {
  let done = false;
  if (batch.partial) toast({ tone: "warning", title: t("library.import.partial") });
  if (batch.track !== null) {
    const name = batch.track.title ?? batch.track.audio.name;
    try {
      await importTrack(batch.track);
      toast({ tone: "success", title: t("library.import.done", { name }) });
      done = true;
    } catch (failure) {
      faultToast(failure, t("library.import.failed", { name }));
    }
  }
  const effects = await Promise.all(
    batch.effects.map(async (file) => {
      try {
        await importEffect(file);
        toast({ tone: "success", title: t("library.import.done", { name: file.name }) });
        return true;
      } catch (failure) {
        faultToast(failure, t("library.import.failed", { name: file.name }));
        return false;
      }
    }),
  );
  if (effects.includes(true)) done = true;
  if (!done && !batch.partial && batch.track === null && batch.effects.length === 0) {
    toast({ tone: "warning", title: t("library.import.nothing") });
  }
  return done;
}

/** Open the file picker. `folder` picks a folder and every file under it. */
function pick(folder: boolean): Promise<File[]> {
  const input = document.createElement("input");
  input.type = "file";
  input.multiple = true;
  if (folder) input.webkitdirectory = true;
  else input.accept = ACCEPT;
  return new Promise((resolve) => {
    input.addEventListener("change", () => {
      resolve([...(input.files ?? [])]);
    });
    input.addEventListener("cancel", () => {
      resolve([]);
    });
    input.click();
  });
}

/** Ask what to import, then import it. `imported` runs when one part went in. */
export async function startImport(imported: () => void): Promise<void> {
  const choice = await ask<"cancel" | "files" | "folder">({
    title: t("library.import.title"),
    body: t("library.import.body"),
    actions: [
      { label: t("modal.cancel"), value: "cancel" },
      { label: t("library.import.folder"), value: "folder" },
      { label: t("library.import.files"), value: "files", primary: true },
    ],
  });
  if (choice === "cancel") return;
  const files = await pick(choice === "folder");
  if (files.length === 0) return;
  if (await send(await sort(files))) imported();
}

/** The "Import" button. */
export function importButton(imported: () => void, primary = true): HTMLButtonElement {
  const button = document.createElement("button");
  button.type = "button";
  button.className = primary ? "button primary xs" : "button xs";
  button.textContent = t("library.import");
  button.addEventListener("click", () => {
    void startImport(imported);
  });
  return button;
}
