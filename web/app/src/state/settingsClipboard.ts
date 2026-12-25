/** Process settings and height ranges copied between object list rows (`ObjectList::Clipboard`, GUI_ObjectList.hpp:120-138). */
import type { LayerRange, SettingsRow } from "@ares-slicer/wasm";
import { serialize } from "./clipboard";
import type { FilamentSelection } from "./filamentAssignment";
import { applyLayout } from "./plates";
import { editedSettings } from "./presetSlice";
import { useApp, type AppState } from "./store";
import { takeSnapshot } from "./undoRedo";

/** What a copy of the row's settings is pasted onto; an instance or height range has no such copy. */
function settingsKind({ volume, instance, layers }: FilamentSelection) {
  if (volume !== undefined) return "part";
  return instance === undefined && layers === undefined ? "object" : null;
}

export const canCopySettings = (targets: readonly FilamentSelection[]) =>
  targets.length === 1 && settingsKind(targets[0]) !== null;

/** `ObjectList::can_paste_settings_into_list` (GUI_ObjectList.cpp:1392-1399): only the first row counts. */
export const canPasteSettings = (targets: readonly FilamentSelection[], copied: AppState["settingsCopied"]) =>
  copied !== null && settingsKind(targets[0]) === copied;

function settingsRow({ scene }: AppState, target: FilamentSelection): SettingsRow[] {
  const object = scene!.objects.findIndex(({ id }) => id === target.object);
  if (object < 0 || settingsKind(target) === null) return [];
  if (target.volume === undefined) return [[object, null]];
  const volume = scene!.objects[object].volumes.findIndex(({ id }) => id === target.volume);
  return volume < 0 ? [] : [[object, volume]];
}

/** "Copy Process Settings" (`ObjectList::copy_settings_to_clipboard`). */
export const copySettings = (target: FilamentSelection) =>
  serialize(async () => {
    const state = useApp.getState();
    const [row] = state.plater ? settingsRow(state, target) : [];
    if (!row) return;
    await state.plater!.copySettings(row[0], row[1] ?? undefined);
    useApp.setState({ settingsCopied: settingsKind(target) });
  });

async function pasteOnto(targets: readonly FilamentSelection[], snapshot: string) {
  const settings = await editedSettings();
  const state = useApp.getState();
  const { plater, currentPlate, slice } = state;
  if (!plater || slice.status === "slicing") return;
  const rows = targets.flatMap((target) => settingsRow(state, target));
  if (rows.length === 0) return;
  takeSnapshot(snapshot);
  const layout = await plater.pasteSettings(rows, settings);
  if (useApp.getState().plater === plater) applyLayout(layout, currentPlate);
}

/** "Paste Process Settings" (`ObjectList::paste_settings_into_list`). */
export const pasteSettings = (targets: readonly FilamentSelection[]) =>
  serialize(() => pasteOnto(targets, "Paste settings"));

/** Copies the height ranges when their rows are selected (`ObjectList::copy_layers_to_clipboard`); else false. */
export async function copySelectedRanges({ plater, scene, filamentSelection }: AppState): Promise<boolean> {
  const [first] = filamentSelection;
  if (first?.layers === undefined) return false;
  const object = scene!.objects.findIndex(({ id }) => id === first.object);
  const ranges = filamentSelection.map(({ layers }) => layers as LayerRange);
  await plater!.copyLayerRanges(object, first.layers === "all" ? undefined : ranges);
  useApp.setState({ settingsCopied: "layers" });
  return true;
}

/** `ObjectList::paste_from_clipboard` (GUI_ObjectList.cpp:1803-1818) of copied settings or height ranges. */
export async function pasteRows({ plater, scene, currentPlate, filamentSelection, settingsCopied }: AppState) {
  if (settingsCopied !== "layers") return pasteOnto(filamentSelection, "Paste From Clipboard");
  // `GetSelection` is no row while several are selected.
  if (filamentSelection.length !== 1) return;
  const [{ object: id }] = filamentSelection;
  const object = scene!.objects.findIndex((item) => item.id === id);
  if (object < 0) return;
  takeSnapshot("Paste From Clipboard");
  const layout = await plater!.pasteLayerRanges(object);
  const refreshed = await plater!.scene();
  if (useApp.getState().plater !== plater) return;
  applyLayout(layout, currentPlate, refreshed.objects, refreshed);
  useApp.setState({
    selectedObject: id,
    selectedInstance: null,
    filamentSelection: [{ object: id, layers: "all" }],
  });
}
