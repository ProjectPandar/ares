import type { SceneObject } from "@ares-slicer/wasm";
import { useId } from "react";
import { eraseAllSeam, useSeamBrush } from "../state/seamPainting";
import { useApp } from "../state/store";
import { showToolError } from "../state/toolError";
import { PaintActions } from "./PaintActions";
import { PaintTools, type PaintToolEntry } from "./PaintTools";
import { seamShortcuts } from "./paintShortcuts";
import { usePaintTool } from "./usePaintTool";
import "./colorPainting.css";

const TOOLS: PaintToolEntry<"circle" | "sphere">[] = [
  { name: "Circle", tool: "circle", icon: "circle_paint" },
  { name: "Sphere", tool: "sphere", icon: "toolbar_modifier_sphere" },
];

/** GLGizmoSeam's window (`GLGizmoSeam.cpp:46, 197-260`): Circle/Sphere, Brush size 0.05..8, Vertical, Erase all. */
export function SeamPaintingPanel({ object, onClose }: { object: SceneObject; onClose: () => void }) {
  const slicing = useApp((state) => state.slice.status === "slicing");
  const titleId = useId();
  const brush = useSeamBrush();
  usePaintTool(object.id, "seam", onClose);
  const run = (work: Promise<unknown>) => void work.catch(showToolError);
  return (
    <section className="popup color-painting support-painting" aria-labelledby={titleId}>
      <header className="dialog-header">
        <div className="dialog-heading">
          <h1 id={titleId}>Seam painting</h1>
        </div>
      </header>
      <div className="dialog-body">
        <span id={`${titleId}-tool`}>Tool type</span>
        <PaintTools tools={TOOLS} selected={brush.tool} onSelect={(tool) => useSeamBrush.setState({ tool })} />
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
        <PaintActions
          onClose={onClose}
          erase={() => run(eraseAllSeam(object.id))}
          eraseDisabled={!object.painted.seam || slicing}
          shortcuts={seamShortcuts(brush.tool)}
        />
      </div>
    </section>
  );
}
