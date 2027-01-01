import type { TextureLayerJson } from "@ares-slicer/wasm";
import type { DragEvent } from "react";
import { OrcaIcon } from "../../shell/icons";

export function LayerRow({
  layer,
  painted,
  pictureUrl,
  baking,
  onSelect,
  onPick,
  onRemove,
  onDragStart,
  onDrop,
}: {
  layer: TextureLayerJson;
  painted: boolean;
  pictureUrl: string | undefined;
  baking: boolean;
  onSelect: () => void;
  onPick: () => void;
  onRemove: () => void;
  onDragStart: (event: DragEvent, slot: number) => void;
  onDrop: (event: DragEvent, slot: number) => void;
}) {
  return (
    <div
      className="texture-layer-row"
      data-slot={layer.slot}
      role="button"
      tabIndex={0}
      aria-label={`Select ${layer.name || "Texture"}`}
      onClick={onSelect}
      onKeyDown={(event) => {
        if (event.target !== event.currentTarget) return;
        if (event.key === "Enter" || event.key === " ") onSelect();
      }}
      onDragOver={(event) => event.preventDefault()}
      onDrop={(event) => onDrop(event, layer.slot)}
    >
      <span
        className="texture-grip"
        draggable={!baking}
        role="button"
        tabIndex={0}
        aria-label="Drag to reorder texture layers"
        title="Drag onto another layer to reorder. The first layer sits on the bare surface; each one after it adds its relief on top of the ones before."
        onDragStart={(event) => onDragStart(event, layer.slot)}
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
          onPick();
        }}
      >
        {pictureUrl ? <img src={pictureUrl} alt="" /> : "?"}
      </button>
      <span className="texture-layer-row-name">{layer.name || "Texture"}</span>
      <span className="texture-layer-summary">{painted ? `${layer.depth_mm.toFixed(3)} mm` : "not painted"}</span>
      <button
        type="button"
        className="paint-tool"
        aria-label="Remove this layer"
        title="Remove this layer"
        disabled={baking}
        onClick={(event) => {
          event.stopPropagation();
          onRemove();
        }}
      >
        <OrcaIcon name="texture_displacement_cross" size={16} />
      </button>
    </div>
  );
}
