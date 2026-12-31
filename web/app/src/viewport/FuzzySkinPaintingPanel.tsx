import type { SceneObject } from "@ares-slicer/wasm";
import { useId } from "react";
import { enablePaintedFuzzySkin, eraseAllFuzzy, useFuzzyBrush } from "../state/fuzzyPainting";
import { useApp } from "../state/store";
import { tabValues } from "../state/typedSettings";
import { showToolError } from "../state/toolError";
import { PaintActions } from "./PaintActions";
import { PaintTools, type PaintToolEntry } from "./PaintTools";
import { fuzzyShortcuts } from "./paintShortcuts";
import { usePaintTool } from "./usePaintTool";
import "./colorPainting.css";

const TOOLS: PaintToolEntry<"circle" | "sphere" | "triangle" | "fill">[] = [
  { name: "Circle", tool: "circle", icon: "circle_paint" },
  { name: "Sphere", tool: "sphere", icon: "toolbar_modifier_sphere" },
  { name: "Triangle", tool: "triangle", icon: "triangle_paint" },
  { name: "Fill", tool: "fill", icon: "fill_paint" },
];

/** GLGizmoFuzzySkin's window (`GLGizmoFuzzySkin.cpp:56-89, 200-355`): tools, smart fill angle, warning link. */
export function FuzzySkinPaintingPanel({ object, onClose }: { object: SceneObject; onClose: () => void }) {
  const slicing = useApp((state) => state.slice.status === "slicing");
  const typed = useApp((state) => state.typedSettings);
  const overrides = useApp((state) => state.processDraft);
  const settings = useApp((state) => state.scene?.settings);
  const values = typed && settings ? tabValues(settings, typed, "process") : null;
  const effective = object.options?.fuzzy_skin ?? overrides.fuzzy_skin ?? values?.fuzzy_skin ?? "disabled_fuzzy";
  const warning = String(effective) === "disabled_fuzzy";
  const titleId = useId();
  const brush = useFuzzyBrush();
  usePaintTool(object.id, "fuzzy", onClose);
  const run = (work: Promise<unknown>) => void work.catch(showToolError);
  return (
    <section className="popup color-painting support-painting" aria-labelledby={titleId}>
      <header className="dialog-header">
        <div className="dialog-heading">
          <h1 id={titleId}>Paint-on fuzzy skin</h1>
        </div>
      </header>
      <div className="dialog-body">
        <span id={`${titleId}-tool`}>Tool type</span>
        <PaintTools tools={TOOLS} selected={brush.tool} onSelect={(tool) => useFuzzyBrush.setState({ tool })} />
        {(brush.tool === "circle" || brush.tool === "sphere") && (
          <label className="paint-slider">
            <span>Brush size</span>
            <input
              type="range"
              min="0.4"
              max="8"
              step="0.2"
              value={brush.radius}
              onChange={(event) => useFuzzyBrush.setState({ radius: Number(event.target.value) })}
            />
            <input
              type="number"
              aria-label="Brush size value"
              min="0.4"
              max="8"
              step="0.05"
              value={brush.radius}
              onChange={(event) => {
                const radius = Number(event.target.value);
                if (Number.isFinite(radius)) useFuzzyBrush.setState({ radius: radius });
              }}
            />
          </label>
        )}
        {brush.tool === "fill" && (
          <label className="paint-slider">
            <span>Smart fill angle</span>
            <input
              type="range"
              min="0"
              max="90"
              step="1"
              value={brush.smartFillAngle}
              onChange={(event) => useFuzzyBrush.setState({ smartFillAngle: Number(event.target.value) })}
            />
            <span>{Math.round(brush.smartFillAngle)}°</span>
          </label>
        )}
        {warning && (
          <div className="fuzzy-warning">
            <p>Warning: Fuzzy skin is disabled, painted fuzzy skin will not take effect!</p>
            <button type="button" className="link-button" onClick={() => run(enablePaintedFuzzySkin(object.id))}>
              Enable painted fuzzy skin for this object
            </button>
          </div>
        )}
        <PaintActions
          onClose={onClose}
          erase={() => run(eraseAllFuzzy(object.id))}
          eraseDisabled={!object.painted.fuzzy || slicing}
          shortcuts={fuzzyShortcuts(brush.tool)}
        />
      </div>
    </section>
  );
}
