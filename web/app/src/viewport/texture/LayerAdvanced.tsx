import type { TextureLayerJson } from "@ares-slicer/wasm";
import { OrcaIcon } from "../../shell/icons";
import { DragNumberField } from "../texturePanelParts";

export interface LayerFieldProps {
  layer: TextureLayerJson;
  baking: boolean;
  onChange: (change: Partial<TextureLayerJson>) => void;
  onBegin: () => void;
  onRelease: () => void;
}

export function LayerAdvanced({
  layer,
  layerIndex,
  baking,
  expanded,
  onToggle,
  onChange,
  onBegin,
  onRelease,
}: LayerFieldProps & {
  layerIndex: number;
  expanded: boolean;
  onToggle: () => void;
}) {
  return (
    <>
      <button
        type="button"
        className="texture-more"
        aria-label={expanded ? "Fewer settings" : "More settings"}
        aria-expanded={expanded}
        onClick={onToggle}
      >
        <span aria-hidden="true">{expanded ? "▾" : "▸"}</span> {expanded ? "Fewer settings" : "More settings"}
      </button>
      {expanded && (
        <div className="texture-more-settings">
          <DragNumberField
            label="Offset U"
            value={layer.offset[0]}
            min={-200}
            max={200}
            step={0.01}
            digits={2}
            unit="mm"
            title="Slides the texture along the model."
            disabled={baking}
            onChange={(offset_u) => onChange({ offset: [offset_u, layer.offset[1]] })}
            onBegin={onBegin}
            onRelease={onRelease}
          />
          <DragNumberField
            label="Offset V"
            value={layer.offset[1]}
            min={-200}
            max={200}
            step={0.01}
            digits={2}
            unit="mm"
            title="Slides the texture along the model."
            disabled={baking}
            onChange={(offset_v) => onChange({ offset: [layer.offset[0], offset_v] })}
            onBegin={onBegin}
            onRelease={onRelease}
          />
          <DragNumberField
            label="Midlevel"
            value={layer.midlevel}
            min={0}
            max={10}
            step={0.01}
            digits={2}
            unit=""
            title="Which gray stays where the surface already is. At 0 the texture only pushes outwards; at 0.5 mid-gray stays put, so darker grays cut in and lighter ones still push out - one image both embosses and engraves.\n\nWhat cuts in has to fit: inside a sharp corner or through a thin wall, a deep cut can pass through the other side."
            disabled={baking}
            onChange={(midlevel) => onChange({ midlevel })}
            onBegin={onBegin}
            onRelease={onRelease}
          />
          {layer.midlevel > 0 && layer.depth_mm > 1 && (
            <p className="texture-warning" role="alert">
              Deep inward displacement may self-intersect.
            </p>
          )}
          <DragNumberField
            label="Smoothing"
            value={layer.smoothing}
            min={0}
            max={1}
            step={0.01}
            digits={2}
            unit=""
            title="Blurs the image before it is used, which rounds off hard steps and removes speckle from a noisy photo. Raise it if the relief looks harsh or grainy; it costs fine detail."
            disabled={baking}
            onChange={(smoothing) => onChange({ smoothing })}
            onBegin={onBegin}
            onRelease={onRelease}
          />
          <div className="texture-check-row">
            <label title="Flattens the relief as it approaches the edge of the painted area, so it blends into the bare surface instead of stopping at a step.">
              <input
                type="checkbox"
                aria-label="Edge fade"
                checked={layer.edge_smoothing}
                disabled={baking}
                onChange={(event) => onChange({ edge_smoothing: event.target.checked })}
              />
              Edge fade
            </label>
            <DragNumberField
              label="Edge fade amount"
              hideLabel
              value={layer.edge_smoothing_amount}
              min={0.02}
              max={1}
              step={0.01}
              digits={2}
              unit=""
              title="How far in the fade reaches, as a share of the painted area. Small values soften a narrow band at the edge; 1 flattens almost all of it."
              disabled={baking || !layer.edge_smoothing}
              onChange={(edge_smoothing_amount) => onChange({ edge_smoothing_amount })}
              onBegin={onBegin}
              onRelease={onRelease}
            />
          </div>
          <div className="texture-check-row">
            <label title="Turns the relief inside out: what stood out is cut in, and the other way round. The same as using a negative of the image.">
              <input
                type="checkbox"
                aria-label="Invert"
                checked={layer.invert}
                disabled={baking}
                onChange={(event) => onChange({ invert: event.target.checked })}
              />
              Invert
            </label>
          </div>
          <div className="texture-check-row">
            <label title="Repeats the texture across the painted area. Off places one copy, like a decal, at the size set by Tile size.">
              <input
                type="checkbox"
                aria-label="Tile"
                checked={layer.tile_enabled}
                disabled={baking}
                onChange={(event) => onChange({ tile_enabled: event.target.checked })}
              />
              Tile
            </label>
            <div className="paint-tools" role="group" aria-label="Tile repeat">
              <button
                type="button"
                className="paint-tool"
                aria-label="Repeat"
                aria-pressed={layer.tile_method === 0}
                title={layer.tile_enabled ? "Repeat" : "Turn Tile on to choose how the texture repeats."}
                disabled={baking || !layer.tile_enabled}
                onClick={() => onChange({ tile_method: 0 })}
              >
                <OrcaIcon name="texture_displacement_tile_repeat" size={16} />
              </button>
              <button
                type="button"
                className="paint-tool"
                aria-label="Mirrored repeat"
                aria-pressed={layer.tile_method === 1}
                title={
                  layer.tile_enabled
                    ? "Mirrored repeat - every other tile is flipped, so edges meet seamlessly"
                    : "Turn Tile on to choose how the texture repeats."
                }
                disabled={baking || !layer.tile_enabled}
                onClick={() => onChange({ tile_method: 1 })}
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
              value={layerIndex === 0 ? 0 : layer.blend_mode}
              onChange={(event) => onChange({ blend_mode: Number(event.target.value) })}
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
    </>
  );
}
