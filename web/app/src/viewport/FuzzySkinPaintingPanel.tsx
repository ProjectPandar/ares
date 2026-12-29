import type { SceneObject } from "@ares-slicer/wasm";
import { useEffect, useId } from "react";
import { enablePaintedFuzzySkin, eraseAllFuzzy, useFuzzyBrush } from "../state/fuzzyPainting";
import { useApp } from "../state/store";
import { tabValues } from "../state/typedSettings";
import { enterGizmo, leaveGizmo } from "../state/undoRedo";
import "./colorPainting.css";

const TOOLS: [name: string, tool: "circle" | "sphere" | "triangle" | "fill"][] = [
  ["Circle", "circle"],
  ["Sphere", "sphere"],
  ["Triangle", "triangle"],
  ["Fill", "fill"],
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
  useEffect(() => {
    enterGizmo();
    void useApp
      .getState()
      .plater?.beginPaintTool(object.id, "fuzzy")
      .catch(() => undefined);
    return () => {
      void leaveGizmo();
      void useApp
        .getState()
        .plater?.closePaintTool(object.id, "fuzzy")
        .catch(() => undefined);
    };
  }, [object.id]);
  return (
    <section className="popup color-painting support-painting" aria-labelledby={titleId}>
      <header className="dialog-header">
        <div className="dialog-heading">
          <h1 id={titleId}>Paint-on fuzzy skin</h1>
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
              onClick={() => useFuzzyBrush.setState({ tool })}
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
            <button type="button" className="link-button" onClick={() => void enablePaintedFuzzySkin(object.id)}>
              Enable painted fuzzy skin for this object
            </button>
          </div>
        )}
        <div className="paint-actions">
          <button
            type="button"
            className="button"
            disabled={!object.painted.fuzzy || slicing}
            onClick={() => void eraseAllFuzzy(object.id)}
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
