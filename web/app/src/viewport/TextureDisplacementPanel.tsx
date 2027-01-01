import type { SceneObject, TextureLayerJson, TextureOptionsJson } from "@ares-slicer/wasm";
import { DragNumberField, LayerPicker } from "./texturePanelParts";
import { LayerCard } from "./texture/LayerCard";
import { TextureFooter } from "./texture/TextureFooter";
import { LayerRow } from "./texture/LayerRow";
import { type DragEvent, useEffect, useId, useRef, useState } from "react";
import {
  bakeTextureDisplacement,
  beginTextureFieldEdit,
  eraseWholeTexture,
  kickTexturePreview,
  openTexturePanel,
  refreshTextureHeight,
  refreshTextureState,
  releaseTexturePanel,
  requestTexturePreview,
  selectWholeTexture,
  stopTextureBake,
  updateTextureLayer,
  updateTextureOptions,
  captureTextureView,
  selectTextureVisibleFaces,
} from "../state/textureDisplacement";
import { useTextureBrush, useTexturePanel } from "../state/texturePanelState";
import {
  addTextureLayerAction,
  moveTextureLayerAction,
  removeTextureLayerAction,
  selectTextureLayer,
} from "../state/textureLayers";
import { useApp } from "../state/store";
import { showToolError } from "../state/toolError";
import { OrcaIcon } from "../shell/icons";
import { DEFAULT_TEXTURE_PICTURE } from "./texturePictures";
import { usePaintTool } from "./usePaintTool";
import "./textureDisplacement.css";

