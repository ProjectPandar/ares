import type { MeasureState, Vec3 } from "@ares-slicer/wasm";
import type { Viewport } from "../Viewport";
import { MeasureDetails } from "./MeasureDetails";
import type { MeasureLabel } from "./overlay";

export function MeasurePanel({
  state,
  hoverLabel,
  hoverPoint,
  pending,
  error,
  buffered,
  labels,
  editingScale,
  setEditingScale,
  scaleAll,
  onReset,
  onInches,
  onClose,
  viewport,
}: {
  state: MeasureState | null;
  hoverLabel: string;
  hoverPoint: [number, number, number] | null;
  pending: number;
  error: string | null;
  buffered: Vec3 | null;
  labels: MeasureLabel[];
  editingScale: { value: string; old: number } | null;
  setEditingScale: (value: { value: string; old: number } | null) => void;
  scaleAll: () => Promise<void>;
  onReset: (which: 1 | 2) => void;
  onInches: (useInches: boolean) => void;
  onClose: () => void;
  viewport: Viewport | null;
}) {
  const copyRow = (label: string, value: string) => {
    const text = `${label}: ${value}`;
    if (navigator.clipboard) {
      void navigator.clipboard.writeText(text).catch(() => undefined);
      return;
    }
    const area = document.createElement("textarea");
    area.value = text;
    document.body.append(area);
    area.select();
    document.execCommand("copy");
    area.remove();
  };
  return (
    <section
      className="popup measure-panel"
      aria-label="Measure"
      data-measure-hover={hoverLabel}
      data-measure-point={hoverPoint ? hoverPoint.join(",") : ""}
    >
      <header className="dialog-header">
        <div className="dialog-heading">
          <h1>Measure</h1>
        </div>
        <div className="measure-units" role="group" aria-label="Units">
          <button type="button" className="button" aria-pressed={!state?.useInches} onClick={() => onInches(false)}>
            mm
          </button>
          <button type="button" className="button" aria-pressed={!!state?.useInches} onClick={() => onInches(true)}>
            in
          </button>
        </div>
      </header>
      <div className="dialog-body">
        {[0, 1].map((index) => {
          const feature = state?.selection[index] ?? null;
          return (
            <div key={index} className={`measure-selection measure-${index === 0 ? "first" : "second"}`}>
              <span className="measure-selection-label">Selection {index + 1}</span>
              <span className="measure-selection-value">{feature?.label ?? "None"}</span>
              {feature && (
                <button
                  type="button"
                  className="button measure-reset"
                  aria-label={`Reset Selection ${index + 1}`}
                  onClick={() => onReset(index === 0 ? 1 : 2)}
                >
                  Reset
                </button>
              )}
            </div>
          );
        })}
        {state?.showResetTip && (
          <p className="measure-reset-tip" role="status">
            {"Feature 1 has been reset, \nfeature 2 has been feature 1"}
          </p>
        )}
        <MeasureDetails state={state} buffered={buffered} pending={pending} error={error} onCopy={copyRow} />
        <div className="measure-actions">
          <button type="button" className="button" onClick={onClose}>
            Done
          </button>
        </div>
      </div>
      {viewport &&
        labels.map((label) => {
          const [x, y] = viewport.worldToClient(label.position);
          return (
            <div key={label.key} className="measure-dimension-label" style={{ left: x, top: y }}>
              <span>{label.text}</span>
              {label.edit && (
                <button
                  type="button"
                  className="measure-edit-scale"
                  aria-label="Edit to scale"
                  onClick={() => setEditingScale({ value: (label.value ?? 0).toFixed(3), old: label.value ?? 0 })}
                >
                  Edit to scale
                </button>
              )}
            </div>
          );
        })}
      {editingScale && (
        <div className="measure-scale-popup" role="dialog" aria-label="Edit to scale">
          <input
            type="number"
            aria-label="Scale value"
            autoFocus
            value={editingScale.value}
            onChange={(event) => setEditingScale({ ...editingScale, value: event.target.value })}
            onKeyDown={(event) => {
              event.stopPropagation();
              if (event.key === "Enter") {
                event.preventDefault();
                void scaleAll();
              } else if (event.key === "Escape") {
                event.preventDefault();
                setEditingScale(null);
              }
            }}
          />
          <button type="button" className="button" onClick={() => void scaleAll()}>
            Scale all
          </button>
          <button type="button" className="button" onClick={() => setEditingScale(null)}>
            Cancel
          </button>
        </div>
      )}
    </section>
  );
}
