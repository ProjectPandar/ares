import type { PlaterSession, TextEmbossStyle, TextFontMetadata } from "@ares-slicer/wasm";

import { DEFAULT_EMBOSS_FONT, STATIC_FONTS } from "./embossStaticFonts";

export { DEFAULT_EMBOSS_FONT, STATIC_FONTS };

export interface EmbossFontEntry {
  path: string;
  label: string;
  user: boolean;
  metadata: TextFontMetadata | null;
}

const DB_NAME = "ares-emboss-fonts";
const STORE = "fonts";
interface StoredFont {
  bytes: Uint8Array;
  metadata: TextFontMetadata | null;
}

function openDb(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    if (typeof indexedDB === "undefined") {
      reject(new Error("IndexedDB is unavailable"));
      return;
    }
    const request = indexedDB.open(DB_NAME, 1);
    request.onupgradeneeded = () => request.result.createObjectStore(STORE);
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error ?? new Error("IndexedDB open failed"));
  });
}

function bytesOf(value: unknown): Uint8Array | undefined {
  if (value instanceof Uint8Array) return value;
  if (value instanceof ArrayBuffer) return new Uint8Array(value);
  if (value && typeof value === "object" && "bytes" in value) {
    const bytes = (value as { bytes: unknown }).bytes;
    return bytesOf(bytes);
  }
  return undefined;
}

function metadataOf(value: unknown): TextFontMetadata | null {
  if (value && typeof value === "object" && "metadata" in value) {
    return ((value as { metadata: unknown }).metadata as TextFontMetadata | null) ?? null;
  }
  return null;
}

async function dbGet(path: string): Promise<StoredFont | undefined> {
  let db: IDBDatabase;
  try {
    db = await openDb();
  } catch {
    return undefined;
  }
  return new Promise((resolve) => {
    const request = db.transaction(STORE, "readonly").objectStore(STORE).get(path);
    request.onsuccess = () => {
      const bytes = bytesOf(request.result);
      if (!bytes) resolve(undefined);
      else resolve({ bytes, metadata: metadataOf(request.result) });
    };
    request.onerror = () => resolve(undefined);
  });
}

async function dbAll(): Promise<Map<string, StoredFont>> {
  let db: IDBDatabase;
  try {
    db = await openDb();
  } catch {
    return new Map();
  }
  return new Promise((resolve) => {
    const store = db.transaction(STORE, "readonly").objectStore(STORE);
    const keys = store.getAllKeys();
    const values = store.getAll();
    let request = keys;
    request.onerror = () => resolve(new Map());
    request.onsuccess = () => {
      request = values;
      request.onsuccess = () => {
        const map = new Map<string, StoredFont>();
        for (let index = 0; index < keys.result.length; index += 1) {
          const bytes = bytesOf(values.result[index]);
          if (bytes) map.set(String(keys.result[index]), { bytes, metadata: metadataOf(values.result[index]) });
        }
        resolve(map);
      };
      request.onerror = () => resolve(new Map());
    };
  });
}

export async function storeUserFont(path: string, bytes: Uint8Array, metadata: TextFontMetadata): Promise<void> {
  let db: IDBDatabase;
  try {
    db = await openDb();
  } catch {
    throw new Error(`Font "${path}" could not be stored in this browser.`);
  }
  await new Promise<void>((resolve, reject) => {
    const transaction = db.transaction(STORE, "readwrite");
    transaction.oncomplete = () => resolve();
    transaction.onerror = () => reject(new Error(`Font "${path}" could not be stored in this browser.`));
    transaction.onabort = () => reject(new Error(`Font "${path}" could not be stored in this browser.`));
    transaction.objectStore(STORE).put({ bytes: bytes.slice(), metadata }, path);
  });
}