/** GLGizmoTextureDisplacement's Standard panel, first vertical slice. */
export function TextureDisplacementPanel({ object, onClose }: { object: SceneObject; onClose: () => void }) {
  const titleId = useId();
  const {
    layers,
    activeSlot,
    pictureUrl,
    pictures,
    layerHasColor,
    options,
    loading,
    baking,
    progress,
    view,
    auto,
    previewKick,
  } = useTexturePanel();
  const brush = useTextureBrush();
  const slicing = useApp((state) => state.slice.status === "slicing");
  const scene = useApp((state) => state.scene);
  const [pickerSlot, setPickerSlot] = useState<number | null>(null);
  const [expanded, setExpanded] = useState<Record<number, boolean>>({});
  const optionsDirty = useRef(false);
  usePaintTool(object.id, "texture", onClose, activeSlot);
  useEffect(() => {
    void openTexturePanel(object.id).catch(showToolError);
    return () => releaseTexturePanel();
  }, [object.id]);
  useEffect(() => {
    if (!scene || loading || useTexturePanel.getState().object !== object.id) return;
    let cancelled = false;
    const requestKick = previewKick;
    const run = async () => {
      await refreshTextureState(object.id);
      if (cancelled || previewKick !== requestKick || useTexturePanel.getState().activeSlot !== activeSlot) return;
      const state = useTexturePanel.getState();
      if (!state.auto && state.holdPreview) return;
      await requestTexturePreview(object.id);
    };
    void run().catch(showToolError);
    return () => {
      cancelled = true;
    };
  }, [scene, object.id, activeSlot, loading, previewKick]);
  const activeLayer = layers.find((candidate) => candidate.slot === activeSlot) ?? layers[0];
  useEffect(() => {
    if (view !== "fast") return;
    if (!pictureUrl) {
      useTexturePanel.setState({ height: null });
      return;
    }
    void refreshTextureHeight(object.id, activeSlot, activeLayer?.color_enabled === true).catch(showToolError);
  }, [view, object.id, activeSlot, pictureUrl, activeLayer?.color_enabled]);
  const layer = activeLayer;
  const orderedLayers = [...layers].sort((a, b) => a.slot - b.slot);
  const layerIndex = layer ? orderedLayers.findIndex((candidate) => candidate.slot === layer.slot) : -1;
  const painted = object.texturePainted?.[layer?.slot ?? activeSlot] ?? false;
  const run = (work: Promise<unknown>) => void work.catch(showToolError);
  const patch = (change: Partial<TextureLayerJson>) => {
    if (!layer) return;
    if (change.projection_method === 4) {
      run(captureTextureView(object.id, layer.slot, true));
      return;
    }
    const next = { ...layer, ...change };
    if (useTexturePanel.getState().holdPreview) {
      useTexturePanel.setState(({ layers: currentLayers }) => ({
        layers: currentLayers.map((candidate) => (candidate.slot === next.slot ? next : candidate)),
      }));
      return;
    }
    run(updateTextureLayer(object.id, next));
  };
  const patchOptions = (change: Partial<TextureOptionsJson>) => {
    if (!options) return;
    const next = { ...options, ...change };
    if (useTexturePanel.getState().holdPreview) {
      optionsDirty.current = true;
      useTexturePanel.setState({ options: next });
      return;
    }
    run(updateTextureOptions(object.id, next));
  };
  const releaseField = () => {
    const state = useTexturePanel.getState();
    if (!state.holdPreview) return;
    useTexturePanel.setState({ holdPreview: false });
    const current = state.layers.find((candidate) => candidate.slot === state.activeSlot) ?? state.layers[0];
    if (current) run(updateTextureLayer(object.id, current));
    if (optionsDirty.current && state.options) {
      optionsDirty.current = false;
      run(updateTextureOptions(object.id, state.options));
    }
  };
  const pick = (slot: number) => {
    if (slot !== activeSlot) run(selectTextureLayer(object.id, slot));
    setPickerSlot(slot);
  };
  const startDrag = (event: DragEvent, slot: number) => {
    event.dataTransfer.setData("text/plain", String(slot));
    event.dataTransfer.effectAllowed = "move";
  };
  const dropOn = (event: DragEvent, targetSlot: number) => {
    event.preventDefault();
    const from = Number(event.dataTransfer.getData("text/plain"));
    const fromIndex = orderedLayers.findIndex((candidate) => candidate.slot === from);
    const targetIndex = orderedLayers.findIndex((candidate) => candidate.slot === targetSlot);
    if (!Number.isInteger(from) || fromIndex < 0 || targetIndex < 0 || fromIndex === targetIndex) return;
    run(moveTextureLayerAction(object.id, from, targetIndex + (fromIndex < targetIndex ? 1 : 0)));
  };
  const physicalFilaments = scene?.filamentSlots?.slots.filter((slot) => !slot.isMixed).length ?? 0;
  const baseFacets = object.volumes
    .filter((volume) => volume.type === "ModelPart")
    .reduce((sum, volume) => sum + volume.indexCount / 3, 0);
  const baseK = Math.trunc((baseFacets + 500) / 1000);
  const baseCount = baseK > 0 ? `${baseK} k` : String(baseFacets);
  const baseN = baseK > 0 ? baseK * 1000 : baseFacets;
  let note = `${baseN === 1 ? `Model: ${baseCount} triangle` : `Model: ${baseCount} triangles`} - the bake refines to the resolution above, up to its budget`;
  if (object.texturePainted?.some(Boolean) && layers.length > 0) {
    const skipped = layers
      .filter((candidate) => !object.texturePainted?.[candidate.slot])
      .map((candidate) => candidate.name || "Untitled");
    if (skipped.length > 2) note += `, ${skipped.length} layers not painted, skipped`;
    else if (skipped.length === 2) note += `, ${skipped[0]}, ${skipped[1]} not painted, skipped`;
    else if (skipped.length === 1) note += `, ${skipped[0]} not painted, skipped`;
  }
  return (
    <section className="popup color-painting texture-displacement" aria-labelledby={titleId}>
      <header className="dialog-header">
        <div className="dialog-heading">
          <h1 id={titleId}>Texture displacement</h1>
        </div>
      </header>
      <div className="dialog-body">
        <div className="texture-scroll">
          <div className="texture-row texture-row-paint">
            <span className="paint-label">Paint</span>
            {layer && <span className="texture-into">into {layer.name || "this layer"}</span>}
            <div className="paint-tools" role="group" aria-label="Paint mode">
              <button
                type="button"
                className="paint-tool"
                aria-label="Paint"
                aria-pressed={!brush.eraseMode}
                title="Paint - add the active layer where you click or drag. The right button erases, and so does holding Shift."
                onClick={() => useTextureBrush.setState({ eraseMode: false })}
              >
                <OrcaIcon name="texture_displacement_add" size={16} />
              </button>
              <button
                type="button"
                className="paint-tool"
                aria-label="Erase"
                aria-pressed={brush.eraseMode}
                title="Erase - remove the active layer where you click or drag. The right button paints."
                onClick={() => useTextureBrush.setState({ eraseMode: true })}
              >
                <OrcaIcon name="texture_displacement_add_negative" size={16} />
              </button>
            </div>
          </div>
          <div className="texture-row texture-row-tools">
            <button
              type="button"
              className="paint-tool"
              aria-label="Brush"
              aria-pressed={brush.paintTool === "brush"}
              title="Brush - paint over the surface by dragging"
              onClick={() => useTextureBrush.setState({ paintTool: "brush" })}
            >
              <OrcaIcon name="texture_displacement_brush" size={16} />
            </button>
            <button
              type="button"
              className="paint-tool"
              aria-label="Face"
              aria-pressed={brush.paintTool === "face"}
              title="Face - click individual triangles"
              onClick={() => useTextureBrush.setState({ paintTool: "face" })}
            >
              <OrcaIcon name="texture_displacement_face" size={16} />
            </button>
            <button
              type="button"
              className="paint-tool"
              aria-label="Connected area"
              aria-pressed={brush.paintTool === "area"}
              title="Connected area - flood-fill the region reachable without crossing an edge sharper than the angle threshold"
              onClick={() => useTextureBrush.setState({ paintTool: "area" })}
            >
              <OrcaIcon name="texture_displacement_connected_area" size={16} />
            </button>
            <button
              type="button"
              className="paint-tool"
              aria-label="Select whole model"
              title="Select whole model - paint every face of the model with the active layer"
              disabled={!layer || baking}
              onClick={() => layer && run(selectWholeTexture(object.id, layer.slot))}
            >
              <OrcaIcon name="texture_displacement_select_all" size={16} />
            </button>
            <button
              type="button"
              className="paint-tool"
              aria-label="Erase whole model"
              title="Erase whole model - clear the active layer's paint from every face"
              disabled={!painted || baking}
              onClick={() => layer && run(eraseWholeTexture(object.id, layer.slot))}
            >
              <OrcaIcon name="texture_displacement_erase_all" size={16} />
            </button>
            {brush.paintTool === "brush" && (
              <DragNumberField
                label="Brush size"
                hideLabel
                value={brush.radius}
                min={0.1}
                max={8}
                step={0.1}
                digits={2}
                unit="mm"
                title="Brush size"
                onChange={(radius) => useTextureBrush.setState({ radius })}
              />
            )}
            {brush.paintTool === "area" && (
              <DragNumberField
                label="Angle threshold"
                hideLabel
                value={brush.angle}
                min={1}
                max={89}
                step={1}
                digits={0}
                unit="°"
                title="Angle threshold - the fill stops at edges sharper than this"
                onChange={(angle) => useTextureBrush.setState({ angle })}
              />
            )}
            {brush.paintTool === "brush" && (
              <div className="paint-tools" role="group" aria-label="Brush type">
                <button
                  type="button"
                  className="paint-tool"
                  aria-label="Circle"
                  aria-pressed={brush.tool === "circle"}
                  title="Circle - paints everything under the brush as seen from the camera"
                  onClick={() => useTextureBrush.setState({ tool: "circle" })}
                >
                  <OrcaIcon name="circle_paint" size={16} themePair />
                </button>
                <button
                  type="button"
                  className="paint-tool"
                  aria-label="Sphere"
                  aria-pressed={brush.tool === "sphere"}
                  title="Sphere - paints only within a ball around the point under the cursor"
                  onClick={() => useTextureBrush.setState({ tool: "sphere" })}
                >
                  <OrcaIcon name="menu_obj_sphere" size={16} />
                </button>
              </div>
            )}
          </div>
          <div className="texture-row texture-row-view">
            <span className="paint-label">View</span>
            <div className="paint-tools" role="group" aria-label="Preview view">
              <button
                type="button"
                className="paint-tool"
                aria-label="Normal"
                aria-pressed={view === "normal"}
                title="Normal - the real geometry, exactly what Bake will produce. Slower to update"
                onClick={() => useTexturePanel.setState({ view: "normal" })}
              >
                <OrcaIcon name="texture_displacement_real_preview" size={16} />
              </button>
              <button
                type="button"
                className="paint-tool"
                aria-label="Fast"
                aria-pressed={view === "fast"}
                title="Fast - the relief is only shaded on, not built, and only for the layer you are editing. Updates instantly while you paint"
                onClick={() => useTexturePanel.setState({ view: "fast" })}
              >
                <OrcaIcon name="texture_displacement_fast_preview" size={16} />
              </button>
            </div>
            <label
              className="texture-auto"
              title="Rebuilds the preview as soon as anything changes. Turn it off on a heavy model if painting or dragging a slider starts to stutter - the preview then waits until you let go."
            >
              <input
                type="checkbox"
                aria-label="Auto"
                checked={auto}
                onChange={(event) => {
                  const next = event.target.checked;
                  useTexturePanel.setState({ auto: next });
                  if (next) kickTexturePreview();
                }}
              />
              Auto
            </label>
          </div>
          <div className="texture-layers-head">
            <span className="paint-label">Texture layers</span>
            <span className="texture-layer-count">{layers.length} / 8</span>
            <button
              type="button"
              className="button texture-add-layer"
              aria-label="Add layer"
              title={layers.length >= 8 ? "Maximum number of texture displacement layers reached." : undefined}
              disabled={layers.length >= 8 || baking || loading}
              onClick={() => run(addTextureLayerAction(object.id))}
            >
              + Add layer
            </button>
          </div>
          {loading && !layer && <p className="texture-loading">Loading…</p>}
          {orderedLayers.map((candidate) => {
            const candidatePainted = object.texturePainted?.[candidate.slot] ?? false;
            if (layer !== undefined && candidate.slot === layer.slot) {
              return (
                <LayerCard
                  key={candidate.slot}
                  layer={candidate}
                  layerIndex={layerIndex}
                  layerCount={orderedLayers.length}
                  painted={candidatePainted}
                  pictureUrl={pictureUrl}
                  baking={baking}
                  expanded={expanded[candidate.slot] ?? false}
                  onToggle={() =>
                    setExpanded((current) => ({ ...current, [candidate.slot]: !current[candidate.slot] }))
                  }
                  onPick={() => pick(candidate.slot)}
                  onRemove={() => run(removeTextureLayerAction(object.id, candidate.slot))}
                  onMoveUp={() => run(moveTextureLayerAction(object.id, candidate.slot, layerIndex - 1))}
                  onMoveDown={() => run(moveTextureLayerAction(object.id, candidate.slot, layerIndex + 2))}
                  onDragStart={startDrag}
                  onDrop={dropOn}
                  onChange={patch}
                  onBegin={beginTextureFieldEdit}
                  onRelease={releaseField}
                  hasColor={layerHasColor[candidate.slot] ?? false}
                  options={options}
                  physicalFilaments={physicalFilaments}
                  onOptionsChange={patchOptions}
                  onCaptureView={() => {
                    const work = (async () => {
                      await captureTextureView(object.id, layer.slot, false);
                      if (useTextureBrush.getState().projectOnlyVisible)
                        await selectTextureVisibleFaces(object.id, layer.slot);
                    })();
                    run(work);
                  }}
                  projectOnlyVisible={brush.projectOnlyVisible}
                  onProjectOnlyVisible={(value) => {
                    useTextureBrush.setState({ projectOnlyVisible: value });
                    if (value) run(selectTextureVisibleFaces(object.id, layer.slot));
                  }}
                />
              );
            }
            return (
              <LayerRow
                key={candidate.slot}
                layer={candidate}
                painted={candidatePainted}
                pictureUrl={pictures[candidate.slot]}
                baking={baking}
                onSelect={() => run(selectTextureLayer(object.id, candidate.slot))}
                onPick={() => pick(candidate.slot)}
                onRemove={() => run(removeTextureLayerAction(object.id, candidate.slot))}
                onDragStart={startDrag}
                onDrop={dropOn}
              />
            );
          })}
        </div>
        <TextureFooter
          object={Boolean(object)}
          painted={painted}
          baking={baking}
          loading={loading}
          slicing={slicing}
          hasLayer={Boolean(layer)}
          progress={progress}
          note={note}
          onBake={() => run(bakeTextureDisplacement(object.id))}
          onStop={stopTextureBake}
          onClose={onClose}
        />
      </div>
      {pickerSlot !== null && layer && (
        <LayerPicker
          object={object.id}
          slot={pickerSlot}
          currentName={
            (layers.find((candidate) => candidate.slot === pickerSlot)?.name ?? layer.name) ||
            (layer.path.includes(DEFAULT_TEXTURE_PICTURE) ? DEFAULT_TEXTURE_PICTURE : "")
          }
          onClose={() => setPickerSlot(null)}
        />
      )}
    </section>
  );
}
