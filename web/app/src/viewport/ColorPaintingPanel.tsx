import type { SceneObject } from "@ares-slicer/wasm";
import { useEffect, useId, useState } from "react";
import { eraseAllPaint, type PaintTool, useColorBrush } from "../state/colorPainting";
import { applyGapFill, useGapFill } from "../state/gapFill";
import { activeFilamentNames, remapFilaments } from "../state/filamentAssignment";
import { slotColours, swatchStyle } from "../state/filamentColours";
import { useApp } from "../state/store";
import { enterGizmo, leaveGizmo } from "../state/undoRedo";
import "./colorPainting.css";

const limitNotice = (count: number) =>
  `Filament count exceeds the maximum number that painting tool supports. Only the first ${count} filaments will be available in painting tool.`;

/** The project window's filament-row limit (`GLGizmoMmuSegmentation.hpp:90-94`: `EnforcerBlockerType::ExtruderMax`, 32). */
const EXTRUDERS_LIMIT = 32;

/** The tool row (`GLGizmoMmuSegmentation.cpp:507-553`). */
const TOOLS: [name: string, tool: PaintTool][] = [
  ["Circle", "circle"],
  ["Sphere", "sphere"],
  ["Triangle", "triangle"],
  ["Height Range", "heightRange"],
  ["Fill", "fill"],
  ["Gap Fill", "gapFill"],
];

/**
 * GLGizmoMmuSegmentation's window: the Filaments row (GLGizmoMmuSegmentation.cpp:440-466), the tool row, Erase all
 * (:666-683) and the "Remap filaments" node (GLGizmoMmuSegmentation.cpp:470-500): the selected object's used
 * filaments (`update_used_filaments`, :978-1004), each opening a "To:" popup of every filament
 * (`render_filament_remap_ui`, :1006-1096), and Remap and Reset over the remap table.
 */
