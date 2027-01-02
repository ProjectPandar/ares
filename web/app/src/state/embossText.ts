import type {
  PlaterEditScene,
  PlaterSession,
  TextEmbossStyle,
  TextVolumeSettings,
  TextVolumeType,
} from "@ares-slicer/wasm";
import {
  DEFAULT_EMBOSS_FONT,
  STATIC_FONTS,
  applyMetadata,
  defaultProp,
  embossFontLabel,
  ensureEmbossFont,
} from "./embossFonts";
import { applyRefreshed } from "./platerOps";
import { useApp } from "./store";
import { discardSnapshot, structuralEdit, takeSnapshot } from "./undoRedo";

/** `is_text_empty` (`GLGizmoEmboss.cpp:1439-1440`). */
export function isEmbossTextEmpty(text: string) {
  return text.length === 0 || /^[ \n\t\r]*$/.test(text);
}

export function defaultEmbossStyle(fontPath = DEFAULT_EMBOSS_FONT): TextEmbossStyle {
  const metadata = STATIC_FONTS.find((font) => font.path === fontPath)?.metadata ?? STATIC_FONTS[0].metadata;
  return {
    name: embossFontLabel(fontPath),
    path: fontPath,
    kind: "filePath",
    prop: defaultProp(metadata),
  };
}

export function defaultEmbossSettings(fontPath = DEFAULT_EMBOSS_FONT): TextVolumeSettings {
  return { text: "Embossed text", style: defaultEmbossStyle(fontPath), depth: 1 };
}

export function isDefaultEmbossStyle(style: TextEmbossStyle, depth: number) {
  const fallback = defaultEmbossStyle(DEFAULT_EMBOSS_FONT);
  return depth === 1 && JSON.stringify(style) === JSON.stringify(fallback);
}

export interface EmbossTarget {
  objectId: number;
  volumeId: number;
}

/** Looks up the current scene indices of an edited text/SVG volume by its stable ids. */
export function resolveEmbossTarget(
  target: EmbossTarget,
  scene = useApp.getState().scene,
): { object: number; volume: number } | null {
  if (!scene) return null;
  const object = scene.objects.findIndex(({ id }) => id === target.objectId);
  if (object < 0) return null;
  const volume = scene.objects[object].volumes.findIndex(({ id }) => id === target.volumeId);
  return volume >= 0 ? { object, volume } : null;
}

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

/** The loaded default font, resolved without adding it to the model. */
export async function ensureDefaultEmbossFont(plater: PlaterSession): Promise<TextVolumeSettings> {
  const settings = defaultEmbossSettings();
  const resolved = await ensureEmbossFont(plater, settings.style);
  if (!resolved) throw new Error(`UnknownFont: ${DEFAULT_EMBOSS_FONT}`);
  return { ...settings, style: resolved.style };
}

