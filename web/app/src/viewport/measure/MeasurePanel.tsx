import type { MeasureState, Vec3 } from "@ares-slicer/wasm";
import { useEffect, useRef } from "react";
import type { Viewport } from "../Viewport";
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
  reset,
  inches,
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
  editingScale: { value: string } | null;
  setEditingScale: (value: { value: string } | null) => void;
  scaleAll: () => Promise<void>;
  reset: (which: 1 | 2) => void;
  inches: (useInches: boolean) => void;
  onClose: () => void;
  viewport: Viewport | null;
}) {
  const copy = (label: string, value: string) => {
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
  const scaleDialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const dialog = scaleDialog.current;
    if (!dialog) return;
    if (editingScale && !dialog.open) dialog.showModal();
    if (!editingScale && dialog.open) dialog.close();
  }, [editingScale]);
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
          <button type="button" className="button" aria-pressed={!state?.useInches} onClick={() => inches(false)}>
            mm
          </button>
          <button type="button" className="button" aria-pressed={!!state?.useInches} onClick={() => inches(true)}>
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
                  onClick={() => reset(index === 0 ? 1 : 2)}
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
        <table className="measure-table" aria-label="Measurements">
          <tbody>
            {(state?.rows ?? []).map((row) => (
              <tr key={row.label}>
                <th>{row.label}</th>
                <td>{row.value}</td>
                <td>
                  <button
                    type="button"
                    className="button measure-copy"
                    aria-label={`Copy ${row.label}`}
                    onClick={() => copy(row.label, row.value)}
                  >
                    Copy
                  </button>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
        {buffered && (
          <div className="measure-xyz" aria-label="Distance XYZ coordinates">
            {(["X", "Y", "Z"] as const).map((axis, index) => (
              <label key={axis}>
                {axis}
                <input
                  type="number"
                  aria-label={`Distance ${axis}`}
                  value={buffered[index].toFixed(2)}
                  disabled
                  readOnly
                />
              </label>
            ))}
          </div>
        )}
        <details className="measure-shortcuts">
          <summary>Shortcuts</summary>
          <ul>
            <li>Left mouse button — Select</li>
            <li>Shift + Left mouse button — Select point</li>
            <li>Delete — Restart selection</li>
            <li>Esc — Cancel a feature until exit</li>
          </ul>
        </details>
        {pending > 0 && (
          <div className="measure-busy" role="status">
            Measuring…
          </div>
        )}
        {error && (
          <div className="measure-error" role="alert">
            {error}
          </div>
        )}
        <p className="measure-hint">Click a vertex, edge, circle or plane. Shift+Click selects a point on it.</p>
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
                  onClick={() => setEditingScale({ value: (label.value ?? 0).toFixed(3) })}
                >
                  Edit to scale
                </button>
              )}
            </div>
          );
        })}
      {editingScale && (
        <dialog
          ref={scaleDialog}
          className="dialog measure-scale-popup"
          aria-label="Edit to scale"
          onCancel={(event) => {
            event.preventDefault();
            setEditingScale(null);
          }}
        >
          <input
            type="number"
            aria-label="Scale value"
            autoFocus
            value={editingScale ? editingScale.value : ""}
            onChange={(event) => setEditingScale({ value: event.target.value })}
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
        </dialog>
      )}
    </section>
  );
}
