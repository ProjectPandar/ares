import { loadSavedPresets, savePresetDocuments, type SavedPresetKind } from "./persistence";
import { adoptCreatedPresets, presetCatalog } from "./presetCatalog";
import { slicer } from "./slicer";

export interface CreatedPresetDocument {
  kind: SavedPresetKind;
  name: string;
  document: Record<string, unknown>;
}

interface Prepared {
  kind: SavedPresetKind;
  name: string;
  text: string;
  input: Uint8Array;
  parsed: import("@ares-slicer/wasm").ParsedPresetBundle;
  replace: boolean;
}

/**
 * Commits all documents of one create action together through W1's store:
 * all documents are persisted and admitted once, or nothing is persisted.
 * The caller refreshes the selection once after this resolves.
 */
export async function commitCreatedPresets(
  documents: readonly CreatedPresetDocument[],
  overwrite = false,
): Promise<void> {
  if (documents.length === 0) return;
  const catalog = await presetCatalog();
  const prepared: Prepared[] = [];
  for (const item of documents) {
    const text = JSON.stringify(item.document);
    const input = new TextEncoder().encode(text);
    const parsed = await slicer.parsePresetBundle(input, `${item.kind}.json`);
    if (
      parsed.profiles.length !== 1 ||
      parsed.profiles[0].name !== item.name ||
      parsed.profiles[0].type !== item.kind
    ) {
      throw new Error(`The generated ${item.kind} preset could not be imported.`);
    }
    const taken =
      item.kind === "process"
        ? await catalog.processNameTaken(item.name)
        : await catalog.presetNameTaken(item.kind, item.name);
    if (taken && !overwrite) throw new Error(`Preset "${item.name}" already exists.`);
    prepared.push({ kind: item.kind, name: item.name, text, input, parsed, replace: taken });
  }
  const kinds = [...new Set(prepared.map((item) => item.kind))];
  const previous = new Map(kinds.map((kind) => [kind, loadSavedPresets(kind)]));
  const oldDocuments = new Map<string, string>();
  const next = new Map<string, string[]>();
  for (const kind of kinds) {
    const docs = [...(previous.get(kind) ?? [])];
    for (const item of prepared.filter((entry) => entry.kind === kind)) {
      const old = docs.find((text) => (JSON.parse(text) as { name?: unknown }).name === item.name);
      if (old !== undefined) oldDocuments.set(`${item.kind}\0${item.name}`, old);
      const kept = docs.filter((text) => (JSON.parse(text) as { name?: unknown }).name !== item.name);
      docs.splice(0, docs.length, ...kept, item.text);
    }
    next.set(kind, docs);
  }
  try {
    for (const kind of kinds) savePresetDocuments(kind, next.get(kind) ?? []);
  } catch (error) {
    for (const [kind, docs] of previous) savePresetDocuments(kind, docs);
    throw error;
  }
  const added: Prepared[] = [];
  const replaced: Prepared[] = [];
  try {
    for (const item of prepared) {
      if (item.replace) {
        await catalog.replaceImport(item.input, `${item.kind}.json`);
        replaced.push(item);
      } else {
        await catalog.addImport(item.input, `${item.kind}.json`);
        added.push(item);
      }
    }
    await catalog.loadPresetBundle();
  } catch (error) {
    for (const item of added)
      await catalog.deletePreset(item.kind as import("@ares-slicer/wasm").PresetKind, item.name);
    for (const item of replaced) {
      const old = oldDocuments.get(`${item.kind}\0${item.name}`);
      if (old !== undefined) {
        await catalog.replaceImport(new TextEncoder().encode(old), `${item.kind}.json`);
      }
    }
    for (const [kind, docs] of previous) savePresetDocuments(kind, docs);
    throw error;
  }
  adoptCreatedPresets(
    prepared.map((item) => ({
      kind: item.kind,
      name: item.name,
      document: item.text,
      input: item.input,
      parsed: item.parsed,
    })),
  );
}
