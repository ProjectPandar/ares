import type { PlaterSession, Scene } from "@ares-slicer/wasm";
import { loadArrangeSettings } from "./arrange";
import { keepNozzleCount } from "./nozzleCount";
import { presetCatalog } from "./presetCatalog";
import { type CatalogSources, profileRequest } from "./presetSlice";
import { slicer } from "./slicer";
import { invalidatedSlices, type ModelFile, type PresetSelection, useApp } from "./store";

/**
 * An STL with complete presets becomes a plater session on the selected printer's bed, centered
 * like one model loaded on an empty plate (Plater.cpp:7149-7160), so it can be moved and sliced
 * per plate; the store keeps it as an STL scene without project settings. Returns the session's
 * scene, whose `settings` are the composed config.
 */
export function openStlSession(
  file: ModelFile,
  scene: Scene,
  selection: PresetSelection,
  sources: CatalogSources,
): Promise<Scene> {
  // The shell places the model for both tabs; the plater keeps the session it holds for the same
  // inputs, as switching tabs reloads nothing upstream.
  const held = openedSession;
  if (held && held.plater === useApp.getState().plater && sameInputs(held, file, selection, sources)) {
    return Promise.resolve(held.placed);
  }
  // A request for the same inputs while they are still opening takes that opening.
  if (inFlight && sameInputs(inFlight, file, selection, sources)) return inFlight.placed;
  const token = ++nextOpening;
  const isCurrent = () => token === nextOpening && useApp.getState().file === file;
  const opening = { file, selection, sources, placed: openSession(file, scene, selection, sources, isCurrent) };
  inFlight = opening;
  // Plater::load_files places a loaded model before the plate is ready to slice; the status waits for
  // the first session of a file.
  useApp.setState({ openingStlSession: openedSession?.file !== file });
  const settled = () => {
    if (inFlight !== opening) return;
    inFlight = null;
    useApp.setState({ openingStlSession: false });
  };
  opening.placed.then(settled, settled);
  stlSessionOpening = opening.placed.catch(() => undefined);
  return opening.placed;
}

type SessionInputs = { file: ModelFile; selection: PresetSelection; sources: CatalogSources };

function sameInputs(held: SessionInputs, file: ModelFile, selection: PresetSelection, sources: CatalogSources) {
  return (
    held.file === file &&
    held.selection === selection &&
    held.sources.vendors === sources.vendors &&
    held.sources.presetImports === sources.presetImports
  );
}

/**
 * The latest STL session opening. The GUI places a model before it can be sliced (Plater::load_files
 * runs on the UI thread); a slice waits for this, so it slices the session the plater ends with. A newer
 * opening replaces that session, and a slice of it is then discarded (`slicePlates`).
 */
let stlSessionOpening: Promise<unknown> = Promise.resolve();
/** The session the plater holds and the inputs it was opened for. */
let openedSession: (SessionInputs & { plater: PlaterSession; placed: Scene }) | null = null;
/** The opening still running and its inputs. */
let inFlight: (SessionInputs & { placed: Promise<Scene> }) | null = null;
let nextOpening = 0;

export function stlSessionOpened(): Promise<unknown> {
  return stlSessionOpening;
}

/** Remembers a plater session created while a model file was imported with presets. */
export function rememberOpenedModelSession(
  file: ModelFile,
  selection: PresetSelection,
  sources: CatalogSources,
  plater: PlaterSession,
  placed: Scene,
) {
  openedSession = { plater, file, selection, sources, placed };
  inFlight = null;
  stlSessionOpening = Promise.resolve();
  useApp.setState({ openingStlSession: false });
}

async function openSession(
  file: ModelFile,
  scene: Scene,
  selection: PresetSelection,
  sources: CatalogSources,
  isCurrent: () => boolean,
): Promise<Scene> {
  const { selection: profiles, options } = await profileRequest(scene, selection);
  const catalog = await presetCatalog();
  const plater =
    file.kind === "stl-batch"
      ? await (file.files.every(({ name }) => /\.stl$/i.test(name))
          ? slicer.createPlaterSessionFromStlFilesWithProfiles(file.files, file.choices, catalog, profiles, options)
          : slicer.createPlaterSessionFromModelFilesWithProfiles(file.files, file.choices, catalog, profiles, options))
      : file.kind === "step"
        ? await slicer.createPlaterSessionFromStepWithProfiles(
            file.bytes,
            file.name,
            file.options,
            catalog,
            profiles,
            options,
          )
        : file.kind === "model"
          ? await slicer.createPlaterSessionFromModelFileWithProfiles(
              file.bytes,
              file.name,
              file.decisions,
              catalog,
              profiles,
              options,
            )
          : await slicer.createPlaterSessionWithProfiles(file.bytes, file.name, catalog, profiles, options);
  let placed: Scene;
  try {
    await plater.setInstalledVendors(catalog);
    const held = openedSession;
    if (isCurrent() && held?.file === file && useApp.getState().plater === held.plater) {
      await plater.inheritPurgeMode(held.plater);
    }
    placed = await plater.scene();
  } catch (error) {
    void plater.free();
    throw error;
  }
  if (!isCurrent()) {
    void plater.free();
    return placed;
  }
  const previous = useApp.getState().plater;
  useApp.setState(({ slice }) => ({
    plater,
    scene: { ...placed, format: scene.format, settings: null },
    currentPlate: 0,
    arrange: null,
    ...invalidatedSlices(slice),
  }));
  openedSession = { plater, file, selection, sources, placed };
  await loadArrangeSettings(plater);
  // A model load or a preset change keeps the edited printer's nozzle stats.
  await keepNozzleCount(plater, previous);
  void previous?.free();
  return placed;
}
