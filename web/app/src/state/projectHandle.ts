/**
 * The project's own file where the browser lets a page write it (File System Access API), for
 * `Plater::save_project` (Plater.cpp:16360-16430). See docs/architecture/web-save-in-place.md.
 */
const DIALOG = { id: "project", types: [{ description: "3MF files", accept: { "model/3mf": [".3mf"] } }] };
const handles = new WeakMap<File, FileSystemFileHandle>();
/** Whether the browser has open and save dialogs for files the page can write. */
export const writesFiles = () => window.showSaveFilePicker !== undefined;
/** The file on disk `file` was picked from. */
export const projectHandleOf = (file: File) => handles.get(file) ?? null;
/** Remembers the writable handle a dropped or picked file came from. */
export const rememberHandle = (file: File, handle: FileSystemFileHandle) => handles.set(file, handle);
/** Nothing when the user closed the browser's dialog. */
async function answer<T>(dialog: Promise<T>) {
  try {
    return await dialog;
  } catch (error) {
    if ((error as DOMException).name !== "AbortError") throw error;
  }
}

export async function pickProjectFile() {
  const [handle] = (await answer(window.showOpenFilePicker!(DIALOG))) ?? [];
  if (!handle) return;
  const file = await handle.getFile();
  rememberHandle(file, handle);
  return file;
}

export const pickSaveFile = (suggestedName: string) => answer(window.showSaveFilePicker!({ ...DIALOG, suggestedName }));

/** The browser replaces the file when the stream closes: a failed write leaves it as it was. */
export async function writeProjectFile(handle: FileSystemFileHandle, bytes: Uint8Array<ArrayBuffer>) {
  const stream = await handle.createWritable();
  await stream.write(bytes);
  await stream.close();
}

/** The file `handle` stands for, as it is on disk now; nothing when the user refuses to let the page read it. */
export async function readHandle(handle: FileSystemFileHandle) {
  if ((await handle.requestPermission({ mode: "read" })) !== "granted") return;
  const file = await handle.getFile();
  rememberHandle(file, handle);
  return file;
}
