import { FILAMENT_ID_TABLE } from "@ares-slicer/profiles";
import type { FilamentCreateInput } from "@ares-slicer/wasm";
import { commitCreatedPresets, type CreatedPresetDocument } from "../state/presetBatch";
import { presetCatalog } from "../state/presetCatalog";
import { updateCompatible } from "../state/presets";

export interface FilamentCreateSource {
  preset: string;
  compatible_printer: string;
}

export type AskQuestion = (message: string) => Promise<boolean>;

export function localTimestamp() {
  const now = new Date();
  const pad = (value: number) => String(value).padStart(2, "0");
  return `${now.getFullYear()}_${pad(now.getMonth() + 1)}_${pad(now.getDate())}_${pad(now.getHours())}_${pad(now.getMinutes())}_${pad(now.getSeconds())}`;
}

const overwriteQuestion = (name: string) =>
  `Some existing presets have failed to be created, as follows:\n${name}\nDo you want to rewrite it?`;

/**
 * The original CreateFilamentPresetDialog flow (`CreatePresetsDialog.cpp:1131-1274`):
 * alias question, one id calculation, then each checked row is decided before the next
 * row is cloned; all resulting documents commit together at the end.
 */
export async function createFilament(
  input: FilamentCreateInput,
  sources: readonly FilamentCreateSource[],
  ask: AskQuestion,
  timestamp = localTimestamp(),
): Promise<boolean> {
  const catalog = await presetCatalog();
  const plan = await catalog.filamentCreatePlan(input);
  if (plan.alias_exists) {
    const proceed = await ask(
      `The Filament name ${plan.preset_name} you created already exists.\nIf you continue, the preset created will be displayed with its full name. Do you want to continue?`,
    );
    if (!proceed) return false;
  }
  const table = JSON.stringify(FILAMENT_ID_TABLE);
  const filamentId = await catalog.filamentCreateId(plan.preset_name, table, timestamp);
  const documents: CreatedPresetDocument[] = [];
  const created = new Map<string, number>();
  for (const source of sources) {
    const target = `${plan.preset_name} @${source.compatible_printer}`;
    const clone = async (decision: "ask" | "force" | "skip") =>
      (
        await catalog.cloneFilamentPresets({
          rows: [{ preset: source.preset, compatible_printer: source.compatible_printer, decision }],
          name: plan.preset_name,
          filament_id: filamentId,
          vendor: plan.vendor,
          filament_type: plan.filament_type,
        })
      ).rows[0];
    if (created.has(target)) {
      if (!(await ask(overwriteQuestion(target)))) continue;
      const row = await clone("force");
      if (row.document) {
        const index = created.get(target)!;
        documents[index] = { kind: "filament", name: row.name, document: row.document };
      }
      continue;
    }
    let row = await clone("ask");
    if (row.taken) {
      if (!(await ask(overwriteQuestion(row.taken)))) continue;
      row = await clone("force");
    }
    if (row.document) {
      created.set(target, documents.length);
      documents.push({ kind: "filament", name: row.name, document: row.document });
    }
  }
  if (documents.length > 0) {
    await commitCreatedPresets(documents, true);
    await updateCompatible();
  }
  return true;
}
