import { publishPreset, presetCatalog, deleteSavedPreset } from "./presetCatalog";
import { overrideTokens } from "./presetSlice";
import { saveSelection } from "./presetPersistence";
import { clearFilamentSlotName, replaceFilamentSlotName } from "./filamentPresetSlots";
import type { ConfigOverrides } from "@ares-slicer/wasm";
import { invalidatedSlices, useApp } from "./store";
import { updateCompatible } from "./presets";

function withoutFilamentDraft(
  drafts: Readonly<Record<string, ConfigOverrides>>,
  ...names: string[]
): Record<string, ConfigOverrides> {
  const next = { ...drafts };
  for (const name of names) delete next[name];
  return next;
}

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
) {
  const { presetSelection, filamentDrafts, vendors } = useApp.getState();
  const filamentDraft = filamentDrafts[source] ?? {};
  const selectionCurrent = () => {
    const state = useApp.getState();
    return (
      presetSelection?.filaments[slot] === source &&
      state.presetSelection?.printer === presetSelection.printer &&
      state.vendors === vendors &&
      state.filamentDrafts === filamentDrafts
    );
  };
  const projectMode = presetSelection === null;
  const current = projectMode
    ? () => {
        const state = useApp.getState();
        return state.filamentDrafts === filamentDrafts && state.vendors === vendors;
      }
    : selectionCurrent;
  const draftEdits = await overrideTokens(filamentDraft);
  await publishPreset(
    "filament",
    source,
    name,
    draftEdits,
    () => {
      if (!current()) throw new Error("The filament selection or edits changed. Try again.");
      const state = useApp.getState();
      if (!state.presetSelection) {
        const scene = state.scene;
        const names =
          scene?.filamentSlots?.slots.map((entry) => entry.preset) ??
          (Array.isArray(scene?.settings?.project?.filament_settings_id)
            ? (scene.settings.project.filament_settings_id as unknown[]).map(String)
            : []);
        const replaced = replaceFilamentSlotName(names, source, name);
        if (replaced.length === names.length && replaced[slot] === source) replaced[slot] = name;
        useApp.setState(({ slice }) => ({
          overrides: { ...state.overrides, ...draftEdits, filament_settings_id: replaced },
          filamentDrafts: withoutFilamentDraft(state.filamentDrafts, source),
          ...invalidatedSlices(slice),
        }));
        return;
      }
      const filaments = replaceFilamentSlotName(state.presetSelection.filaments, source, name);
      if (filaments[slot] === source) filaments[slot] = name;
      const next = { ...state.presetSelection, filaments };
      useApp.setState({ presetSelection: next, filamentDrafts: withoutFilamentDraft(state.filamentDrafts, source) });
      saveSelection(next);
    },
    options,
  );
  if (useApp.getState().presetSelection?.filaments[slot] === name)
    await updateCompatible(undefined, () => true, "never");
}

/** Delete a saved user Filament preset and replace its slot with a compatible filament. */
export async function deleteFilamentPreset(name: string) {
  const selection = useApp.getState().presetSelection;
  if (!selection) {
    const state = useApp.getState();
    const scene = state.scene;
    const names =
      scene?.filamentSlots?.slots.map((entry) => entry.preset) ??
      (Array.isArray(scene?.settings?.project?.filament_settings_id)
        ? (scene.settings.project.filament_settings_id as unknown[]).map(String)
        : []);
    const remaining = clearFilamentSlotName(names, name);
    const catalog = await presetCatalog();
    const chosen = await catalog.selectCompatibleFilaments(
      String(scene?.settings?.printer?.printer_settings_id ?? scene?.settings?.project?.printer_settings_id ?? ""),
      String(scene?.settings?.process?.print_settings_id ?? scene?.settings?.project?.print_settings_id ?? ""),
      remaining.length ? remaining : [""],
      [...state.installedFilaments],
    );
    const filled = remaining.map((entry, index) => (entry === "" ? (chosen[index] ?? "") : entry));
    await deleteSavedPreset("filament", name);
    useApp.setState(({ slice }) => ({
      overrides: { ...state.overrides, filament_settings_id: filled },
      filamentDrafts: withoutFilamentDraft(state.filamentDrafts, name),
      ...invalidatedSlices(slice),
    }));
    return;
  }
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
