import { useEffect, useRef, useState } from "react";
import { saveConfig } from "../../state/persistence";
import { leaveGizmo } from "../../state/undoRedo";
import { useAssemblyTool } from "./useAssemblyTool";
import "./measure.css";

/** Controlled two-decimal field that commits only when the typed value changed. */
function NumberField({
  label,
  value,
  disabled,
  onCommit,
}: {
  label: string;
  value: number;
  disabled?: boolean;
  onCommit: (value: number) => void;
}) {
  const formatted = value.toFixed(2);
  const [text, setText] = useState(formatted);
  const base = useRef(formatted);
  const focused = useRef(false);
  useEffect(() => {
    if (!focused.current) setText(formatted);
  }, [formatted]);
  const finish = (input?: HTMLInputElement) => {
    if (!focused.current) return;
    focused.current = false;
    const next = input?.value ?? text;
    const parsed = Number(next);
    if (next.trim() === "" || next === base.current || parsed === Number(base.current) || !Number.isFinite(parsed)) {
      setText(formatted);
      return;
    }
    base.current = next;
    onCommit(parsed);
    setText(formatted);
  };
  return (
    <input
      type="number"
      aria-label={label}
      disabled={disabled}
      value={text}
      onFocus={(event) => {
        focused.current = true;
        base.current = event.currentTarget.value;
      }}
      onChange={(event) => setText(event.target.value)}
      onBlur={(event) => finish(event.currentTarget)}
      onKeyDown={(event) => {
        if (event.key === "Enter") event.currentTarget.blur();
      }}
    />
  );
}

/** GLGizmoAssembly's ONLY_ASSEMBLY window (`GLGizmoAssembly.cpp`, v2.5.5). */
export function AssemblyTool({
  viewport,
  onClose,
}: {
  viewport: import("../Viewport").Viewport | null;
  onClose: () => void;
}) {
  const {
    plater,
    state,
    setState,
    setError,
    setHover,
    hover,
    hoverPoint,
    pending,
    error,
    flip,
    setFlip,
    angle,
    setAngle,
    action,
    busy,
    buffered,
    bothPlanes,
    face,
    point,
    commitParallel,
    commitAngle,
    xyz,
  } = useAssemblyTool(viewport, onClose);
  return (
    <section
      className="popup measure-panel"
      aria-label="Assemble"
      data-measure-hover={hover?.label ?? ""}
      data-measure-point={hoverPoint ? hoverPoint.join(",") : ""}
    >
      <header className="dialog-header">
        <div className="dialog-heading">
          <h1>Assemble</h1>
        </div>
        <div className="measure-units" role="group" aria-label="Units">
          <button
            type="button"
            className="button"
            aria-pressed={!state?.useInches}
            onClick={() => {
              saveConfig({ useInches: false });
              void plater
                ?.measureSetInches(false)
                .then(setState)
                .catch((reason: unknown) => setError(String(reason)));
            }}
          >
            mm
          </button>
          <button
            type="button"
            className="button"
            aria-pressed={!!state?.useInches}
            onClick={() => {
              saveConfig({ useInches: true });
              void plater
                ?.measureSetInches(true)
                .then(setState)
                .catch((reason: unknown) => setError(String(reason)));
            }}
          >
            in
          </button>
        </div>
      </header>
      <div className="dialog-body">
        <label className="measure-selection">
          Mode
          <select
            aria-label="Mode"
            value={state?.assemblyMode ?? "face"}
            onChange={(event) => {
              const mode = event.target.value as "face" | "point";
              void (async () => {
                if (!plater) return;
                try {
                  const next = await plater.assembleSetMode(mode);
                  setState(next);
                  setHover(null);
                  setAngle(0);
                } catch (reason) {
                  setError(String(reason));
                }
              })();
            }}
          >
            <option value="face">Face and face assembly</option>
            <option value="point">Point and point assembly</option>
          </select>
        </label>
        {state && (
          <p className="measure-hint" style={{ whiteSpace: "pre-line" }}>
            {state.tip}
          </p>
        )}
        {[0, 1].map((index) => {
          const feature = state?.selection[index] ?? null;
          return (
            <div key={index} className={`measure-selection measure-${index === 0 ? "first" : "second"}`}>
              <span className="measure-selection-label">
                {state?.captions[index] ?? (index === 0 ? "Selection 1" : "Selection 2")}
              </span>
              <span className="measure-selection-value">{feature?.label ?? "None"}</span>
              {feature && (
                <button
                  type="button"
                  className="button measure-reset"
                  aria-label={`Reset Selection ${index + 1}`}
                  onClick={() => void busy(() => plater!.measureReset(index === 0 ? 1 : 2)).then(setState)}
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
        {face && bothPlanes && state && (
          <>
            <div className="measure-actions">
              <button
                type="button"
                className="button"
                disabled={!state.assemblyAction?.canSetToCenterCoincidence}
                onClick={() => void action("center_coincidence", 0, "RotateThenMoveInMeasure")}
              >
                Center coincidence
              </button>
              <button
                type="button"
                className="button"
                disabled={!state.assemblyAction?.canSetToParallel}
                onClick={() => void action("parallel", 0, "RotateInMeasure")}
              >
                Parallel
              </button>
            </div>
            <label className="measure-selection">
              <input
                type="checkbox"
                checked={flip}
                onChange={(event) => {
                  setFlip(event.target.checked);
                  void action("reverse_rotation", 0, "ReverseRotateInMeasure");
                }}
              />
              Flip by Face 2
            </label>
            {state.assemblyAction?.hasParallelDistance && (
              <label className="measure-selection">
                Parallel distance:
                <NumberField label="Parallel distance" value={state.parallelDistance} onCommit={commitParallel} />
              </label>
            )}
            {state.assemblyAction?.canAroundCenterOfFaces && (
              <label className="measure-selection">
                Rotate around center:
                <NumberField label="Rotate around center" value={angle} onCommit={commitAngle} />°
              </label>
            )}
          </>
        )}
        {point && state && state.rows.length > 0 && (
          <table className="measure-table" aria-label="Measurements">
            <tbody>
              {state.rows.map((row) => (
                <tr key={row.label}>
                  <th>{row.label}</th>
                  <td>{row.value}</td>
                  <td>
                    <button
                      type="button"
                      className="button measure-copy"
                      aria-label={`Copy ${row.label}`}
                      onClick={() =>
                        navigator.clipboard?.writeText(`${row.label}: ${row.value}`).catch(() => undefined)
                      }
                    >
                      Copy
                    </button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
        {point && buffered && (
          <div className="measure-xyz" aria-label="Distance XYZ coordinates">
            {(["X", "Y", "Z"] as const).map((axis, index) => (
              <label key={axis}>
                {axis}
                <NumberField
                  label={`Distance ${axis}`}
                  value={buffered[index]}
                  disabled={!state?.xyzEnabled[index]}
                  onCommit={(value) => void xyz(index, value)}
                />
              </label>
            ))}
          </div>
        )}
        {state?.warnings.map((warning) => (
          <p key={warning} className="measure-error" role="alert" style={{ whiteSpace: "pre-line" }}>
            {warning}
          </p>
        ))}
        {pending > 0 && (
          <div className="measure-busy" role="status">
            Assembling…
          </div>
        )}
        {error && (
          <div className="measure-error" role="alert">
            {error}
          </div>
        )}
        <div className="measure-actions">
          <button
            type="button"
            className="button"
            onClick={() => {
              void leaveGizmo();
              onClose();
            }}
          >
            Done
          </button>
        </div>
      </div>
    </section>
  );
}
