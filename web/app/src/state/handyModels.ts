import { arrange } from "./arrange";
import { confirmWarning } from "./confirmDialog";
import { addGeometryBatch } from "./loadGeometry";
import { isThreeMfFile } from "./modelFiles";
import { setOverride } from "./overrideEdits";
import { useApp } from "./store";
import { showToolError } from "./toolError";
import { tabValues } from "./typedSettings";

/** `MenuFactory::handy_models()` (`GUI_Factories.cpp:645-663`). */
export const HANDY_MODELS: readonly {
  key: string;
  label: string;
  files: readonly string[];
  arrangeAfterImport: boolean;
  isStringHell?: boolean;
}[] = [
  { key: "orca_cube", label: "Orca Cube", files: ["OrcaCube_v2.drc", "OrcaPlug_v2.drc"], arrangeAfterImport: true },
  {
    key: "orcasliced_combo",
    label: "OrcaSliced Combo",
    files: ["OrcaSliced.3mf", "OrcaCube_v2.drc", "OrcaPlug_v2.drc"],
    arrangeAfterImport: true,
  },
  { key: "orca_badge", label: "Orca Badge", files: ["OrcaBadge.3mf"], arrangeAfterImport: false },
  {
    key: "orca_tolerance_test",
    label: "Orca Tolerance Test",
    files: ["OrcaToleranceTest.drc"],
    arrangeAfterImport: false,
  },
  { key: "3dbenchy", label: "3DBenchy", files: ["3DBenchy.drc"], arrangeAfterImport: false },
  { key: "cali_cat", label: "Cali Cat", files: ["calicat.drc"], arrangeAfterImport: false },
  { key: "autodesk_fdm_test", label: "Autodesk FDM Test", files: ["ksr_fdmtest_v4.drc"], arrangeAfterImport: false },
  { key: "voron_cube", label: "Voron Cube", files: ["Voron_Design_Cube_v7.drc"], arrangeAfterImport: false },
  { key: "stanford_bunny", label: "Stanford Bunny", files: ["Stanford_Bunny.drc"], arrangeAfterImport: false },
  {
    key: "orca_string_hell",
    label: "Orca String Hell",
    files: ["Orca_stringhell.drc"],
    arrangeAfterImport: false,
    isStringHell: true,
  },
];

/** One `Add Handy models` entry (`MenuFactory::load_handy_model`, `GUI_Factories.cpp:665-712`). */
export async function loadHandyModel(index: number) {
  const model = HANDY_MODELS[index];
  if (!model) return;
  let files: File[];
  try {
    files = await Promise.all(
      model.files.map(async (name) => {
        const response = await fetch(`${import.meta.env.BASE_URL}handy_models/${name}`);
        if (!response.ok) throw new Error(`Loading of a handy model on path ${name} has failed.`);
        return new File([await response.blob()], name, { type: "application/octet-stream" });
      }),
    );
  } catch (error) {
    showToolError(error);
    return;
  }
  const { plater, scene, currentPlate } = useApp.getState();
  const previous = scene ? new Set(scene.objects.map(({ id }) => id)) : null;
  const label = `${files.length === 1 ? "Load File: " : "Load Files: "}${files.map(({ name }) => name).join(", ")}`;
  const inputs = files.map((file) =>
    isThreeMfFile(file.name) ? { file, kind: "threeMf" as const } : { file, kind: "model" as const },
  );
  const added = await addGeometryBatch(
    inputs,
    false,
    true,
    label,
    plater,
    previous,
    currentPlate,
    { nameProject: true, nameFrom: files[0].name },
    false,
  );
  if (!added) return;
  if (model.arrangeAfterImport) await arrange(undefined, false);
  if (model.isStringHell) await suggestStringHellSettings();
}

const STRING_HELL_TEXT =
  "This model features text embossment on the top surface. For optimal results, it is advisable to set the 'One Wall Threshold (min_width_top_surface)' to 0 for the 'Only One Wall on Top Surfaces' to work best.\nYes - Change these settings automatically\nNo  - Do not change these settings for me";

async function suggestStringHellSettings() {
  const { scene, typedSettings, overrides, processDraft, presetSelection } = useApp.getState();
  const settings = scene?.settings;
  if (!settings) return;
  const values = typedSettings ? tabValues(settings, typedSettings, "process") : settings.process;
  const edited = presetSelection ? processDraft : overrides;
  const onlyOne = edited.only_one_wall_top ?? values.only_one_wall_top;
  if (!(onlyOne === true || onlyOne === 1 || onlyOne === "1" || onlyOne === "true")) return;
  const width = edited.min_width_top_surface ?? values.min_width_top_surface;
  const number =
    typeof width === "object" && width !== null && "value" in width
      ? Number(width.value)
      : Number.parseFloat(String(width ?? "0"));
  if (!(number > 0)) return;
  if (await confirmWarning(STRING_HELL_TEXT, "Suggestion"))
    setOverride("min_width_top_surface", "0", values.min_width_top_surface);
}
