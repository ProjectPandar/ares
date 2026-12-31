import { addGeometryBatch, errorText } from "./loadGeometry";
import { arrange } from "./arrange";
import { isThreeMfFile } from "./modelFiles";
import { useApp } from "./store";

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
        const response = await fetch(`${import.meta.env.BASE_URL}handy-models/${name}`);
        if (!response.ok) throw new Error(`Loading of a handy model on path ${name} has failed.`);
        return new File([await response.blob()], name, { type: "application/octet-stream" });
      }),
    );
  } catch (error) {
    useApp.setState({ loadError: errorText(error) });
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
  if (model.arrangeAfterImport) await arrange();
}