export function ColorPaintingPanel({ object }: { object: SceneObject }) {
  const selection = useApp((state) => state.presetSelection);
  const scene = useApp((state) => state.scene);
  const slicing = useApp((state) => state.slice.status === "slicing");
  const titleId = useId();
  const swatches = slotColours(selection, scene?.settings ?? null, scene?.filamentSlots);
  // `init_extruders_data` (:110-123): the identity table, one entry per filament, capped at `EXTRUDERS_LIMIT`
  // in the Filaments row, remap sources and destinations (`:440-466`, `:1006-1096`).
  const filamentCount = activeFilamentNames(selection, scene).length;
  const identity = [...Array(Math.min(filamentCount, EXTRUDERS_LIMIT)).keys()].map((index) => index + 1);
  const [table, setTable] = useState(identity);
  const targets = table.length === identity.length ? table : identity;
  const [open, setOpen] = useState<number | null>(null);
  const mapping = targets.some((target, index) => target !== index + 1);
  const brush = useColorBrush();
  const gapArea = useGapFill((state) => state.gapArea);
  useEffect(() => {
    enterGizmo();
    void useApp
      .getState()
      .plater?.beginPaintTool(object.id, "color")
      .catch(() => undefined);
    return () => {
      void leaveGizmo();
      void useApp
        .getState()
        .plater?.closePaintTool(object.id, "color")
        .catch(() => undefined);
    };
  }, [object.id]);
  // `init_extruders_data` (v2.5.5 `6adcdcb1`): keep the selected filament while it is in range; reset to the first
  // when a filament or mixed slot list change removes it.
  useEffect(() => {
    if (brush.filament > filamentCount) useColorBrush.setState({ filament: 1 });
  }, [brush.filament, filamentCount]);
  return (
    <section className="popup color-painting" aria-labelledby={titleId}>
      <header className="dialog-header">
        <div className="dialog-heading">
          <h1 id={titleId}>Color Painting</h1>
        </div>
      </header>
      <div className="dialog-body">
        {filamentCount > EXTRUDERS_LIMIT && (
          <p className="paint-notice" role="status">
            {limitNotice(EXTRUDERS_LIMIT)}
          </p>
        )}
        <div className="paint-filaments" role="group" aria-label="Filaments">
          {identity.map((filament) => (
            <button
              key={filament}
              type="button"
              className="filament-swatch"
              aria-label={`Filament ${filament}`}
              aria-pressed={brush.filament === filament}
              style={swatchStyle(swatches[filament - 1])}
              onClick={() => useColorBrush.setState({ filament })}
            >
              {filament}
            </button>
          ))}
        </div>
        <div className="paint-tools" role="group" aria-label="Tool type">
          {TOOLS.map(([name, tool]) => (
            <button
              key={name}
              type="button"
              className="button"
              aria-pressed={brush.tool === tool}
              onClick={() => useColorBrush.setState({ tool })}
            >
              {name}
            </button>
          ))}
        </div>
        {(brush.tool === "circle" || brush.tool === "sphere") && (
          <label className="paint-slider">
            <span>Brush size</span>
            <input
              type="range"
              min="0.1"
              max="8"
              step="0.1"
              value={brush.radius}
              onChange={(event) => useColorBrush.setState({ radius: Number(event.target.value) })}
            />
            <span>{brush.radius.toFixed(2)}</span>
          </label>
        )}
        {(brush.tool === "circle" || brush.tool === "sphere" || brush.tool === "triangle") && (
          <div className="paint-checks">
            <label>
              <input
                type="checkbox"
                checked={brush.verticalOnly}
                onChange={(event) =>
                  useColorBrush.setState({
                    verticalOnly: event.target.checked,
                    horizontalOnly: event.target.checked ? false : brush.horizontalOnly,
                  })
                }
              />
              Vertical
            </label>
            <label>
              <input
                type="checkbox"
                checked={brush.horizontalOnly}
                onChange={(event) =>
                  useColorBrush.setState({
                    horizontalOnly: event.target.checked,
                    verticalOnly: event.target.checked ? false : brush.verticalOnly,
                  })
                }
              />
              Horizontal
            </label>
          </div>
        )}
        {brush.tool === "fill" && (
          <>
            <label className="paint-check">
              <input
                type="checkbox"
                checked={brush.edgeDetection}
                onChange={(event) => useColorBrush.setState({ edgeDetection: event.target.checked })}
              />
              Edge detection
            </label>
            {brush.edgeDetection && (
              <label className="paint-slider">
                <span>Smart fill angle</span>
                <input
                  type="range"
                  min="0"
                  max="90"
                  step="1"
                  value={brush.smartFillAngle}
                  onChange={(event) => useColorBrush.setState({ smartFillAngle: Number(event.target.value) })}
                />
                <span>{Math.round(brush.smartFillAngle)}°</span>
              </label>
            )}
          </>
        )}
        {brush.tool === "heightRange" && (
          <label className="paint-slider">
            <span>Height range</span>
            <input
              type="range"
              min="0.1"
              max="8"
              step="0.2"
              value={brush.height}
              onChange={(event) => useColorBrush.setState({ height: Number(event.target.value) })}
            />
            <span>{brush.height.toFixed(2)}</span>
          </label>
        )}
        {brush.tool === "gapFill" && (
          <>
            <label className="paint-slider">
              <span>Gap area</span>
              <input
                type="range"
                min="0"
                max="5"
                step="0.2"
                value={gapArea}
                onChange={(event) => useGapFill.setState({ gapArea: Number(event.target.value) })}
              />
              <span>{gapArea.toFixed(2)}</span>
            </label>
            <button
              type="button"
              className="button"
              disabled={slicing}
              onClick={() => void applyGapFill(object.id, "color")}
            >
              Apply
            </button>
          </>
        )}
        <button
          type="button"
          className="button"
          disabled={!object.painted.color || slicing}
          onClick={() => void eraseAllPaint(object.id)}
        >
          Erase all
        </button>
        <details aria-label="Remap filaments">
          <summary>Remap filaments</summary>
          <ul className="remap-filaments">
            {object.usedFilaments
              .filter((filament) => filament <= EXTRUDERS_LIMIT)
              .map((filament) => {
                const to = targets[filament - 1];
                return (
                  <li key={filament}>
                    <button
                      type="button"
                      className="filament-swatch"
                      aria-label={`Filament ${filament}`}
                      aria-expanded={open === filament}
                      title={to === filament ? undefined : `${filament} >> ${to}`}
                      style={swatchStyle(swatches[filament - 1])}
                      onClick={() => setOpen(open === filament ? null : filament)}
                    >
                      {filament}
                      {to !== filament && (
                        <span className="remap-bubble" style={swatchStyle(swatches[to - 1])} aria-hidden="true" />
                      )}
                    </button>
                  </li>
                );
              })}
          </ul>
          <div className="remap-actions">
            <button
              type="button"
              className="button"
              disabled={!mapping || slicing}
              onClick={() => {
                // The table returns to the identity after Remap (:485-489).
                setTable(identity);
                void remapFilaments(object.id, targets);
              }}
            >
              Remap
            </button>
            {mapping && (
              <button type="button" className="button" onClick={() => setTable(identity)}>
                Reset
              </button>
            )}
          </div>
        </details>
        {open !== null && (
          <div className="remap-targets" role="group" aria-label="To:">
            <span>To:</span>
            {identity.map((to) => (
              <button
                key={to}
                type="button"
                className="filament-swatch"
                aria-label={`Filament ${to}`}
                aria-pressed={targets[open - 1] === to}
                style={swatchStyle(swatches[to - 1])}
                onClick={() => {
                  setTable(targets.with(open - 1, to));
                  setOpen(null);
                }}
              >
                {to}
              </button>
            ))}
          </div>
        )}
      </div>
    </section>
  );
}
