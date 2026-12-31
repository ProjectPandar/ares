/**
 * Content-addressed bed texture/model files (`bed_custom_texture`, `bed_custom_model`).
 * The browser has no absolute paths, so an option value is `<sha256[0..16]>/<File.name>`,
 * keeping files with the same name in different folders apart as the original paths do.
 * The bytes live in their own IndexedDB database; W44 reuses these functions for
 * Create Printer and preset bundles.
 */
import type { ParsedPresetBundle } from "@ares-slicer/wasm";

const DB = "ares-bed-files";
const FILES = "files";

function openDb(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const request = indexedDB.open(DB, 1);
    request.onupgradeneeded = () => request.result.createObjectStore(FILES);
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error!);
  });
}

function done(transaction: IDBTransaction): Promise<void> {
  return new Promise((resolve, reject) => {
    transaction.oncomplete = () => resolve();
    transaction.onerror = () => reject(transaction.error ?? new Error("Transaction aborted"));
    transaction.onabort = () => reject(transaction.error ?? new Error("Transaction aborted"));
  });
}

export type BedFileData = { value: string; bytes: Uint8Array };

/** The option value and bytes for a file, without storing anything. */
export async function bedFileData(file: File): Promise<BedFileData> {
  const bytes = new Uint8Array(await file.arrayBuffer());
  const digest = new Uint8Array(await crypto.subtle.digest("SHA-256", bytes));
  const hash = Array.from(digest.slice(0, 8), (byte) => byte.toString(16).padStart(2, "0")).join("");
  return { value: `${hash}/${file.name}`, bytes };
}

/** Stores bytes under an option value; never deletes earlier files. */
export async function putBedFile(value: string, bytes: Uint8Array): Promise<void> {
  const db = await openDb();
  try {
    const transaction = db.transaction(FILES, "readwrite");
    transaction.objectStore(FILES).put(bytes, value);
    await done(transaction);
  } finally {
    db.close();
  }
}

/** Stores the file's bytes under the value returned; never deletes earlier files. */
export async function saveBedFile(file: File): Promise<string> {
  const { value, bytes } = await bedFileData(file);
  await putBedFile(value, bytes);
  return value;
}

/** The stored bytes of an option value, or undefined when this browser has never seen it. */
export async function loadBedFile(value: string): Promise<Uint8Array | undefined> {
  if (!value) return undefined;
  const db = await openDb();
  try {
    const transaction = db.transaction(FILES, "readonly");
    const request = transaction.objectStore(FILES).get(value);
    await done(transaction);
    return request.result instanceof Uint8Array ? request.result : undefined;
  } finally {
    db.close();
  }
}

/** Whether bytes are stored for an option value, without reading them. */
export async function bedFileExists(value: string): Promise<boolean> {
  if (!value) return false;
  const db = await openDb();
  try {
    const transaction = db.transaction(FILES, "readonly");
    const request = transaction.objectStore(FILES).count(value);
    await done(transaction);
    return request.result > 0;
  } finally {
    db.close();
  }
}

/** Stores the validated bed assets of an imported printer bundle in the bed-file store. */
export async function storeImportedBedFiles(parsed: ParsedPresetBundle): Promise<void> {
  if (!parsed.printer_assets) return;
  for (const [printerName, assets] of Object.entries(parsed.printer_assets)) {
    const profile = parsed.profiles.find((entry) => entry.type === "machine" && entry.name === printerName);
    for (const asset of assets) {
      const binary = atob(asset.bytes);
      const bytes = Uint8Array.from(binary, (character) => character.charCodeAt(0));
      const name = asset.name.split("/").pop() || "bed";
      const value = await saveBedFile(new File([bytes], name));
      const original = profile?.[asset.option];
      if (typeof original === "string" && original && original !== value) {
        await putBedFile(original, bytes);
      }
    }
  }
}
