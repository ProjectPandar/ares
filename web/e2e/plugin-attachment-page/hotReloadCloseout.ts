import type { AresSlicer, ProjectSessionSliceResult, SliceResult, Toolpaths } from "@ares-slicer/wasm";

type Overrides = Record<string, string | string[]>;
export interface CloseoutRequest {
  project: number[];
  overrides: { modeSeven: Overrides; modeEight: Overrides; height: Overrides; cleared: Overrides };
  declarationJson: string;
  guests: { scoped: number[]; trap: number[] };
}

const bytes = (output: SliceResult) => Array.from(output.gcode);
const record = ({ output, ...metadata }: ProjectSessionSliceResult) => ({ ...metadata, gcode: bytes(output) });

async function digest(array: Uint32Array<ArrayBuffer> | Float32Array<ArrayBuffer>) {
  const data = new Uint8Array(array.buffer, array.byteOffset, array.byteLength);
  const hash = await crypto.subtle.digest("SHA-256", data);
  return {
    count: array.length,
    sha256: Array.from(new Uint8Array(hash), (byte) => byte.toString(16).padStart(2, "0")).join(""),
  };
}

function toolpaths(output: SliceResult): Toolpaths {
  if (!output.toolpaths) throw new Error("expected G-code viewer data");
  return output.toolpaths;
}

async function viewer(output: SliceResult) {
  const paths = toolpaths(output);
  return {
    vertexCount: paths.vertexCount,
    ids: await digest(paths.ids),
    layerZs: await digest(paths.layerZs),
    positions: await digest(paths.segmentPositions),
  };
}

async function moveLines(slicer: AresSlicer, output: SliceResult) {
  const slider = await slicer.movesSlider([0, 0], 0xffffffff, toolpaths(output).visibleOptions);
  return digest(slider.gcodeIds);
}

export async function exerciseHotReloadCloseout(slicer: AresSlicer, request: CloseoutRequest) {
  const input = new Uint8Array(request.project);
  const options = { catalogJson: '{"vendors":[],"imports":[]}' };
  const { overrides, guests, declarationJson } = request;
  const resident = await slicer.openProjectSliceSession(input, 1, options);
  const attach = (guest: number[]) => resident.replaceGCodePlugin({ wasm: new Uint8Array(guest), declarationJson });
  try {
    const initial = await attach(guests.scoped);
    const modeSeven = await resident.slice(overrides.modeSeven);
    const modeEight = await resident.slice(overrides.modeEight);
    const height = await resident.slice(overrides.height);
    const editedViewer = await viewer(height.output);
    const beforeTrap = await moveLines(slicer, height.output);

    await attach(guests.trap);
    const trapped = await resident.slice(overrides.height).then(
      () => null,
      (error: unknown) => String(error),
    );
    const afterTrap = await moveLines(slicer, height.output);

    const detached = await resident.replaceGCodePlugin(null);
    const restored = await resident.slice(overrides.cleared);
    const restoredViewer = await viewer(restored.output);
    const restoredLines = await moveLines(slicer, restored.output);

    await attach(guests.scoped);
    const unselected = await resident.slice(overrides.cleared);
    await resident.replaceGCodePlugin(null);
    const compatibleDetach = await resident.slice(overrides.cleared);
    const compatibleViewer = await viewer(compatibleDetach.output);

    // One-shot references also publish viewer state, so take them after the resident probes.
    const refSeven = bytes(await slicer.sliceProject(input, 1, overrides.modeSeven, options));
    const refEight = bytes(await slicer.sliceProject(input, 1, overrides.modeEight, options));
    const refHeight = await slicer.sliceProject(input, 1, overrides.height, options);
    const uneditedHeightLines = await moveLines(slicer, refHeight);
    const reference = await slicer.sliceProject(input, 1, overrides.cleared, options);
    return {
      initial,
      detached,
      modeSeven: record(modeSeven),
      modeEight: record(modeEight),
      height: record(height),
      restored: record(restored),
      unselected: record(unselected),
      compatibleDetach: record(compatibleDetach),
      viewers: {
        editedViewer,
        modeEightLayerZs: await digest(toolpaths(modeEight.output).layerZs),
        beforeTrap,
        afterTrap,
        uneditedHeightLines,
        restoredViewer,
        restoredLines,
        compatibleViewer,
        pristineViewer: await viewer(reference),
        pristineLines: await moveLines(slicer, reference),
      },
      trapped,
      refs: { modeSeven: refSeven, modeEight: refEight, height: bytes(refHeight), unattached: bytes(reference) },
    };
  } finally {
    await resident.close();
  }
}
