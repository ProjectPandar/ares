import type {
  ConfigOverrides,
  OptionMap,
  OptionValue,
  ParsedPresetBundle,
  PresetCatalog,
  ProfileSelection,
  ProfileSliceOptions,
  ProjectPresetSelection,
  Scene,
  SliceResult,
  SlicingStatus,
} from "@ares-slicer/wasm";
import { currentPreferences } from "./preferenceActions";
import { extruderOverrides } from "./extruders";
import { presetCatalog } from "./presetCatalog";
import { FROM_PROJECT } from "./projectPresets";
import { slicer } from "./slicer";
import { decodeOptions } from "./typedSettings";
import { type ModelFile, type PresetSelection, useApp } from "./store";

/** Installed vendors and imported presets of the engine catalog. */
export type CatalogSources = { vendors: readonly string[]; presetImports: readonly ParsedPresetBundle[] };

/** The `sliceWithProfiles` / `profileSettings` arguments of a complete selection. */
export async function profileRequest(
  scene: Scene,
  { printer, process, filaments, filamentProject }: PresetSelection,
  plate = scene.plates[0]?.id,
  includeOverrides = true,
) {
  const { filamentDrafts, printerDraft, processDraft } = useApp.getState();
  const preset_edits = await presetEdits(filamentDrafts, printerDraft, printer);
  const options: ProfileSliceOptions = {
    plate,
    seed: 0,
    placement: scene.format === "3mf" ? "none" : "center",
    allow_mix_temp: currentPreferences().enableHighLowTempMixedPrinting,
    ...(preset_edits.length ? { preset_edits } : {}),
    overrides: includeOverrides ? await overrideTokens({ ...filamentProject, ...processDraft }) : undefined,
  };
  return { selection: { machine: printer, process: process!, filaments }, options };
}

export type PresetEdit = {
  kind: "machine" | "filament";
  name: string;
  overrides: Record<string, string | string[]>;
};

/** Edited preset drafts sent with every slice, settings and project request. */
export async function presetEdits(
  filamentDrafts: Readonly<Record<string, ConfigOverrides>> = useApp.getState().filamentDrafts,
  printerDraft: ConfigOverrides = useApp.getState().printerDraft,
  printer?: string | null,
): Promise<PresetEdit[]> {
  const state = useApp.getState();
  const settings = state.scene?.settings;
  const projectPrinter = settings?.printer?.printer_settings_id ?? settings?.project?.printer_settings_id;
  const selectedPrinter =
    printer ?? state.presetSelection?.printer ?? (typeof projectPrinter === "string" ? projectPrinter : undefined);
  const edits: PresetEdit[] = await Promise.all(
    Object.entries(filamentDrafts)
      .filter(([, draft]) => Object.keys(draft).length > 0)
      .map(async ([name, draft]) => ({
        kind: "filament" as const,
        name,
        overrides: await overrideTokens(draft),
      })),
  );
  if (selectedPrinter && Object.keys(printerDraft).length > 0) {
    edits.push({ kind: "machine", name: selectedPrinter, overrides: await overrideTokens(printerDraft) });
  }
  return edits;
}

export type DocumentArguments =
  | {
      kind: "profiles";
      catalog: PresetCatalog;
      profiles: ProfileSelection | ProjectPresetSelection;
      request: ProfileSliceOptions;
    }
  | { kind: "overrides"; overrides: Record<string, string | string[]> };

/** Arguments of Save Project and both window exports: the chosen presets, the project's own presets, or the geometry's overrides. */
export async function documentArguments(): Promise<DocumentArguments> {
  const { file, scene, presetSelection, overrides, processDraft } = useApp.getState();
  if (presetSelection) {
    const { profiles, request } = await profileSliceRequest(scene!, presetSelection, processDraft);
    return { kind: "profiles", catalog: await presetCatalog(), profiles, request };
  }
  if (file && (file.kind === "stl-batch" || file.kind === "step" || file.kind === "model")) {
    return { kind: "overrides", overrides: await overrideTokens(overrides) };
  }
  const preset_edits = await presetEdits();
  return {
    kind: "profiles",
    catalog: await presetCatalog(),
    profiles: FROM_PROJECT,
    request: {
      seed: 0,
      placement: "none",
      overrides: await overrideTokens(overrides),
      ...(preset_edits.length ? { preset_edits } : {}),
    },
  };
}

/**
 * Sidebar edits as engine override tokens: text edits already hold the option's
 * `serialize()` text (the Field.cpp commit), typed values are encoded by the engine.
 */
