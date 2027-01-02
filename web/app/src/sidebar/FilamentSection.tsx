import type { FilamentColourEntry, FilamentSlotEdit, ProjectSettings } from "@ares-slicer/wasm";
import { lazy, Suspense, useState } from "react";
import { OrcaIcon } from "../shell/icons";
import { activeFilamentNames, filamentPalette } from "../state/filamentAssignment";
import { filamentDisplayName } from "../state/bedFilament";
import { filamentColourLibrary } from "../state/filamentColourLibrary";
import { slotColours, swatchStyle } from "../state/filamentColours";
import { importedNames, selectFilament } from "../state/presets";
import { commitSlotEdit } from "../state/flushingVolumes";
import { useApp } from "../state/store";
import { filamentGroups } from "./filamentGroups";
import { filamentSlotDescriptors } from "./filamentOptions";
import { isOfficialFilamentPreset, officialEntries } from "./filamentPickerModel";
import { FilamentMapPanel } from "./FilamentMapPanel";
import { FilamentSlotMenu } from "./FilamentSlotMenu";
import { FlushingVolumesButton } from "./FlushingVolumesButton";
import { MixedFilaments } from "./MixedFilaments";
import { PurgeModeButton } from "./PurgeModeButton";
import { type PresetGroup, PresetCombo } from "./PresetCombo";
import { EditButton, type OpenTab, Section } from "./Section";
import { stringList } from "./options";
import "./filamentSwatch.css";

const ColourPickerDialog = lazy(() =>
  import("./ColourPickerDialog").then((module) => ({ default: module.ColourPickerDialog })),
);
const FilamentDialog = lazy(() => import("./FilamentDialog").then((module) => ({ default: module.FilamentDialog })));
const FilamentPickerDialog = lazy(() =>
  import("./FilamentPickerDialog").then((module) => ({ default: module.FilamentPickerDialog })),
);

