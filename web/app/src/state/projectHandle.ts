/**
 * The project's own file where the browser lets a page write it (File System Access API), for
 * `Plater::save_project` (Plater.cpp:16360-16430). See docs/architecture/web-save-in-place.md.
 */
const DIALOG = { id: "project", types: [{ description: "3MF files", accept: { "model/3mf": [".3mf"] } }] };
const handles = new WeakMap<File, FileSystemFileHandle>();
export const writesFiles = () => window.showSaveFilePicker !== undefined;
export const projectHandleOf = (file: File) => handles.get(file) ?? null;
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
  handles.set(file, handle);
  return file;
}
export const pickSaveFile = (suggestedName: string) => answer(window.showSaveFilePicker!({ ...DIALOG, suggestedName }));
export async function writeProjectFile(handle: FileSystemFileHandle, bytes: Uint8Array<ArrayBuffer>) {
  const stream = await handle.createWritable();
  await stream.write(bytes);
  await stream.close();
}