export async function overrideTokens(overrides: ConfigOverrides): Promise<Record<string, string | string[]>> {
  const edits = Object.entries(overrides);
  if (edits.length === 0) return {};
  const isText = (value: OptionValue): value is string | string[] =>
    typeof value === "string" || (Array.isArray(value) && value.every((element) => typeof element === "string"));
  const typed = edits.filter(([, value]) => !isText(value));
  const isExact = (value: OptionValue): value is number | (number | null)[] =>
    typeof value === "number" ||
    (Array.isArray(value) && value.every((element) => typeof element === "number" || element === null));
  const exact = typed.filter(([, value]) => isExact(value));
  const engine = typed.filter(([, value]) => !isExact(value));
  const encoded = engine.length > 0 ? await slicer.encodeConfigValues(engine) : [];
  return Object.fromEntries([
    ...edits.filter((edit): edit is [string, string | string[]] => isText(edit[1])),
    ...exact.map(([key, value]) => {
      const exactValue = value as number | (number | null)[];
      return [
        key,
        typeof exactValue === "number"
          ? String(exactValue)
          : exactValue.map((element: number | null) => (element === null ? "nil" : String(element))),
      ];
    }),
    ...engine.map(([key], at) => [key, encoded[at]]),
  ]);
}

/**
 * Slices with the selected presets, like the OrcaSlicer CLI's `--load-settings` /
 * `--load-filaments`: plate `plate` of the edited 3MF over its project config, or an STL centered on
 * the bed as Plater::priv::load_model_objects places a model loaded on an empty
 * plate (Plater.cpp:7056-7058, 7111-7112, 7149-7160). Sidebar edits apply after
 * the presets, as an edit of the selected preset in a settings tab does.
 */
export async function profileSliceRequest(
  scene: Scene,
  selection: PresetSelection,
  overrides: ConfigOverrides,
  plate?: number,
) {
  const { selection: profiles, options } = await profileRequest(scene, selection, plate, false);
  // The plate combo's `curr_bed_type` is part of the project config the slice composes.
  // So are the dual-nozzle volume types and filament map.
  const project: ConfigOverrides = {
    ...(selection.bedType === undefined ? {} : { curr_bed_type: selection.bedType }),
    ...selection.filamentProject,
    ...extruderOverrides(selection, selection.filaments.length),
  };
  return { profiles, request: { ...options, overrides: await overrideTokens({ ...overrides, ...project }) } };
}

export async function sliceWithPresets(
  file: ModelFile,
  scene: Scene,
  selection: PresetSelection,
  overrides: ConfigOverrides,
  plate?: number,
  onStatus?: (status: SlicingStatus) => void,
): Promise<SliceResult> {
  const { profiles, request: options } = await profileSliceRequest(scene, selection, overrides, plate);
  const request = { ...options, render_thumbnails: true };
  const catalog = await presetCatalog();
  const { plater } = useApp.getState();
  if (file.kind === "stl-batch" || file.kind === "step" || file.kind === "model")
    return plater!.sliceWithProfiles(catalog, profiles, request, onStatus);
  return plater
    ? plater.sliceWithProfiles(catalog, profiles, request, onStatus)
    : catalog.sliceWithProfiles(file.bytes, file.name, profiles, request);
}

/**
 * Values of the selected presets as the preset slice composes them (`PresetBundle::full_config`),
 * typed where decoded, for the process tab to show and edit.
 */
export async function presetValues(file: ModelFile, scene: Scene, selection: PresetSelection): Promise<OptionMap> {
  const { selection: profiles, options } = await profileRequest(scene, selection);
  const catalog = await presetCatalog();
  const { plater } = useApp.getState();
  const settings =
    file.kind === "stl-batch" || file.kind === "step" || file.kind === "model" || (plater && scene.format === "3mf")
      ? await plater!.profileSettings(catalog, profiles, options)
      : await catalog.profileSettings(file.bytes, file.name, profiles, options);
  return { ...settings, ...(await decodeOptions(useApp.getState().configDefs!, settings)) };
}

/**
 * The scene as the preset slice places it on the selected printer's bed: an STL centered like
 * one model loaded on an empty plate (Plater.cpp:7149-7160), with the composed config's bed.
 */
export async function placedScene(file: ModelFile, scene: Scene, selection: PresetSelection): Promise<Scene> {
  const { selection: profiles, options } = await profileRequest(scene, selection);
  if (file.kind === "stl-batch" || file.kind === "step" || file.kind === "model")
    return useApp.getState().plater!.scene();
  const catalog = await presetCatalog();
  return catalog.placementScene(file.bytes, file.name, profiles, options);
}
