import type { ConversionType, Scene } from "@ares-slicer/wasm";
import type { FilamentSelection } from "./filamentAssignment";
import { applyRefreshed } from "./platerOps";
import { useApp } from "./store";
import { answerTooLarge } from "./modelFileQuestions";
import { discardSnapshot, takeSnapshot } from "./undoRedo";

export const CONVERSIONS: readonly {
  conversion: ConversionType;
  label: string;
  snapshot: string;
  respects: (volume: Scene["objects"][number]["volumes"][number]) => boolean;
}[] = [
  {
    conversion: "fromInches",
    label: "Convert from Inches",
    snapshot: "Convert from imperial units",
    respects: (volume) => volume.sourceInInches === true,
  },
  {
    conversion: "toInches",
    label: "Restore to Inch",
    snapshot: "Revert conversion from imperial units",
    respects: (volume) => volume.sourceInInches !== true,
  },
  {
    conversion: "fromMeters",
    label: "Convert from Meters",
    snapshot: "Convert from meters",
    respects: (volume) => volume.sourceInMeters === true,
  },
  {
    conversion: "toMeters",
    label: "Restore to Meter",
    snapshot: "Revert conversion from meters",
    respects: (volume) => volume.sourceInMeters !== true,
  },
];

function selectedVolumes(scene: Scene, targets: readonly FilamentSelection[]) {
  if (targets.length === 0) return [];
  const volumeMode = targets.every((target) => target.volume !== undefined);
  const volumes: Scene["objects"][number]["volumes"] = [];
  for (const target of targets) {
    const object = scene.objects.find(({ id }) => id === target.object);
    if (!object) continue;
    if (volumeMode) {
      const volume = object.volumes.find(({ id }) => id === target.volume);
      if (volume) volumes.push(volume);
    } else volumes.push(...object.volumes);
  }
  return volumes;
}

/** `MenuFactory::append_menu_items_convert_unit` (`GUI_Factories.cpp:1296-1348`). */
export function availableConversions(scene: Scene, targets: readonly FilamentSelection[]) {
  const volumes = selectedVolumes(scene, targets);
  if (volumes.length === 0) return [];
  return CONVERSIONS.filter((action) => volumes.every((volume) => !action.respects(volume)));
}

export async function convertUnits(targets: readonly FilamentSelection[], conversion: ConversionType) {
  const action = CONVERSIONS.find((item) => item.conversion === conversion);
  const { plater, scene, currentPlate } = useApp.getState();
  if (!action || !plater || !scene) return;
  const volumeMode = targets.length > 0 && targets.every((target) => target.volume !== undefined);
  const objects = [
    ...new Set(
      targets.map((target) => scene.objects.findIndex(({ id }) => id === target.object)).filter((index) => index >= 0),
    ),
  ].sort((left, right) => left - right);
  const volumes = volumeMode
    ? [
        ...new Set(
          targets.flatMap((target) => {
            const object = scene.objects.find(({ id }) => id === target.object);
            const index = object?.volumes.findIndex(({ id }) => id === target.volume) ?? -1;
            return index >= 0 ? [index] : [];
          }),
        ),
      ]
    : [];
  if (!objects.length) return;
  takeSnapshot(action.snapshot);
  try {
    const questions = await plater.convertUnitQuestions(objects, volumes, conversion);
    if (useApp.getState().plater !== plater) return;
    const answers = await answerTooLarge(questions);
    if (useApp.getState().plater !== plater) return;
    const layout = await plater.convertUnits(objects, volumes, conversion, answers);
    if (useApp.getState().plater !== plater) return;
    const refreshed = await applyRefreshed(plater, layout, currentPlate);
    if (!refreshed) {
      await discardSnapshot();
      return;
    }
    // `Plater::convert_unit` selects the converted objects, or the converted volumes of the
    // last object (`Plater.cpp:19519-19529`).
    if (volumeMode) {
      const object = refreshed.objects.at(-1);
      const selected = volumes.flatMap((volume) => {
        const target = object?.volumes[volume];
        return object && target ? [{ object: object.id, volume: target.id }] : [];
      });
      useApp.setState({
        selectedObject: object?.id ?? null,
        selectedInstance: null,
        filamentSelection: selected,
      });
    } else {
      const selected = refreshed.objects.slice(-objects.length).map(({ id }) => ({ object: id }));
      useApp.setState({
        selectedObject: selected.at(-1)?.object ?? null,
        selectedInstance: null,
        filamentSelection: selected,
      });
    }
  } catch (error) {
    if (useApp.getState().plater === plater) await discardSnapshot();
    throw error;
  }
}
