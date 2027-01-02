import type { PlaterEditScene, PlaterSession, SvgMirrorAxis, SvgVolumeType, SvgVolumeUpdate } from "@ares-slicer/wasm";
import { resolveEmbossTarget, type EmbossTarget } from "./embossText";
import { applyRefreshed } from "./platerOps";
import { useApp } from "./store";
import { discardSnapshot, structuralEdit, takeSnapshot } from "./undoRedo";

export type SvgTarget = EmbossTarget;

function refresh(plater: PlaterSession, edit: PlaterEditScene) {
  return applyRefreshed(plater, edit, useApp.getState().currentPlate);
}

function selectVolume(objectId: number, volumeId: number) {
  useApp.setState({
    selectedObject: objectId,
    selectedInstance: 0,
    filamentSelection: [{ object: objectId, volume: volumeId, instance: 0 }],
  });
}

async function bytesOf(file: File) {
  return new Uint8Array(await file.arrayBuffer());
}

/** `GLGizmoSVG.cpp:2118-2141`: basename without the `.svg` suffix, or `Unknown filename`. */
export function svgFileName(path: string, pathIn3mf: string) {
  const source = path || pathIn3mf;
  const name = source.split(/[/\\]/).pop() ?? "";
  const stem = name.replace(/\.svg$/i, "");
  return stem || "Unknown filename";
}

/** `EmbossJob.cpp:1063-1180`: Add SVG object, snapshot `Add Emboss text object`. */
export async function addSvgObject(file: File): Promise<SvgTarget | null> {
  const { plater, scene } = useApp.getState();
  if (!plater) return null;
  const data = await bytesOf(file);
  const previous = new Set(scene?.objects.map(({ id }) => id) ?? []);
  takeSnapshot("Add Emboss text object");
  try {
    const layout = await structuralEdit(plater.addSvgObject(data, file.name));
    const refreshed = await refresh(plater, layout);
    if (!refreshed) {
      await discardSnapshot();
      return null;
    }
    const object = refreshed.objects.findIndex(({ id }) => !previous.has(id));
    const item = refreshed.objects[object];
    const volume = item?.volumes.length ? 0 : -1;
    if (!item || volume < 0) {
      await discardSnapshot();
      return null;
    }
    const target = { objectId: item.id, volumeId: item.volumes[volume].id };
    selectVolume(target.objectId, target.volumeId);
    return target;
  } catch (error) {
    await discardSnapshot();
    throw error;
  }
}

/** `EmbossJob.cpp:1138-1176`: Add SVG part/negative/modifier, snapshot `Add Emboss text Volume`. */
export async function addSvgVolume(objectId: number, volumeType: SvgVolumeType, file: File): Promise<SvgTarget | null> {
  const { plater, scene } = useApp.getState();
  if (!plater || !scene) return null;
  const object = scene.objects.findIndex(({ id }) => id === objectId);
  if (object < 0) return null;
  const data = await bytesOf(file);
  const previousVolumes = new Set(scene.objects[object].volumes.map(({ id }) => id));
  takeSnapshot("Add Emboss text Volume");
  try {
    const layout = await structuralEdit(plater.addSvgVolume(object, volumeType, data, file.name));
    const refreshed = await refresh(plater, layout);
    if (!refreshed) {
      await discardSnapshot();
      return null;
    }
    const index = refreshed.objects.findIndex(({ id }) => id === objectId);
    const item = refreshed.objects[index];
    const volume = item ? item.volumes.findIndex(({ id }) => !previousVolumes.has(id)) : -1;
    if (!item || volume < 0) {
      await discardSnapshot();
      return null;
    }
    const target = { objectId: item.id, volumeId: item.volumes[volume].id };
    selectVolume(target.objectId, target.volumeId);
    return target;
  } catch (error) {
    await discardSnapshot();
    throw error;
  }
}

/** `GLGizmoSVG::draw_depth` / `draw_size`: snapshot `Emboss attribute change`. */
export async function updateSvgVolume(target: SvgTarget, update: SvgVolumeUpdate) {
  const { plater } = useApp.getState();
  if (!plater) return false;
  const indices = resolveEmbossTarget(target);
  if (!indices) return false;
  takeSnapshot("Emboss attribute change");
  try {
    const layout = await structuralEdit(plater.updateSvgVolume(indices.object, indices.volume, update));
    if (!(await refresh(plater, layout))) {
      await discardSnapshot();
      return false;
    }
    return true;
  } catch (error) {
    await discardSnapshot();
    throw error;
  }
}

/** `Change file…` (`GLGizmoSVG.cpp:1537-1547,1655-1665`). */
export async function changeSvgFile(target: SvgTarget, file: File) {
  const { plater } = useApp.getState();
  if (!plater) return false;
  const indices = resolveEmbossTarget(target);
  if (!indices) return false;
  const data = await bytesOf(file);
  takeSnapshot("Emboss attribute change");
  try {
    const layout = await structuralEdit(plater.changeSvgFile(indices.object, indices.volume, data, file.name));
    if (!(await refresh(plater, layout))) {
      await discardSnapshot();
      return false;
    }
    return true;
  } catch (error) {
    await discardSnapshot();
    throw error;
  }
}