export function FilamentSection({ settings, openTab }: { settings: ProjectSettings | null; openTab: OpenTab }) {
  const imports = useApp((state) => state.presetImports);
  const selection = useApp((state) => state.presetSelection);
  const compatible = useApp((state) => state.compatible);
  const installed = useApp((state) => state.installedFilaments);
  const grouping = useApp((state) => state.preferences.groupFilamentPresets);
  const scene = useApp((state) => state.scene);
  const slicing = useApp((state) => state.arranging || state.slice.status === "slicing");
  const [dialog, setDialog] = useState(false);
  const [picker, setPicker] = useState<number | null>(null);
  const [official, setOfficial] = useState<{
    index: number;
    presetName: string;
    entries: FilamentColourEntry[];
  } | null>(null);
  const [working, setWorking] = useState(false);
  // A filament pick works the section, as an Add does, until it commits with its recalculation.
  const [picks, setPicks] = useState(0);
  const [error, setError] = useState<string>();
  const view = scene?.filamentSlots;
  const names = activeFilamentNames(selection, scene);
  const colours = filamentPalette(selection, settings, view);
  const swatches = slotColours(selection, settings, view);
  const types = stringList(settings?.filament, "filament_type");
  const descriptors = filamentSlotDescriptors(scene, selection, compatible);
  const slots = names.length;
  // Each preset once, drawn in the colour of its first slot.
  const presets = names
    .map((name, index) => ({ name, colour: colours[index] }))
    .filter(({ name }, index) => names.indexOf(name) === index);
  const user = importedNames(imports, "filament");
  const projectNames = new Set<string>();
  for (const bundle of imports) {
    for (const profile of bundle.profiles) {
      if (profile.type === "filament" && profile.from === "project") projectNames.add(profile.name as string);
    }
  }
  const projectGroup: PresetGroup = {
    title: "Project presets",
    presets: [...projectNames].map((name) => ({ name })),
  };
  const groups = (slot: number): PresetGroup[] => {
    if (!selection) return projectGroup.presets.length ? [projectGroup] : [{ title: "Project presets", presets }];
    if (compatible?.status !== "done") return projectGroup.presets.length ? [projectGroup] : [];
    const base = filamentGroups(
      compatible.presets.filaments,
      compatible.filamentInfo,
      user,
      installed,
      selection.filaments[slot],
      grouping,
    );
    return projectGroup.presets.length ? [projectGroup, ...base] : base;
  };
  const run = (edit: FilamentSlotEdit) => {
    setError(undefined);
    setWorking(true);
    void commitSlotEdit(edit)
      .catch((cause: unknown) => setError(String(cause)))
      .finally(() => setWorking(false));
  };
  const openPicker = async (index: number) => {
    const name = names[index] ?? "";
    if (!isOfficialFilamentPreset(name)) {
      setPicker(index);
      return;
    }
    let rows: FilamentColourEntry[] | undefined;
    try {
      const table = await filamentColourLibrary();
      rows = officialEntries(table, descriptors[index]?.filamentId ?? "", selection !== null);
    } catch {
      rows = undefined;
    }
    if (rows) setOfficial({ index, presetName: filamentDisplayName(name), entries: rows });
    else setPicker(index);
  };
  const pick = (slot: number, filament: string) => {
    setPicks((count) => count + 1);
    void selectFilament(slot, filament).finally(() => setPicks((count) => count - 1));
  };
  const unavailable = working || picks > 0 || slicing;
  return (
    // The title `settings` button, "Set filaments to use": run_wizard(RR_USER, SP_FILAMENTS), the guide/23
    // filament page (Plater.cpp:3379-3387).
    <Section
      icon={<OrcaIcon name="filament" />}
      title="Filament"
      extra={slots || undefined}
      action={
        <>
          <PurgeModeButton disabled={unavailable} />
          {/* show_SEMM_buttons: with the Delete button (Plater.cpp:6583-6597). */}
          {view?.canRemove && <FlushingVolumesButton disabled={picks > 0 || slicing} editing={working} />}
          {view?.canRemove && (
            <button
              type="button"
              className="preset-edit"
              aria-label="Remove last filament"
              title="Remove last filament"
              disabled={unavailable}
              onClick={() => run({ kind: "delete", slot: view.slots.findLastIndex(({ isMixed }) => !isMixed) + 1 })}
            >
              −
            </button>
          )}
          {view?.canAdd && (
            <button
              type="button"
              className="preset-edit"
              aria-label="Add one filament"
              title="Add one filament"
              disabled={unavailable}
              onClick={() => run({ kind: "add" })}
            >
              +
            </button>
          )}
          {selection && <EditButton icon="settings" label="Set filaments to use" onClick={() => setDialog(true)} />}
        </>
      }
    >
      {error && <p role="alert">{error}</p>}
      {slots === 0 && <div className="side-empty">No filament preset</div>}
      {/* A mixed slot is a row of the Mixed Filament panel, not a filament combo (Plater.cpp:4454-4660). */}
      {Array.from({ length: slots }, (_, index) => names[index]).map((name, index) =>
        view?.slots[index]?.isMixed ? null : (
          <div className="filament-row" key={index}>
            {view?.slots[index] ? (
              // PresetComboBoxes.cpp:913-981: the physical slot's colour button.
              <button
                type="button"
                className="filament-swatch"
                data-testid={`filament-swatch-${index + 1}`}
                title="Click to select filament color"
                aria-label="Click to select filament color"
                disabled={unavailable}
                style={swatchStyle(swatches[index])}
                onClick={() => void openPicker(index)}
              >
                {index + 1}
              </button>
            ) : (
              <span
                className="filament-swatch"
                data-testid={`filament-swatch-${index + 1}`}
                style={swatchStyle(swatches[index])}
              >
                {index + 1}
              </span>
            )}
            <PresetCombo
              label={`Filament ${index + 1} preset`}
              value={name}
              groups={groups(index)}
              placeholder=""
              searchable={selection !== null}
              onSelect={(filament) => selection && pick(index, filament)}
              // PresetComboBoxes.cpp:1460-1461: the "Add/Remove filaments" item.
              actions={selection ? [{ label: "Add/Remove filaments", run: () => setDialog(true) }] : []}
            />
            <span className="filament-type">{types[index]}</span>
            {view?.canRemove && view.slots[index] ? (
              <FilamentSlotMenu
                slot={index + 1}
                slots={view.slots}
                edit={run}
                disabled={unavailable}
                openPreset={() => openTab({ kind: "filament", slot: index })}
              />
            ) : (
              <EditButton
                label={`Edit filament ${index + 1} settings`}
                onClick={() => openTab({ kind: "filament", slot: index })}
              />
            )}
          </div>
        ),
      )}
      {view && <MixedFilaments view={view} names={names} swatches={swatches} disabled={unavailable} edit={run} />}
      <FilamentMapPanel settings={settings} />
      {picker !== null && swatches[picker] && (
        <Suspense>
          <ColourPickerDialog slot={picker + 1} value={swatches[picker]} onClose={() => setPicker(null)} />
        </Suspense>
      )}
      {official && swatches[official.index] && (
        <Suspense>
          <FilamentPickerDialog
            slot={official.index + 1}
            value={swatches[official.index]}
            presetName={official.presetName}
            entries={official.entries}
            onClose={() => setOfficial(null)}
          />
        </Suspense>
      )}
      {dialog && selection && (
        <Suspense>
          <FilamentDialog printer={selection.printer} onClose={() => setDialog(false)} />
        </Suspense>
      )}
    </Section>
  );
}
