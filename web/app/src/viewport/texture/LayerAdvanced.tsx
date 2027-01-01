import type { TextureLayerJson, TextureOptionsJson } from "@ares-slicer/wasm";
import { OrcaIcon } from "../../shell/icons";
import { DragNumberField } from "../texturePanelParts";

export interface LayerFieldProps {
  layer: TextureLayerJson;
  baking: boolean;
  onChange: (change: Partial<TextureLayerJson>) => void;
  onBegin: () => void;
  onRelease: () => void;
}

export interface LayerColorProps {
  hasColor: boolean;
  options: TextureOptionsJson | null;
  physicalFilaments: number;
  onOptionsChange: (change: Partial<TextureOptionsJson>) => void;
  onCaptureView: () => void;
  projectOnlyVisible: boolean;
  onProjectOnlyVisible: (value: boolean) => void;
}

const MIDLEVEL_TITLE = [
  "Which gray stays where the surface already is. At 0 the texture only pushes outwards; at 0.5 mid-gray stays put, so darker grays cut in and lighter ones still push out - one image both embosses and engraves.",
  "What cuts in has to fit: inside a sharp corner or through a thin wall, a deep cut can pass through the other side.",
].join("\n\n");

export function LayerAdvanced({
  layer,
  layerIndex,
  baking,
  expanded,
  onToggle,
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
    expanded: boolean;
    onToggle: () => void;
  }) {
  return (
    <>
      {expanded && (
        <div className="texture-more-settings">
          <DragNumberField
            label="Midlevel"
            value={layer.midlevel}
            min={0}
            max={10}
            step={0.01}
            digits={2}
            unit=""
            title={MIDLEVEL_TITLE}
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
          <div className="texture-check-row texture-check-pair">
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
            <label
              title={
                hasColor
                  ? "Prints the painted area in the texture's colors as well as its relief. Each color is matched to the nearest of your loaded filaments; anything you did not paint keeps the object's own."
                  : "This texture is a grayscale height map, so it has no colors to apply. Import a color image to use this."
              }
            >
              <input
                type="checkbox"
                aria-label="Colors"
                checked={layer.color_enabled && hasColor}
                disabled={baking || !hasColor}
                onChange={(event) => onChange({ color_enabled: event.target.checked })}
              />
              Colors
            </label>
          </div>
          {layer.color_enabled && hasColor && options && (
            <>
              <div className="texture-check-row">
                <label title="Interleaves two filaments to fake the colors in between, so a handful of filaments can cover a photo or a gradient. An image of flat colors prints the same either way. Off uses one filament per area.">
                  <input
                    type="checkbox"
                    aria-label="Mix filaments"
                    checked={options.color_mix_enabled}
                    disabled={baking}
                    onChange={(event) => onOptionsChange({ color_mix_enabled: event.target.checked })}
                  />
                  Mix filaments
                </label>
              </div>
              {options.color_mix_enabled && (
                <DragNumberField
                  label="Mixed colors"
                  value={options.color_mix_count}
                  min={1}
                  max={Math.max(1, 32 - physicalFilaments)}
                  step={1}
                  digits={0}
                  unit=""
                  title="The most mixed filaments a bake may add. They are picked from the texture's colors, and only the ones the bake actually uses are created."
                  disabled={baking}
                  onChange={(value) => onOptionsChange({ color_mix_count: Math.round(value) })}
                  onBegin={onBegin}
                  onRelease={onRelease}
                />
              )}
              <DragNumberField
                label="Denoise"
                value={options.color_despeckle}
                min={0}
                max={6}
                step={1}
                digits={0}
                unit=""
                title="Cleans up single stray triangles of the wrong color, which detail finer than the mesh leaves behind. Raise it if the result looks speckled, lower it if small features are being swallowed."
                disabled={baking}
                onChange={(value) => onOptionsChange({ color_despeckle: Math.round(value) })}
                onBegin={onBegin}
                onRelease={onRelease}
              />
            </>
          )}
          <div className="texture-check-row texture-map-row">
            <span className="texture-row-label">Mapping</span>
            {layer.projection_method === 3 || layer.projection_method === 5 ? (
              <span className="texture-map-name">{layer.projection_method === 3 ? "Unwrap (LSCM)" : "Model UV"}</span>
            ) : (
              <div className="paint-tools" role="group" aria-label="Mapping">
                <button
                  type="button"
                  className="paint-tool"
                  aria-label="Triplanar (blended)"
                  aria-pressed={layer.projection_method === 0}
                  title="Triplanar - projects the texture from all three axes at once and blends between them, so a patch wrapping around a sharp edge has no seam."
                  disabled={baking}
                  onClick={() => onChange({ projection_method: 0 })}
                >
                  <OrcaIcon name="menu_obj_cube" size={16} />
                </button>
                <button
                  type="button"
                  className="paint-tool"
                  aria-label="Cylindrical"
                  aria-pressed={layer.projection_method === 1}
                  title="Cylindrical - wraps the texture around the painted area's own center, for round shapes."
                  disabled={baking}
                  onClick={() => onChange({ projection_method: 1 })}
                >
                  <OrcaIcon name="menu_obj_cylinder" size={16} />
                </button>
                <button
                  type="button"
                  className="paint-tool"
                  aria-label="Spherical"
                  aria-pressed={layer.projection_method === 2}
                  title="Spherical - wraps the texture around the painted area's own center in both directions."
                  disabled={baking}
                  onClick={() => onChange({ projection_method: 2 })}
                >
                  <OrcaIcon name="menu_obj_sphere" size={16} />
                </button>
                <button
                  type="button"
                  className="paint-tool"
                  aria-label="From view"
                  aria-pressed={layer.projection_method === 4}
                  title="From view - projects straight onto the painted area from where you are looking, like a slide projector."
                  disabled={baking}
                  onClick={() => onChange({ projection_method: 4 })}
                >
                  <OrcaIcon name="texture_displacement_map_view" size={16} />
                </button>
              </div>
            )}
          </div>
          {layer.projection_method === 4 && !layer.view_project_projective && (
            <>
              <div className="texture-check-row">
                <button
                  type="button"
                  className="button texture-capture-view"
                  title="Projects the texture onto the painted area from where you are looking now, like a slide projector. Faces turned away from you stretch, so line the view up with the surface you care about first."
                  disabled={baking}
                  onClick={onCaptureView}
                >
                  Capture current view
                </button>
              </div>
              <div className="texture-check-row">
                <label title="Paints only the faces you can actually see right now - facing you and not hidden behind anything - and projects onto those. Replaces what the layer had painted.">
                  <input
                    type="checkbox"
                    aria-label="Project only on visible"
                    checked={projectOnlyVisible}
                    disabled={baking}
                    onChange={(event) => onProjectOnlyVisible(event.target.checked)}
                  />
                  Project only on visible
                </label>
              </div>
            </>
          )}
          {layer.projection_method === 4 && layer.view_project_projective && (
            <div className="texture-check-row">
              <span className="texture-map-name">Placed by projection frame.</span>
              <button
                type="button"
                className="button texture-capture-view"
                title="Back to the plain axis projection, where tiling, rotation and offset mean something again."
                disabled={baking}
                onClick={() => onChange({ view_project_projective: false, tile_enabled: true })}
              >
                Clear
              </button>
            </div>
          )}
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
      <button
        type="button"
        className="texture-more"
        aria-label={expanded ? "Fewer settings" : "More settings"}
        aria-expanded={expanded}
        onClick={onToggle}
      >
        <span aria-hidden="true">{expanded ? "▴" : "▾"}</span> {expanded ? "Fewer settings" : "More settings"}
      </button>
    </>
  );
}