export async function listEmbossFonts(): Promise<EmbossFontEntry[]> {
  const stored = await dbAll();
  return [
    ...STATIC_FONTS.map(({ path, label, metadata }) => ({ path, label, user: false, metadata })),
    ...[...stored.entries()]
      .sort(([a], [b]) => a.localeCompare(b))
      .map(([path, record]) => ({ path, label: path, user: true, metadata: record.metadata })),
  ];
}

function basename(path: string) {
  return path.split(/[\\/]/).at(-1) ?? path;
}

export function embossFontLabel(path: string): string {
  const key = basename(path);
  const staticFont = STATIC_FONTS.find((font) => font.path === path || font.path === key);
  if (staticFont) return staticFont.label;
  return key;
}

function weightRank(weight: string | null | undefined): number {
  switch (weight) {
    case "thin":
      return 0;
    case "extraLight":
      return 1;
    case "light":
      return 2;
    case null:
    case undefined:
      return 3;
    case "medium":
      return 4;
    case "semibold":
      return 5;
    case "bold":
      return 6;
    case "extraBold":
      return 7;
    case "heavy":
      return 8;
    case "extraHeavy":
      return 9;
    default:
      return 3;
  }
}

/** Similar face match by family, weight and style (the 3MF stores name metadata, not a path). */
function scoreFont(metadata: TextFontMetadata | null, style: TextEmbossStyle): number | null {
  if (!metadata) return null;
  const wantedFace = style.prop.faceName?.trim().toLowerCase();
  if (!wantedFace || metadata.faceName.trim().toLowerCase() !== wantedFace) return null;
  const wantedItalic = style.prop.style === "italic" || style.prop.style === "slant";
  const italicMiss = wantedItalic !== metadata.italic ? 10 : 0;
  const weightMiss = Math.abs(weightRank(style.prop.weight) - weightRank(metadata.weight));
  return italicMiss + weightMiss;
}

function applyMetadata(style: TextEmbossStyle, metadata: TextFontMetadata): TextEmbossStyle {
  const collectionCount = metadata.collectionCount;
  const collection = style.prop.collectionNumber;
  return {
    ...style,
    prop: {
      ...style.prop,
      faceName: metadata.faceName,
      family: metadata.family,
      style: metadata.style,
      weight: metadata.weight,
      collectionNumber: collection !== null && collection >= collectionCount ? null : collection,
    },
  };
}

export interface ResolvedEmbossFont {
  path: string;
  metadata: TextFontMetadata;
  style: TextEmbossStyle;
}

const registered = new WeakMap<PlaterSession, Map<string, TextFontMetadata>>();

function cacheFor(plater: PlaterSession) {
  let map = registered.get(plater);
  if (!map) {
    map = new Map();
    registered.set(plater, map);
  }
  return map;
}

async function fetchStatic(path: string): Promise<Uint8Array> {
  const base = new URL(import.meta.env.BASE_URL, window.location.href).href;
  let response: Response;
  try {
    response = await fetch(`${base}fonts/${encodeURIComponent(path)}`);
  } catch {
    throw new Error(`Font "${path}" could not be downloaded.`);
  }
  if (!response.ok) throw new Error(`Font "${path}" could not be downloaded.`);
  return new Uint8Array(await response.arrayBuffer());
}

/** Registers bytes under `path` and returns the face metadata from the core font parser. */
async function registerBytes(plater: PlaterSession, path: string, bytes: Uint8Array): Promise<TextFontMetadata> {
  await plater.registerTextFont(path, bytes);
  const metadata = await plater.textFontMetadata(path, 0);
  cacheFor(plater).set(path, metadata);
  return metadata;
}

/**
 * Resolves a project's font descriptor: file name/path first, then the stored face name and
 * weight. Registers the font bytes in the worker and returns the normalized style.
 */
