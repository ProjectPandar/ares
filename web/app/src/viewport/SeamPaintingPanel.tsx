import type { SceneObject } from "@ares-slicer/wasm";
import { useEffect, useId } from "react";
import { eraseAllSeam, useSeamBrush } from "../state/seamPainting";
import { useApp } from "../state/store";
import { enterGizmo, leaveGizmo } from "../state/undoRedo";
import "./colorPainting.css";

const TOOLS: [name: string, tool: "circle" | "sphere"][] = [
  ["Circle", "circle"],
  ["Sphere", "sphere"],
];

/** GLGizmoSeam's window (`GLGizmoSeam.cpp:46, 197-260`): Circle/Sphere, Brush size 0.05..8, Vertical, Erase all. */
export function SeamPaintingPanel({ object, onClose }: { object: SceneObject; onClose: () => void }) {
  const slicing = useApp((state) => state.slice.status === "slicing");
  const titleId = useId();
  const brush = useSeamBrush();
  useEffect(() => {
    enterGizmo();
    void useApp
      .getState()
      .plater?.beginPaintTool(object.id, "seam")
      .catch(() => undefined);
    return () => {
      void leaveGizmo();
      void useApp
        .getState()
        .plater?.closePaintTool(object.id, "seam")
        .catch(() => undefined);
    };
  }, [object.id]);
  return (
    <section className="popup color-painting support-painting" aria-labelledby={titleId}>
      <header className="dialog-header">
        <div className="dialog-heading">
          <h1 id={titleId}>Seam painting</h1>
        </div>
      </header>
      <div className="dialog-body">
        <span id={`${titleId}-tool`}>Tool type</span>
        <div className="paint-tools" role="group" aria-label="Tool type">
          {TOOLS.map(([name, tool]) => (
            <button
              key={name}
              type="button"
              className="button"
              title={name}
              aria-label={name}
              aria-pressed={brush.tool === tool}
              onClick={() => useSeamBrush.setState({ tool })}
            >
              {name}
            </button>
          ))}
        </div>
        <label className="paint-slider">
          <span>Brush size</span>
          <input
            type="range"
            min="0.05"
            max="8"
            step="0.05"
            value={brush.radius}
            onChange={(event) => useSeamBrush.setState({ radius: Number(event.target.value) })}
          />
          <input
            type="number"
            aria-label="Brush size value"
            min="0.05"
            max="8"
            step="0.05"
            value={brush.radius}
            onChange={(event) => {
              const radius = Number(event.target.value);
              if (Number.isFinite(radius)) useSeamBrush.setState({ radius: Math.min(8, Math.max(0.05, radius)) });
            }}
          />
        </label>
        <div className="paint-checks">
          <label>
            <input
              type="checkbox"
              checked={brush.verticalOnly}
              onChange={(event) => useSeamBrush.setState({ verticalOnly: event.target.checked })}
            />
            Vertical
          </label>
        </div>
        <div className="paint-actions">
          <button
            type="button"
            className="button"
            disabled={!object.painted.seam || slicing}
            onClick={() => void eraseAllSeam(object.id)}
          >
            Erase all
          </button>
          <button type="button" className="button" onClick={onClose}>
            Done
          </button>
        </div>
      </div>
    </section>
  );
}
