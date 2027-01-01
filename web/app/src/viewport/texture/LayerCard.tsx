import type { DragEvent } from "react";
import { OrcaIcon } from "../../shell/icons";
import { DragNumberField } from "../texturePanelParts";
import { LayerAdvanced, type LayerColorProps, type LayerFieldProps } from "./LayerAdvanced";

export function LayerCard({
  layer,
  layerIndex,
  layerCount,
  painted,
  pictureUrl,
  baking,
  expanded,
  onToggle,
  onPick,
  onRemove,
  onMoveUp,
  onMoveDown,
  onDragStart,
  onDrop,
  onChange,
  onBegin,
  onRelease,
  hasColor,
  options,
  physicalFilaments,
  onOptionsChange,
  onCaptureView,
  projectOnlyVisible,
  onProjectOnlyVisible,
}: LayerFieldProps &
  LayerColorProps & {
    layerIndex: number;
    layerCount: number;
    painted: boolean;
    pictureUrl: string | null;
    expanded: boolean;
    onToggle: () => void;
    onPick: () => void;
    onRemove: () => void;
    onMoveUp: () => void;
    onMoveDown: () => void;
    onDragStart: (event: DragEvent, slot: number) => void;
    onDrop: (event: DragEvent, slot: number) => void;
  }) {
  return (
    <div
      className="texture-layer-card"
      aria-current="true"
      onDragOver={(event) => event.preventDefault()}
      onDrop={(event) => onDrop(event, layer.slot)}
    >
      <div className="texture-layer-head">
        <span
          className="texture-grip"
          draggable={!baking}
          role="button"
          tabIndex={0}
          aria-label="Drag to reorder texture layers"
          title="Drag onto another layer to reorder. The first layer sits on the bare surface; each one after it adds its relief on top of the ones before."
          onDragStart={(event) => onDragStart(event, layer.slot)}
        >
          <OrcaIcon name="texture_displacement_drag" size={16} />
        </span>
        <button
          type="button"
          className="texture-thumb"
          aria-label="Pick a different image for this layer"
          title="Pick a different image for this layer. The paint, depth and tiling stay as they are."
          disabled={baking}
          onClick={onPick}
        >
          {pictureUrl ? <img src={pictureUrl} alt="" /> : "?"}
        </button>
        <button
          type="button"
          className="texture-layer-name"
          title="Pick a different image for this layer. The paint, depth and tiling stay as they are."
          disabled={baking}
          onClick={onPick}
        >
          {layer.name || "Texture"}
        </button>
        {!painted && <span className="texture-layer-summary">not painted</span>}
        <div className="texture-layer-actions">
          <button
            type="button"
            className="paint-tool"
            aria-label="Move up"
            title="Move up - applied earlier"
            disabled={baking || layerIndex <= 0}
            onClick={onMoveUp}
          >
            <OrcaIcon name="texture_displacement_move_up" size={16} />
          </button>
          <button
            type="button"
            className="paint-tool"
            aria-label="Move down"
            title="Move down - applied later"
            disabled={baking || layerIndex + 1 >= layerCount}
            onClick={onMoveDown}
          >
            <OrcaIcon name="texture_displacement_move_down" size={16} />
          </button>
          <button
            type="button"
            className="paint-tool"
            aria-label="Remove this layer"
            title="Remove this layer"
            disabled={baking}
            onClick={onRemove}
          >
            <OrcaIcon name="texture_displacement_cross" size={16} />
          </button>
        </div>
      </div>
      <DragNumberField
        label="Depth"
        value={layer.depth_mm}
        min={0.01}
        max={10}
        step={0.001}
        digits={3}
        unit="mm"
        title="Height of the relief: how far white in the texture lifts the surface, in millimetres. Black does not move it at all, unless Midlevel says otherwise."
        disabled={baking}
        onChange={(depth_mm) => onChange({ depth_mm })}
        onBegin={onBegin}
        onRelease={onRelease}
      />
      <DragNumberField
        label="Tile size"
        value={layer.tiling_scale}
        min={0.2}
        max={200}
        step={0.01}
        digits={2}
        unit="mm"
        title="How wide one copy of the texture is on the model. Smaller repeats the pattern more often and makes its detail finer; with Tile off, this is the size of the single copy."
        disabled={baking || layer.projection_method === 5}
        onChange={(tiling_scale) => onChange({ tiling_scale })}
        onBegin={onBegin}
        onRelease={onRelease}
      />
      <DragNumberField
        label="Rotation"
        value={layer.rotation_deg}
        min={0}
        max={360}
        step={1}
        digits={0}
        unit="°"
        title="Turns the texture on the surface, in degrees - for lining a pattern up with an edge of the model."
        disabled={baking}
        onChange={(rotation_deg) => onChange({ rotation_deg })}
        onBegin={onBegin}
        onRelease={onRelease}
      />
      <LayerAdvanced
        layer={layer}
        layerIndex={layerIndex}
        baking={baking}
        expanded={expanded}
        onToggle={onToggle}
        onChange={onChange}
        onBegin={onBegin}
        onRelease={onRelease}
        hasColor={hasColor}
        options={options}
        physicalFilaments={physicalFilaments}
        onOptionsChange={onOptionsChange}
        onCaptureView={onCaptureView}
        projectOnlyVisible={projectOnlyVisible}
        onProjectOnlyVisible={onProjectOnlyVisible}
      />
    </div>
  );
}
