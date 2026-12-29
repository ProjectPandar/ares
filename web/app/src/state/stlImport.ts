import type { PlaterSession, StlImportOptions } from "@ares-slicer/wasm";
import { loadArrangeSettings } from "./arrange";
import { beginSessionImport, handOffPreviousSession } from "./importSession";
import { filamentPicksCommitted, installVendors, sessionRestored, updateCompatible } from "./presets";
import { updatePrinterPanel } from "./printer";
import { slicer } from "./slicer";
import { modelFileFormatFromName } from "./modelFiles";
import { useApp } from "./store";

/** Replace the loaded project only after every STL has loaded into the core model. */
export async function importStlFiles(picked: File[], choices: StlImportOptions) {
  const isCurrent = beginSessionImport();
  useApp.setState({ loadingFile: true, loadError: undefined, loadWarning: undefined, saveError: undefined });
  let candidate: PlaterSession | undefined;
  try {
    const files = await Promise.all(
      picked.map(async (file) => ({ name: file.name, bytes: new Uint8Array(await file.arrayBuffer()) })),
    );
    await sessionRestored;
    // A pending filament pick commits before the load reads the selection, as its event ends before this one.
    await filamentPicksCommitted();
    if (!isCurrent()) return;
    candidate = files.every(({ name }) => /\.stl$/i.test(name))
      ? await slicer.createPlaterSessionFromStlFiles(files, choices)
      : await slicer.createPlaterSessionFromModelFiles(files, choices);
    if (!isCurrent()) return;
    await installVendors(candidate);
    const scene = await candidate.scene();
    if (!isCurrent()) return;
    const format = modelFileFormatFromName(files[0].name);
    const previous = useApp.getState().plater;
    const plater = candidate;
    useApp.setState({
      file: { kind: "stl-batch", name: files[0].name, files, choices },
      scene: { ...scene, format, settings: null },
      plater,
      currentPlate: 0,
      arrange: null,
      arrangeError: undefined,
      plateSlices: {},
      plateErrors: {},
      typedSettings: null,
      selectedObject: null,
      selectedInstance: null,
      filamentSelection: [],
      optionJump: null,
      overrides: {},
      slice: { status: "idle" },
      loadWarning: undefined,
      openingStlSession: false,
    });
    candidate = undefined;
    // A model load keeps the edited printer's nozzle stats.
    await handOffPreviousSession(plater, previous, true);
    if (!isCurrent()) return;
    await loadArrangeSettings(plater);
    if (!isCurrent()) return;
    if (useApp.getState().presetSelection) await updateCompatible();
    else await updatePrinterPanel();
  } catch (error) {
    if (isCurrent()) useApp.setState({ loadError: (error as Error).message });
  } finally {
    void candidate?.free();
    if (isCurrent()) useApp.setState({ loadingFile: false });
  }
}
