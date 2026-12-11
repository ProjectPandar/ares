import type { SceneObject } from "@ares-slicer/wasm";
import { useId, useState } from "react";
import { activeFilamentNames, remapFilaments } from "../state/filamentAssignment";
import { slotColours, swatchStyle } from "../state/filamentColours";
import { useApp } from "../state/store";
import "./colorPainting.css";

/**
 * GLGizmoMmuSegmentation's "Remap filaments" node (GLGizmoMmuSegmentation.cpp:470-500): the selected object's used
 * filaments (`update_used_filaments`, :978-1004), each opening a "To:" popup of every filament
 * (`render_filament_remap_ui`, :1006-1096), and Remap and Reset over the remap table.
 */
export function ColorPaintingPanel({ object }: { object: SceneObject }) {
  const selection = useApp((state) => state.presetSelection);
  const scene = useApp((state) => state.scene);
  const slicing = useApp((state) => state.slice.status === "slicing");
  const titleId = useId();
  const swatches = slotColours(selection, scene?.settings ?? null, scene?.filamentSlots);
  // `init_extruders_data` (:110-123): the identity table, one entry per filament.
  const identity = activeFilamentNames(selection, scene).map((_, index) => index + 1);
  const [table, setTable] = useState(identity);
  const targets = table.length === identity.length ? table : identity;
  const [open, setOpen] = useState<number | null>(null);
  const mapping = targets.some((target, index) => target !== index + 1);
  return (
    <section className="popup color-painting" aria-labelledby={titleId}>
      <header className="dialog-header">
        <div className="dialog-heading">
          <h1 id={titleId}>Color Painting</h1>
        </div>
      </header>
      <div className="dialog-body">
        <details aria-label="Remap filaments">
          <summary>Remap filaments</summary>
          <ul className="remap-filaments">
            {object.usedFilaments.map((filament) => {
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
