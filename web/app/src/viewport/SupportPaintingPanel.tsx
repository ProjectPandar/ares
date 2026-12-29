import type { SceneObject } from "@ares-slicer/wasm";
import { useEffect, useId } from "react";
import { applyGapFill, useGapFill } from "../state/gapFill";
import { eraseAllSupport, type SupportTool, useSupportBrush } from "../state/supportPainting";
import { useApp } from "../state/store";
import { enterGizmo, leaveGizmo } from "../state/undoRedo";
import { tabValues } from "../state/typedSettings";
import "./supportPainting.css";

const TOOLS: [name: string, tool?: SupportTool][] = [
  ["Circle", "circle"],
  ["Sphere", "sphere"],
  ["Fill", "fill"],
  ["Gap Fill", "gapFill"],
];

/** GLGizmoFdmSupports' window (GLGizmoFdmSupports.cpp:205-491): tools, overhang filter, highlight and Erase all. */
export function SupportPaintingPanel({ object, onClose }: { object: SceneObject; onClose: () => void }) {
  const slicing = useApp((state) => state.slice.status === "slicing");
  const typed = useApp((state) => state.typedSettings);
  const overrides = useApp((state) => state.processDraft);
  const settings = useApp((state) => state.scene?.settings);
  const values = typed && settings ? tabValues(settings, typed, "process") : null;
  const option = (key: string) => object.options?.[key] ?? overrides[key] ?? values?.[key];
  const enabled = object.enableSupport ?? option("enable_support");
  const supportEnabled = enabled === true || enabled === 1 || enabled === "1";
  const supportType = String(option("support_type") ?? "");
  const autoSupport = supportEnabled && (supportType.endsWith("(auto)") || supportType === "auto");
  const threshold = autoSupport ? Number(option("support_threshold_angle") ?? 0) : 0;
  useEffect(() => {
    enterGizmo();
    void useApp
      .getState()
      .plater?.beginPaintTool(object.id, "support")
      .catch(() => undefined);
    return () => {
      void leaveGizmo();
      void useApp
        .getState()
        .plater?.closePaintTool(object.id, "support")
        .catch(() => undefined);
    };
  }, [object.id]);
  const titleId = useId();
  const brush = useSupportBrush();
  const gapArea = useGapFill((state) => state.gapArea);
  // `on_set_state(On)` resets the highlight angle to the support threshold once when the tool opens.
  // oxlint-disable-next-line react-hooks/exhaustive-deps
  useEffect(() => useSupportBrush.setState({ highlightAngle: Number.isFinite(threshold) ? threshold : 0 }), []);
  return (
    <section className="popup color-painting support-painting" aria-labelledby={titleId}>
      <header className="dialog-header">
        <div className="dialog-heading">
          <h1 id={titleId}>Support Painting</h1>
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
              aria-pressed={tool !== undefined && brush.tool === tool}
              disabled={!tool}
              onClick={() => tool && useSupportBrush.setState({ tool })}
            >
              {name}
            </button>
          ))}
        </div>
        {(brush.tool === "circle" || brush.tool === "sphere") && (
          <>
            <label className="paint-slider">
              <span>Brush size</span>
              <input
                type="range"
                min="0.4"
                max="8"
                step="0.2"
                value={brush.radius}
                onChange={(event) => useSupportBrush.setState({ radius: Number(event.target.value) })}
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
                  if (Number.isFinite(radius)) useSupportBrush.setState({ radius });
                }}
              />
            </label>
            <div className="paint-checks">
              <label>
                <input
                  type="checkbox"
                  checked={brush.verticalOnly}
                  onChange={(event) =>
                    useSupportBrush.setState({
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
                    useSupportBrush.setState({
                      horizontalOnly: event.target.checked,
                      verticalOnly: event.target.checked ? false : brush.verticalOnly,
                    })
                  }
                />
                Horizontal
              </label>
            </div>
          </>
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
              onChange={(event) => useSupportBrush.setState({ smartFillAngle: Number(event.target.value) })}
            />
            <span>{Math.round(brush.smartFillAngle)}°</span>
          </label>
        )}
        {brush.tool === "gapFill" && (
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
        )}
        {brush.tool !== "gapFill" && (
          <label className="paint-check">
            <input
              type="checkbox"
              checked={brush.overhangOnly}
              onChange={(event) => useSupportBrush.setState({ overhangOnly: event.target.checked })}
            />
            On highlighted overhangs only
          </label>
        )}
        <label className="paint-slider">
          <span>Highlight overhangs</span>
          <input
            type="range"
            min="0"
            max="90"
            step="1"
            value={brush.highlightAngle}
            onChange={(event) => useSupportBrush.setState({ highlightAngle: Number(event.target.value) })}
          />
          <span>{Math.round(brush.highlightAngle)}°</span>
        </label>
        <div className="paint-actions">
          {brush.tool === "gapFill" && (
            <button
              type="button"
              className="button"
              disabled={slicing}
              onClick={() => void applyGapFill(object.id, "support")}
            >
              Apply
            </button>
          )}
          <button
            type="button"
            className="button"
            disabled={!object.painted.support || slicing}
            onClick={() => void eraseAllSupport(object.id)}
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