export async function ensureEmbossFont(
  plater: PlaterSession,
  style: TextEmbossStyle,
): Promise<ResolvedEmbossFont | null> {
  const cache = cacheFor(plater);
  const cached = cache.get(style.path);
  if (cached) return { path: style.path, metadata: cached, style: applyMetadata(style, cached) };
  const key = basename(style.path);
  const shipped = STATIC_FONTS.find((font) => font.path === key);
  if (shipped) {
    const bytes = await fetchStatic(shipped.path);
    const metadata = await registerBytes(plater, shipped.path, bytes);
    const nextStyle = { ...style, path: shipped.path, kind: "filePath" as const };
    return { path: shipped.path, metadata, style: applyMetadata(nextStyle, metadata) };
  }
  const exact = await dbGet(style.path);
  if (exact) {
    const metadata = await registerBytes(plater, style.path, exact.bytes.slice());
    return { path: style.path, metadata, style: applyMetadata(style, metadata) };
  }
  if (key !== style.path) {
    const byName = await dbGet(key);
    if (byName) {
      const metadata = await registerBytes(plater, key, byName.bytes.slice());
      const nextStyle = { ...style, path: key, kind: "filePath" as const };
      return { path: key, metadata, style: applyMetadata(nextStyle, metadata) };
    }
  }
  // Face-name lookup for projects made on another machine (wx descriptor or foreign path).
  const entries = await listEmbossFonts();
  const candidates = entries
    .map((entry) => ({ entry, score: scoreFont(entry.metadata, style) }))
    .filter((item): item is { entry: EmbossFontEntry; score: number } => item.score !== null)
    .sort((a, b) => a.score - b.score || a.entry.path.localeCompare(b.entry.path));
  for (const { entry } of candidates) {
    let bytes: Uint8Array | undefined;
    if (entry.user) {
      const record = await dbGet(entry.path);
      bytes = record?.bytes.slice();
    } else {
      bytes = await fetchStatic(entry.path);
    }
    if (!bytes) continue;
    const metadata = await registerBytes(plater, entry.path, bytes);
    const nextStyle = { ...style, path: entry.path, kind: "filePath" as const };
    return { path: entry.path, metadata, style: applyMetadata(nextStyle, metadata) };
  }
  return null;
}

/** Registers a user-opened font file under its file name and stores bytes+metadata in IndexedDB. */
export async function addUserEmbossFont(plater: PlaterSession, file: File): Promise<ResolvedEmbossFont> {
  const path = file.name;
  const bytes = new Uint8Array(await file.arrayBuffer());
  const storedBytes = bytes.slice();
  await plater.registerTextFont(path, bytes);
  const metadata = await plater.textFontMetadata(path, 0);
  await storeUserFont(path, storedBytes, metadata);
  cacheFor(plater).set(path, metadata);
  return {
    path,
    metadata,
    style: {
      name: file.name,
      path,
      kind: "filePath",
      prop: defaultProp(metadata),
    },
  };
}

/** The default `FontProp` metadata for a selected face (caller fills height/options). */
export function defaultProp(metadata: TextFontMetadata) {
  return {
    charGap: null,
    lineGap: null,
    boldness: null,
    skew: null,
    collectionNumber: null,
    perGlyph: false,
    align: ["center", "center"] as ["center", "center"],
    sizeInMm: 10,
    family: metadata.family,
    faceName: metadata.faceName,
    style: metadata.style,
    weight: metadata.weight,
  };
}

export async function fontMetadataFor(
  plater: PlaterSession,
  path: string,
  collection: number,
): Promise<TextFontMetadata | null> {
  try {
    return await plater.textFontMetadata(path, collection);
  } catch {
    return null;
  }
}

export async function missingGlyphs(
  plater: PlaterSession,
  path: string,
  collection: number,
  text: string,
): Promise<string> {
  if (!text) return "";
  try {
    return await plater.textFontMissingGlyphs(path, collection, text);
  } catch {
    return "";
  }
}

export function metadataBold(metadata: TextFontMetadata | null) {
  return metadata ? metadata.bold : false;
}

export function metadataItalic(metadata: TextFontMetadata | null) {
  return metadata ? metadata.italic : false;
}

export { applyMetadata };