/** `EmbossJob.cpp:1063-1180`: Add text object, snapshot "Add Emboss text object". */
export async function addEmbossObject(settings: TextVolumeSettings): Promise<EmbossTarget | null> {
  const { plater, scene } = useApp.getState();
  if (!plater) return null;
  const previous = new Set(scene?.objects.map(({ id }) => id) ?? []);
  takeSnapshot("Add Emboss text object");
  try {
    const layout = await structuralEdit(plater.addTextObject(settings));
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

/** `EmbossJob.cpp:1138-1176`: add a text part/negative/modifier to object; snapshot "Add Emboss text Volume". */
export async function addEmbossVolume(
  objectId: number,
  volumeType: TextVolumeType,
  settings: TextVolumeSettings,
): Promise<EmbossTarget | null> {
  const { plater, scene } = useApp.getState();
  if (!plater || !scene) return null;
  const object = scene.objects.findIndex(({ id }) => id === objectId);
  if (object < 0) return null;
  const previousVolumes = new Set(scene.objects[object].volumes.map(({ id }) => id));
  takeSnapshot("Add Emboss text Volume");
  try {
    const layout = await structuralEdit(plater.addTextVolume(object, volumeType, settings));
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

/** `GLGizmoEmboss::on_shortcut_key` (`:395-409`) / toolbar / menu opening. */
export async function activateEmboss(plater: PlaterSession): Promise<EmbossTarget | null> {
  const state = useApp.getState();
  const scene = state.scene;
  if (!scene) return null;
  const selection = state.filamentSelection;
  let object = -1;
  let volume = -1;
  if (selection.length === 1) {
    object = scene.objects.findIndex(({ id }) => id === selection[0].object);
    if (object >= 0 && selection[0].volume !== undefined)
      volume = scene.objects[object].volumes.findIndex(({ id }) => id === selection[0].volume);
  }
  if (object < 0 && state.selectedObject !== null)
    object = scene.objects.findIndex(({ id }) => id === state.selectedObject);
  if (object < 0) {
    const settings = await ensureDefaultEmbossFont(plater);
    return addEmbossObject(settings);
  }
  const item = scene.objects[object];
  if (item.isCut) return null;
  if (volume < 0 && item.volumes.length === 1) volume = 0;
  if (volume >= 0) {
    const stored = await plater.textVolumeSettings(object, volume);
    if (stored) {
      const target = { objectId: item.id, volumeId: item.volumes[volume].id };
      selectVolume(target.objectId, target.volumeId);
      return target;
    }
  }
  const settings = await ensureDefaultEmbossFont(plater);
  return addEmbossVolume(item.id, "ModelPart", settings);
}

/** Menu "Add part / Add negative part / Add modifier > Text" without a position. */
export async function addEmbossVolumeFromMenu(
  objectId: number,
  volumeType: TextVolumeType,
): Promise<EmbossTarget | null> {
  const { plater } = useApp.getState();
  if (!plater) return null;
  return addEmbossVolume(objectId, volumeType, await ensureDefaultEmbossFont(plater));
}

/** Menu "Text" without a selection. */
export async function addEmbossObjectFromMenu(): Promise<EmbossTarget | null> {
  const { plater } = useApp.getState();
  if (!plater) return null;
  return addEmbossObject(await ensureDefaultEmbossFont(plater));
}

/** `EmbossJob.cpp:341-415,1190-1200`: update one text volume; snapshot "Emboss attribute change". */
export async function updateEmbossVolume(target: EmbossTarget, settings: TextVolumeSettings) {
  const { plater } = useApp.getState();
  if (!plater) return false;
  const indices = resolveEmbossTarget(target);
  if (!indices) return false;
  takeSnapshot("Emboss attribute change");
  try {
    const layout = await structuralEdit(plater.updateTextVolume(indices.object, indices.volume, settings));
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

/** `GLGizmoEmboss.cpp:3024-3068`: snapshot "Text move"; flat moves the volume, per-glyph re-projects. */
export async function setEmbossFromSurface(target: EmbossTarget, distance: number | null, previous: number | null) {
  const { plater } = useApp.getState();
  if (!plater) return false;
  const indices = resolveEmbossTarget(target);
  if (!indices) return false;
  takeSnapshot("Text move");
  try {
    const layout = await structuralEdit(
      plater.setTextVolumeFromSurface(indices.object, indices.volume, distance, previous),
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

/** `draw_model_type` (`:2030-2112`): snapshot "Change Text Type" and keep the same volume. */
export async function changeEmbossOperation(
  target: EmbossTarget,
  volumeType: TextVolumeType,
): Promise<EmbossTarget | null> {
  const { plater } = useApp.getState();
  if (!plater) return null;
  const indices = resolveEmbossTarget(target);
  if (!indices) return null;
  takeSnapshot("Change Text Type");
  try {
    const layout = await structuralEdit(plater.setTextVolumeType(indices.object, indices.volume, volumeType));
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

/** Deletion of an empty text volume (`close()` on a 3D-view click, `GLGizmoEmboss.cpp:656-741,1468-1487`). */
export async function deleteEmptyEmbossVolume(target: EmbossTarget, text: string): Promise<boolean> {
  if (!isEmbossTextEmpty(text)) return false;
  const { plater } = useApp.getState();
  if (!plater) return false;
  const indices = resolveEmbossTarget(target);
  if (!indices) return false;
  takeSnapshot("Delete");
  try {
    const layout = await structuralEdit(plater.closeTextVolume(indices.object, indices.volume, text));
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

/** Re-embossed settings with a selected font's metadata; used after choosing/adding a font. */
export function withFontStyle(
  settings: TextVolumeSettings,
  resolved: {
    path: string;
    metadata: Parameters<typeof applyMetadata>[1];
  },
): TextVolumeSettings {
  const style = applyMetadata(
    { ...settings.style, path: resolved.path, kind: "filePath", name: embossFontLabel(resolved.path) },
    resolved.metadata,
  );
  return { ...settings, style };
}