/** `Forget the file path` (`GLGizmoSVG.cpp:1549-1565`). */
export async function forgetSvgPath(target: SvgTarget) {
  const { plater } = useApp.getState();
  if (!plater) return;
  const indices = resolveEmbossTarget(target);
  if (!indices) return;
  takeSnapshot("Emboss attribute change");
  try {
    const layout = await structuralEdit(plater.forgetSvgPath(indices.object, indices.volume));
    if (!(await refresh(plater, layout))) await discardSnapshot();
  } catch (error) {
    await discardSnapshot();
    throw error;
  }
}

/** `Save as…` (`GLGizmoSVG.cpp:1597-1629`): keep bytes, store the downloaded name. */
export async function saveSvgAs(target: SvgTarget, path: string) {
  const { plater } = useApp.getState();
  if (!plater) return;
  const indices = resolveEmbossTarget(target);
  if (!indices) return;
  takeSnapshot("Emboss attribute change");
  try {
    const layout = await structuralEdit(plater.saveSvgAs(indices.object, indices.volume, path));
    if (!(await refresh(plater, layout))) await discardSnapshot();
  } catch (error) {
    await discardSnapshot();
    throw error;
  }
}

/** `Bake` (`GLGizmoSVG.cpp:1589-1591`): mesh stays, volume stops being SVG. */
export async function bakeSvgVolume(target: SvgTarget) {
  const { plater } = useApp.getState();
  if (!plater) return false;
  const indices = resolveEmbossTarget(target);
  if (!indices) return false;
  takeSnapshot("Emboss attribute change");
  try {
    const layout = await structuralEdit(plater.bakeSvgVolume(indices.object, indices.volume));
    const refreshed = await refresh(plater, layout);
    if (!refreshed) {
      await discardSnapshot();
      return false;
    }
    const remaining = refreshed.objects.find(({ id }) => id === target.objectId);
    if (remaining) {
      useApp.setState({
        selectedObject: remaining.id,
        selectedInstance: 0,
        filamentSelection: [{ object: remaining.id }],
      });
    } else {
      useApp.setState({ selectedObject: null, selectedInstance: null, filamentSelection: [] });
    }
    return true;
  } catch (error) {
    await discardSnapshot();
    throw error;
  }
}

/** `draw_mirroring` (`GLGizmoSVG.cpp:1989-2028`): snapshot `Set Mirror`. */
export async function mirrorSvgVolume(target: SvgTarget, axis: SvgMirrorAxis) {
  const { plater } = useApp.getState();
  if (!plater) return;
  const indices = resolveEmbossTarget(target);
  if (!indices) return;
  takeSnapshot("Set Mirror");
  try {
    const layout = await structuralEdit(plater.mirrorSvgVolume(indices.object, indices.volume, axis));
    if (!(await refresh(plater, layout))) await discardSnapshot();
  } catch (error) {
    await discardSnapshot();
    throw error;
  }
}

/** `draw_distance` (`GLGizmoSVG.cpp:1870-1925`): snapshot `SVG move`. */
export async function setSvgFromSurface(target: SvgTarget, distance: number | null, previous: number | null) {
  const { plater } = useApp.getState();
  if (!plater) return false;
  const indices = resolveEmbossTarget(target);
  if (!indices) return false;
  takeSnapshot("SVG move");
  try {
    const layout = await structuralEdit(
      plater.setSvgVolumeFromSurface(indices.object, indices.volume, distance, previous),
    );
    if (!(await refresh(plater, layout))) {
      await discardSnapshot();
      return false;
    }
    return true;
  } catch (error) {
    await discardSnapshot();
    throw error;
  }
}

/** `draw_model_type` (`GLGizmoSVG.cpp:2030-2113`): snapshot `Change SVG Type`, same volume. */
export async function changeSvgOperation(target: SvgTarget, volumeType: SvgVolumeType): Promise<SvgTarget | null> {
  const { plater } = useApp.getState();
  if (!plater) return null;
  const indices = resolveEmbossTarget(target);
  if (!indices) return null;
  takeSnapshot("Change SVG Type");
  try {
    const layout = await structuralEdit(plater.setSvgVolumeType(indices.object, indices.volume, volumeType));
    const refreshed = await refresh(plater, layout);
    if (!refreshed) {
      await discardSnapshot();
      return null;
    }
    const object = refreshed.objects.findIndex(({ id }) => id === target.objectId);
    const item = refreshed.objects[object];
    const volume = item ? item.volumes.findIndex(({ id }) => id === target.volumeId) : -1;
    if (!item || volume < 0) {
      await discardSnapshot();
      return null;
    }
    const next = { objectId: item.id, volumeId: item.volumes[volume].id };
    selectVolume(next.objectId, next.volumeId);
    return next;
  } catch (error) {
    await discardSnapshot();
    throw error;
  }
}
