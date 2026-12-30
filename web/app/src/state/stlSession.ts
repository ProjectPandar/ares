import type { Scene } from "@ares-slicer/wasm";
import { loadArrangeSettings } from "./arrange";
import { keepNozzleCount } from "./nozzleCount";
import { presetCatalog } from "./presetCatalog";
import { profileRequest } from "./presetSlice";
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
  sources?: { vendors: readonly string[]; presetImports: readonly unknown[] },
): Promise<Scene> {
  void sources;
  const token = ++nextOpening;
  const isCurrent = () => token === nextOpening && useApp.getState().file === file;
  // Plater::load_files places a loaded model before the plate is ready to slice; the status waits for
  // the first session of a file.
  useApp.setState({ openingStlSession: true });
  const opening = openSession(file, scene, selection, isCurrent);
  stlSessionOpening = opening
    .catch(() => undefined)
    .finally(() => {
      if (useApp.getState().openingStlSession) useApp.setState({ openingStlSession: false });
    });
  return opening;
}

/**
 * The latest STL session opening. The GUI places a model before it can be sliced (Plater::load_files
 * runs on the UI thread); a slice waits for this, so it slices the session the plater ends with. A newer
 * opening replaces that session, and a slice of it is then discarded (`slicePlates`).
 */
let stlSessionOpening: Promise<unknown> = Promise.resolve();
/** The session the plater holds and the inputs it was opened for. */
let nextOpening = 0;

export function stlSessionOpened(): Promise<unknown> {
  return stlSessionOpening;
}

/** Remembers a plater session created while a model file was imported with presets. */
export function rememberOpenedModelSession() {
  stlSessionOpening = Promise.resolve();
  useApp.setState({ openingStlSession: false });
}

async function openSession(
  file: ModelFile,
  scene: Scene,
  selection: PresetSelection,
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
  await loadArrangeSettings(plater);
  // A model load or a preset change keeps the edited printer's nozzle stats.
  await keepNozzleCount(plater, previous);
  void previous?.free();
  return placed;
}
