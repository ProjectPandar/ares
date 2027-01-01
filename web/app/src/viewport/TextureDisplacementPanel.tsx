import type { SceneObject, TextureLayerJson } from "@ares-slicer/wasm";
import { DragNumberField, LayerPicker } from "./texturePanelParts";
import { type DragEvent, useEffect, useId, useState } from "react";
import {
  addTextureLayerAction,
  bakeTextureDisplacement,
  beginTextureFieldEdit,
  eraseWholeTexture,
  kickTexturePreview,
  moveTextureLayerAction,
  openTexturePanel,
  refreshTextureHeight,
  refreshTextureState,
  releaseTexturePanel,
  removeTextureLayerAction,
  requestTexturePreview,
  selectTextureLayer,
  selectWholeTexture,
  stopTextureBake,
  updateTextureLayer,
  useTextureBrush,
  useTexturePanel,
} from "../state/textureDisplacement";
import { useApp } from "../state/store";
import { showToolError } from "../state/toolError";
import { OrcaIcon } from "../shell/icons";
import { DEFAULT_TEXTURE_PICTURE } from "./texturePictures";
import { usePaintTool } from "./usePaintTool";
import "./textureDisplacement.css";

/** GLGizmoTextureDisplacement's Standard panel, first vertical slice. */
export function TextureDisplacementPanel({ object, onClose }: { object: SceneObject; onClose: () => void }) {
  const titleId = useId();
  const { layers, activeSlot, pictureUrl, pictures, loading, baking, progress, view, auto, previewKick } =
    useTexturePanel();
  const brush = useTextureBrush();
  const slicing = useApp((state) => state.slice.status === "slicing");
  const scene = useApp((state) => state.scene);
  const [pickerSlot, setPickerSlot] = useState<number | null>(null);
  const [expanded, setExpanded] = useState<Record<number, boolean>>({});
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
  useEffect(() => {
    if (view !== "fast") return;
    if (!pictureUrl) {
      useTexturePanel.setState({ height: null });
      return;
    }
    void refreshTextureHeight(object.id, activeSlot).catch(showToolError);
  }, [view, object.id, activeSlot, pictureUrl]);
  const layer = layers.find((candidate) => candidate.slot === activeSlot) ?? layers[0];
  const orderedLayers = [...layers].sort((a, b) => a.slot - b.slot);
  const layerIndex = layer ? orderedLayers.findIndex((candidate) => candidate.slot === layer.slot) : -1;
  const painted = object.texturePainted?.[layer?.slot ?? activeSlot] ?? false;
  const run = (work: Promise<unknown>) => void work.catch(showToolError);
  const patch = (change: Partial<TextureLayerJson>) => {
    if (!layer) return;
    const next = { ...layer, ...change };
    if (useTexturePanel.getState().holdPreview) {
      useTexturePanel.setState(({ layers: currentLayers }) => ({
        layers: currentLayers.map((candidate) => (candidate.slot === next.slot ? next : candidate)),
      }));
      return;
    }
    run(updateTextureLayer(object.id, next));
  };
  const releaseField = () => {
    const state = useTexturePanel.getState();
    if (!state.holdPreview) return;
    useTexturePanel.setState({ holdPreview: false });
    const current = state.layers.find((candidate) => candidate.slot === state.activeSlot) ?? state.layers[0];
    if (current) run(updateTextureLayer(object.id, current));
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
        <div className="texture-row texture-row-paint">
          <span className="paint-label">Paint</span>
          {layer && <span className="texture-into">into {layer.name || "this layer"}</span>}
          <div className="paint-tools" role="group" aria-label="Paint mode">
            <button
              type="button"
              className="paint-tool"
              aria-label="Paint"
              aria-pressed={!brush.eraseMode}
              title="Paint - add the active layer where you click or drag. The right button erases, and so does Shift."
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
            aria-pressed="true"
            title="Brush - paint over the surface by dragging"
            onClick={() => undefined}
          >
            <OrcaIcon name="texture_displacement_brush" size={16} />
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
            title={
              layers.length >= 8
                ? "Maximum number of texture displacement layers reached."
                : "Add another texture layer"
            }
            disabled={layers.length >= 8 || baking || loading}
            onClick={() => run(addTextureLayerAction(object.id))}
          >
            + Add layer
          </button>
        </div>
        {loading && !layer && <p className="texture-loading">Loading…</p>}
        {orderedLayers.map((candidate) => {
          const isActive = layer !== undefined && candidate.slot === layer.slot;
          const candidatePainted = object.texturePainted?.[candidate.slot] ?? false;
          const picture = pictures[candidate.slot];
          if (isActive) {
            return (
              <div
                key={candidate.slot}
                className="texture-layer-card"
                aria-current="true"
                onDragOver={(event) => event.preventDefault()}
                onDrop={(event) => dropOn(event, candidate.slot)}
              >
                <div className="texture-layer-head">
                  <span
                    className="texture-grip"
                    draggable={!baking}
                    role="button"
                    tabIndex={0}
                    aria-label="Drag to reorder texture layers"
                    title="Drag onto another layer to reorder. The first layer sits on the bare surface; each one after it adds its relief on top of the ones before."
                    onDragStart={(event) => startDrag(event, candidate.slot)}
                  >
                    <OrcaIcon name="texture_displacement_drag" size={16} />
                  </span>
                  <button
                    type="button"
                    className="texture-thumb"
                    aria-label="Pick a different image for this layer"
                    title="Pick a different image for this layer. The paint, depth and tiling stay as they are."
                    disabled={baking}
                    onClick={() => pick(candidate.slot)}
                  >
                    {pictureUrl ? <img src={pictureUrl} alt="" /> : "?"}
                  </button>
                  <button
                    type="button"
                    className="texture-layer-name"
                    title="Pick a different image for this layer. The paint, depth and tiling stay as they are."
                    disabled={baking}
                    onClick={() => pick(candidate.slot)}
                  >
                    {candidate.name || "Texture"}
                  </button>
                  {!candidatePainted && <span className="texture-layer-summary">not painted</span>}
                  <div className="texture-layer-actions">
                    <button
                      type="button"
                      className="paint-tool"
                      aria-label="Move up"
                      title="Move up - applied earlier"
                      disabled={baking || layerIndex <= 0}
                      onClick={() => run(moveTextureLayerAction(object.id, candidate.slot, layerIndex - 1))}
                    >
                      <OrcaIcon name="texture_displacement_move_up" size={16} />
                    </button>
                    <button
                      type="button"
                      className="paint-tool"
                      aria-label="Move down"
                      title="Move down - applied later"
                      disabled={baking || layerIndex + 1 >= orderedLayers.length}
                      onClick={() => run(moveTextureLayerAction(object.id, candidate.slot, layerIndex + 2))}
                    >
                      <OrcaIcon name="texture_displacement_move_down" size={16} />
                    </button>
                    <button
                      type="button"
                      className="paint-tool"
                      aria-label="Remove this layer"
                      title="Remove this layer"
                      disabled={baking}
                      onClick={() => run(removeTextureLayerAction(object.id, candidate.slot))}
                    >
                      <OrcaIcon name="texture_displacement_cross" size={16} />
                    </button>
                  </div>
                </div>
                <DragNumberField
                  label="Depth"
                  value={candidate.depth_mm}
                  min={0.01}
                  max={10}
                  step={0.001}
                  digits={3}
                  unit="mm"
                  title="Height of the relief: how far white in the texture lifts the surface, in millimetres. Black does not move it at all, unless Midlevel says otherwise."
                  disabled={baking}
                  onChange={(depth_mm) => patch({ depth_mm })}
                  onBegin={beginTextureFieldEdit}
                  onRelease={releaseField}
                />
                <DragNumberField
                  label="Tile size"
                  value={candidate.tiling_scale}
                  min={0.2}
                  max={200}
                  step={0.01}
                  digits={2}
                  unit="mm"
                  title="How wide one copy of the texture is on the model. Smaller repeats the pattern more often and makes its detail finer; with Tile off, this is the size of the single copy."
                  disabled={baking || candidate.projection_method === 5}
                  onChange={(tiling_scale) => patch({ tiling_scale })}
                  onBegin={beginTextureFieldEdit}
                  onRelease={releaseField}
                />
                <DragNumberField
                  label="Rotation"
                  value={candidate.rotation_deg}
                  min={0}
                  max={360}
                  step={1}
                  digits={0}
                  unit="°"
                  title="Turns the texture on the surface, in degrees - for lining a pattern up with an edge of the model."
                  disabled={baking}
                  onChange={(rotation_deg) => patch({ rotation_deg })}
                  onBegin={beginTextureFieldEdit}
                  onRelease={releaseField}
                />
                <button
                  type="button"
                  className="texture-more"
                  aria-label={expanded[candidate.slot] ? "Fewer settings" : "More settings"}
                  aria-expanded={expanded[candidate.slot] ?? false}
                  onClick={() => setExpanded((current) => ({ ...current, [candidate.slot]: !current[candidate.slot] }))}
                >
                  <span aria-hidden="true">{expanded[candidate.slot] ? "▾" : "▸"}</span>{" "}
                  {expanded[candidate.slot] ? "Fewer settings" : "More settings"}
                </button>
                {expanded[candidate.slot] && (
                  <div className="texture-more-settings">
                    <DragNumberField
                      label="Offset U"
                      value={candidate.offset[0]}
                      min={-200}
                      max={200}
                      step={0.01}
                      digits={2}
                      unit="mm"
                      title="Slides the texture along the model."
                      disabled={baking}
                      onChange={(offset_u) => patch({ offset: [offset_u, candidate.offset[1]] })}
                      onBegin={beginTextureFieldEdit}
                      onRelease={releaseField}
                    />
                    <DragNumberField
                      label="Offset V"
                      value={candidate.offset[1]}
                      min={-200}
                      max={200}
                      step={0.01}
                      digits={2}
                      unit="mm"
                      title="Slides the texture along the model."
                      disabled={baking}
                      onChange={(offset_v) => patch({ offset: [candidate.offset[0], offset_v] })}
                      onBegin={beginTextureFieldEdit}
                      onRelease={releaseField}
                    />
                    <DragNumberField
                      label="Midlevel"
                      value={candidate.midlevel}
                      min={0}
                      max={10}
                      step={0.01}
                      digits={2}
                      unit=""
                      title="Which gray stays where the surface already is. At 0 the texture only pushes outwards; at 0.5 mid-gray stays put, so darker grays cut in and lighter ones still push out - one image both embosses and engraves.\n\nWhat cuts in has to fit: inside a sharp corner or through a thin wall, a deep cut can pass through the other side."
                      disabled={baking}
                      onChange={(midlevel) => patch({ midlevel })}
                      onBegin={beginTextureFieldEdit}
                      onRelease={releaseField}
                    />
                    {candidate.midlevel > 0 && candidate.depth_mm > 1 && (
                      <p className="texture-warning" role="alert">
                        Deep inward displacement may self-intersect.
                      </p>
                    )}
                    <DragNumberField
                      label="Smoothing"
                      value={candidate.smoothing}
                      min={0}
                      max={1}
                      step={0.01}
                      digits={2}
                      unit=""
                      title="Blurs the image before it is used, which rounds off hard steps and removes speckle from a noisy photo. Raise it if the relief looks harsh or grainy; it costs fine detail."
                      disabled={baking}
                      onChange={(smoothing) => patch({ smoothing })}
                      onBegin={beginTextureFieldEdit}
                      onRelease={releaseField}
                    />
                    <div className="texture-check-row">
                      <label title="Flattens the relief as it approaches the edge of the painted area, so it blends into the bare surface instead of stopping at a step.">
                        <input
                          type="checkbox"
                          aria-label="Edge fade"
                          checked={candidate.edge_smoothing}
                          disabled={baking}
                          onChange={(event) => patch({ edge_smoothing: event.target.checked })}
                        />
                        Edge fade
                      </label>
                      <DragNumberField
                        label="Edge fade amount"
                        hideLabel
                        value={candidate.edge_smoothing_amount}
                        min={0.02}
                        max={1}
                        step={0.01}
                        digits={2}
                        unit=""
                        title="How far in the fade reaches, as a share of the painted area. Small values soften a narrow band at the edge; 1 flattens almost all of it."
                        disabled={baking || !candidate.edge_smoothing}
                        onChange={(edge_smoothing_amount) => patch({ edge_smoothing_amount })}
                        onBegin={beginTextureFieldEdit}
                        onRelease={releaseField}
                      />
                    </div>
                    <div className="texture-check-row">
                      <label title="Turns the relief inside out: what stood out is cut in, and the other way round. The same as using a negative of the image.">
                        <input
                          type="checkbox"
                          aria-label="Invert"
                          checked={candidate.invert}
                          disabled={baking}
                          onChange={(event) => patch({ invert: event.target.checked })}
                        />
                        Invert
                      </label>
                    </div>
                    <div className="texture-check-row">
                      <label title="Repeats the texture across the painted area. Off places one copy, like a decal, at the size set by Tile size.">
                        <input
                          type="checkbox"
                          aria-label="Tile"
                          checked={candidate.tile_enabled}
                          disabled={baking}
                          onChange={(event) => patch({ tile_enabled: event.target.checked })}
                        />
                        Tile
                      </label>
                      <div className="paint-tools" role="group" aria-label="Tile repeat">
                        <button
                          type="button"
                          className="paint-tool"
                          aria-label="Repeat"
                          aria-pressed={candidate.tile_method === 0}
                          title={candidate.tile_enabled ? "Repeat" : "Turn Tile on to choose how the texture repeats."}
                          disabled={baking || !candidate.tile_enabled}
                          onClick={() => patch({ tile_method: 0 })}
                        >
                          <OrcaIcon name="texture_displacement_tile_repeat" size={16} />
                        </button>
                        <button
                          type="button"
                          className="paint-tool"
                          aria-label="Mirrored repeat"
                          aria-pressed={candidate.tile_method === 1}
                          title={
                            candidate.tile_enabled
                              ? "Mirrored repeat - every other tile is flipped, so edges meet seamlessly"
                              : "Turn Tile on to choose how the texture repeats."
                          }
                          disabled={baking || !candidate.tile_enabled}
                          onClick={() => patch({ tile_method: 1 })}
                        >
                          <OrcaIcon name="menu_mirror_x" size={16} />
                        </button>
                      </div>
                    </div>
                    <div className="texture-check-row">
                      <span className="texture-row-label">Blend</span>
                      <select
                        className="texture-blend"
                        aria-label="Blend"
                        disabled={baking || layerIndex === 0}
                        title={
                          layerIndex === 0
                            ? "The base layer has nothing beneath it to combine with, so it always adds."
                            : "What this layer does where it overlaps the ones below. Add and Subtract pile relief on or carve it away. Override replaces them, so only this layer's relief is left where it is painted. Multiply and Divide scale what is underneath, which turns this layer into a mask over it - there, Depth acts as a strength, and 1 mm leaves white areas untouched."
                        }
                        value={layerIndex === 0 ? 0 : candidate.blend_mode}
                        onChange={(event) => patch({ blend_mode: Number(event.target.value) })}
                      >
                        <option value={0}>Add</option>
                        <option value={4}>Override</option>
                        <option value={1}>Subtract</option>
                        <option value={2}>Multiply</option>
                        <option value={3}>Divide</option>
                      </select>
                    </div>
                  </div>
                )}
              </div>
            );
          }
          return (
            <div
              key={candidate.slot}
              className="texture-layer-row"
              data-slot={candidate.slot}
              role="button"
              tabIndex={0}
              aria-label={`Select ${candidate.name || "Texture"}`}
              onClick={() => run(selectTextureLayer(object.id, candidate.slot))}
              onKeyDown={(event) => {
                if (event.key === "Enter" || event.key === " ") run(selectTextureLayer(object.id, candidate.slot));
              }}
              onDragOver={(event) => event.preventDefault()}
              onDrop={(event) => dropOn(event, candidate.slot)}
            >
              <span
                className="texture-grip"
                draggable={!baking}
                role="button"
                tabIndex={0}
                aria-label="Drag to reorder texture layers"
                title="Drag onto another layer to reorder. The first layer sits on the bare surface; each one after it adds its relief on top of the ones before."
                onDragStart={(event) => startDrag(event, candidate.slot)}
                onClick={(event) => event.stopPropagation()}
              >
                <OrcaIcon name="texture_displacement_drag" size={16} />
              </span>
              <span className="texture-row-chevron" aria-hidden="true">
                ▸
              </span>
              <button
                type="button"
                className="texture-thumb"
                aria-label="Pick a different image for this layer"
                title="Pick a different image for this layer. The paint, depth and tiling stay as they are."
                disabled={baking}
                onClick={(event) => {
                  event.stopPropagation();
                  pick(candidate.slot);
                }}
              >
                {picture ? <img src={picture} alt="" /> : "?"}
              </button>
              <span className="texture-layer-row-name">{candidate.name || "Texture"}</span>
              <span className="texture-layer-summary">
                {candidatePainted ? `${candidate.depth_mm.toFixed(3)} mm` : "not painted"}
              </span>
              <button
                type="button"
                className="paint-tool"
                aria-label="Remove this layer"
                title="Remove this layer"
                disabled={baking}
                onClick={(event) => {
                  event.stopPropagation();
                  run(removeTextureLayerAction(object.id, candidate.slot));
                }}
              >
                <OrcaIcon name="texture_displacement_cross" size={16} />
              </button>
            </div>
          );
        })}
        <div className="texture-footer">
          <div className="texture-actions">
            <button
              type="button"
              className="button texture-bake"
              disabled={!painted || baking || loading || slicing || !layer}
              title={
                painted
                  ? "Turn the painted height maps into real geometry. The mesh is remeshed to an even density and refined where the texture bends first, so the detail has vertices to land on - all in one step."
                  : "Nothing is painted yet."
              }
              onClick={() => run(bakeTextureDisplacement(object.id))}
            >
              {baking ? "Baking..." : "Bake"}
            </button>
            {baking ? (
              <button
                type="button"
                className="button texture-stop"
                title="Stops the bake. Whatever it had already finished stays on the model, and can be undone."
                onClick={stopTextureBake}
              >
                Stop
              </button>
            ) : (
              <button
                type="button"
                className="button texture-close"
                title="Closes the tool without baking. Your paint, layers and settings stay with the model."
                onClick={onClose}
              >
                Close
              </button>
            )}
          </div>
          {baking && progress !== null && (
            <div className="texture-progress" role="status">
              Baking texture displacement… {Math.max(0, Math.min(99, progress))}%
            </div>
          )}
          {object && <p className="texture-note">{note}</p>}
        </div>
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
