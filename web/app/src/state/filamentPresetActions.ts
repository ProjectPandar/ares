import { publishPreset, presetCatalog, deleteSavedPreset } from "./presetCatalog";
import { overrideTokens } from "./presetSlice";
import { saveSelection } from "./presetPersistence";
import { clearFilamentSlotName, replaceFilamentSlotName } from "./filamentPresetSlots";
import type { ConfigOverrides } from "@ares-slicer/wasm";
import { useApp } from "./store";
import { withoutFilamentDraft } from "./unsavedChanges";
import { updateCompatible } from "./presets";

/** Save As/overwrite of a Filament preset from the settings dialog. */
export async function saveFilamentPreset(
  source: string,
  name: string,
  slot: number,
  options: {
    overwrite?: boolean;
    detach?: boolean;
    save_to_project?: boolean;
    active_printer?: string;
    active_process?: string;
    installed_filaments?: string[];
  },
  edits?: ConfigOverrides,
) {
  const { presetSelection, filamentDrafts, vendors } = useApp.getState();
  const filamentDraft = edits ?? filamentDrafts[source] ?? {};
  const selectionCurrent = () => {
    const state = useApp.getState();
    return (
      presetSelection?.filaments[slot] === source &&
      state.presetSelection?.printer === presetSelection.printer &&
      state.vendors === vendors &&
      (edits !== undefined || state.filamentDrafts === filamentDrafts)
    );
  };
  const draftEdits = await overrideTokens(filamentDraft);
  await publishPreset(
    "filament",
    source,
    name,
    draftEdits,
    () => {
      const state = useApp.getState();
      if (!selectionCurrent() || !state.presetSelection)
        throw new Error("The filament selection or edits changed. Try again.");
      const filaments = replaceFilamentSlotName(state.presetSelection.filaments, source, name);
      if (filaments[slot] === source) filaments[slot] = name;
      const next = { ...state.presetSelection, filaments };
      useApp.setState({ presetSelection: next, filamentDrafts: withoutFilamentDraft(state.filamentDrafts, source) });
      saveSelection(next);
    },
    options,
  );
  if (useApp.getState().presetSelection?.filaments[slot] === name) {
    const fits = await (
      await presetCatalog()
    ).presetCompatible("filament", name, options.active_printer, options.active_process);
    await updateCompatible(
      undefined,
      () => fits || useApp.getState().presetSelection?.filaments[slot] === name,
      "never",
    );
  }
}

/** Delete a saved user Filament preset and replace its slot with a compatible filament. */
export async function deleteFilamentPreset(name: string) {
  const before = useApp.getState();
  const single = before.presetSelection?.filaments.length === 1 && before.presetSelection.filaments[0] === name;
  const catalog = await presetCatalog();
  const replacement = single
    ? await catalog.presetDeleteReplacement("filament", name, [...before.installedFilaments])
    : null;
  await deleteSavedPreset("filament", name);
  const state = useApp.getState();
  const current = state.presetSelection;
  if (!current) return;
  const filaments = clearFilamentSlotName(current.filaments, name);
  if (single && replacement) filaments[0] = replacement;
  else if (filaments.some((filament) => filament === "")) {
    const chosen = await catalog.selectCompatibleFilaments(current.printer, current.process, filaments, [
      ...useApp.getState().installedFilaments,
    ]);
    for (let index = 0; index < filaments.length; index += 1) {
      if (filaments[index] === "") filaments[index] = chosen[index] ?? "";
    }
  }
  const next = { ...current, filaments };
  useApp.setState({
    presetSelection: next,
    filamentDrafts: withoutFilamentDraft(useApp.getState().filamentDrafts, name),
  });
  saveSelection(next);
  await updateCompatible();
}
