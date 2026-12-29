import type { MeasureFeatureView, MeasureState } from "@ares-slicer/wasm";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { applyLayout } from "../../state/plates";
import { saveConfig, storedConfig } from "../../state/persistence";
import { useApp } from "../../state/store";
import { discardSnapshot, enterGizmo, leaveGizmo, takeSnapshot } from "../../state/undoRedo";
import type { Viewport } from "../Viewport";
import { gripperPoint } from "./gripper";
import { buildMeasureOverlay } from "./overlay";
import { measureSelectionMode, measureTargets, targetTriples } from "./selection";
import "./measure.css";

type Hit = { target: [number, number, number]; face: number; point: [number, number, number] };

/** GLGizmoAssembly's ONLY_ASSEMBLY window (`GLGizmoAssembly.cpp`, v2.5.5). */
export function AssemblyTool({ viewport, onClose }: { viewport: Viewport | null; onClose: () => void }) {
  const plater = useApp((s) => s.plater);
  const scene = useApp((s) => s.scene);
  const filamentSelection = useApp((s) => s.filamentSelection);
  const [state, setState] = useState<MeasureState | null>(null);
  const [hover, setHover] = useState<MeasureFeatureView | null>(null);
  const [hoverPoint, setHoverPoint] = useState<[number, number, number] | null>(null);
  const [pending, setPending] = useState(0);
  const [error, setError] = useState<string | null>(null);
  const [flip, setFlip] = useState(false);
  const [angleInput, setAngleInput] = useState("");
  const stateRef = useRef<MeasureState | null>(null);
  const hoverRef = useRef<MeasureFeatureView | null>(null);
  const shiftRef = useRef(false);
  const pendingRef = useRef(0);
  const targets = useMemo(() => measureTargets(scene, filamentSelection), [scene, filamentSelection]);
  const triples = useMemo(() => targetTriples(targets), [targets]);
  const selectionMode = useMemo(() => measureSelectionMode(targets), [targets]);
  const triplesRef = useRef(triples);
  const modeRef = useRef(selectionMode);
  const busy = useCallback(<T,>(run: () => Promise<T>): Promise<T> => {
    pendingRef.current += 1;
    setPending(pendingRef.current);
    return run().finally(() => {
      pendingRef.current -= 1;
      setPending(pendingRef.current);
    });
  }, []);
  useEffect(() => {
    stateRef.current = state;
    hoverRef.current = hover;
    triplesRef.current = triples;
    modeRef.current = selectionMode;
  }, [state, hover, triples, selectionMode]);
  useEffect(() => {
    if (!plater) return;
    enterGizmo();
    let cancelled = false;
    void (async () => {
      try {
        const next = await busy(() =>
          plater.assembleOpen(triplesRef.current, storedConfig.useInches ?? false, modeRef.current),
        );
        if (!cancelled) setState(next);
      } catch (reason) {
        if (!cancelled) setError(String(reason));
      }
    })();
    return () => {
      cancelled = true;
      void plater.measureClose().catch(() => undefined);
      viewport?.setMeasureOverlay(null);
      viewport?.setMeasureSelection(null);
      void leaveGizmo();
    };
  }, [plater, viewport, busy]);
  useEffect(() => {
    viewport?.setMeasureSelection(triples);
  }, [viewport, triples]);
  useEffect(() => {
    if (!plater) return;
    let cancelled = false;
    void (async () => {
      try {
        const next = await plater.assembleSetSelection(triples, selectionMode);
        if (!cancelled) setState(next);
      } catch {
        // session may close while the request is in flight
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [plater, triples, selectionMode]);
  useEffect(() => {
    if (!plater || !scene) return;
    let cancelled = false;
    void (async () => {
      try {
        const next = await plater.assembleState();
        if (!cancelled) setState(next);
      } catch {
        // session may close while the request is in flight
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [plater, scene]);
  useEffect(() => {
    if (!viewport) return;
    viewport.setMeasureOverlay(state ? buildMeasureOverlay(state, hover, hoverPoint, null, viewport) : null);
  }, [viewport, state, hover, hoverPoint]);
  useEffect(() => {
    if (!plater || !viewport) return;
    const canvas = viewport.container.querySelector("canvas");
    if (!canvas) return;
    const controller = new AbortController();
    const { signal } = controller;
    let latest: Hit | null = null;
    let latestClient: [number, number] | null = null;
    let dirty = false;
    let hovering = false;
    const refresh = () => {
      dirty = true;
      void runHover();
    };
    const runHover = async () => {
      if (hovering) return;
      hovering = true;
      while (dirty && !controller.signal.aborted) {
        dirty = false;
        const hit = latest;
        if (!hit || !latestClient) {
          setHover(null);
          setHoverPoint(null);
          continue;
        }
        try {
          const feature = await plater.measureHover(hit.target, hit.face, hit.point);
          if (controller.signal.aborted) continue;
          setHover(feature);
          if (feature && shiftRef.current) {
            const ray = viewport.measureRay(latestClient[0], latestClient[1]);
            setHoverPoint(gripperPoint(feature, ray, viewport.measurePixelSize(hit.point)));
          } else setHoverPoint(null);
        } catch {
          if (!controller.signal.aborted) setHover(null);
        }
      }
      hovering = false;
    };
    canvas.addEventListener(
      "pointerdown",
      (event) => {
        if (event.button === 0) down = { x: event.clientX, y: event.clientY };
      },
      { signal },
    );
    let down: { x: number; y: number } | null = null;
    canvas.addEventListener(
      "pointerup",
      (event) => {
        if (event.button !== 0 || event.ctrlKey || event.metaKey) return;
        const start = down;
        down = null;
        if (!start || Math.hypot(event.clientX - start.x, event.clientY - start.y) > 4) return;
        const hit = viewport.measureHit(event.clientX, event.clientY);
        if (!hit) return;
        setError(null);
        const pointSelection = event.shiftKey;
        let point = hit.point;
        if (pointSelection && hoverRef.current) {
          const ray = viewport.measureRay(event.clientX, event.clientY);
          point = gripperPoint(hoverRef.current, ray, viewport.measurePixelSize(hit.point)) ?? hit.point;
        }
        void busy(() => plater.measurePick(hit.target, hit.face, point, pointSelection))
          .then(setState)
          .catch((reason: unknown) => setError(String(reason)));
      },
      { capture: true, signal },
    );
    canvas.addEventListener(
      "pointermove",
      (event) => {
        latestClient = [event.clientX, event.clientY];
        if (event.buttons !== 0) return;
        latest = viewport.measureHit(event.clientX, event.clientY);
        refresh();
      },
      { signal },
    );
    canvas.addEventListener(
      "pointerleave",
      () => {
        latest = null;
        latestClient = null;
        refresh();
      },
      { signal },
    );
    return () => controller.abort();
  }, [viewport, plater, busy]);
  useEffect(() => {
    if (!plater) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Shift") {
        shiftRef.current = event.type === "keydown";
        if (!shiftRef.current) setHoverPoint(null);
        return;
      }
      const target = event.target as HTMLElement | null;
      if (target?.closest("input,textarea,select")) return;
      if (event.key === "Escape") {
        event.preventDefault();
        event.stopImmediatePropagation();
        void (async () => {
          try {
            const { handled, state: next } = await busy(() => plater.measureEscape());
            setHover(null);
            setState(next);
            if (!handled) onClose();
          } catch (reason) {
            setError(String(reason));
          }
        })();
      } else if (event.key === "Delete" || event.key === "Backspace") {
        event.preventDefault();
        event.stopImmediatePropagation();
        setHover(null);
        void (async () => {
          try {
            setState(await busy(() => plater.measureReset(0)));
          } catch (reason) {
            setError(String(reason));
          }
        })();
      }
    };
    window.addEventListener("keydown", onKey, true);
    window.addEventListener("keyup", onKey, true);
    return () => {
      window.removeEventListener("keydown", onKey, true);
      window.removeEventListener("keyup", onKey, true);
    };
  }, [plater, onClose, busy]);
  useEffect(() => {
    viewport?.setMeasureBusy(pending > 0);
    return () => viewport?.setMeasureBusy(false);
  }, [viewport, pending]);
  const action = async (name: string, value: number, snapshot: string) => {
    if (!plater) return;
    setError(null);
    takeSnapshot(snapshot, true);
    try {
      const layout = await busy(() => plater.assembleAction(name, value));
      applyLayout(layout, useApp.getState().currentPlate);
      setState(await plater.assembleState());
      if (name === "around_center") setAngleInput("");
    } catch (reason) {
      await discardSnapshot();
      setError(String(reason));
    }
  };
  const xyz = async (axis: number, value: number) => {
    if (!plater || !Number.isFinite(value)) return;
    setError(null);
    takeSnapshot("MoveInMeasure", true);
    try {
      const layout = await busy(() => plater.assembleSetXyz(axis, value));
      applyLayout(layout, useApp.getState().currentPlate);
      setState(await plater.assembleState());
    } catch (reason) {
      await discardSnapshot();
      setError(String(reason));
    }
  };
  const commitParallel = (input: string) => {
    const value = Number(input);
    if (!state || !Number.isFinite(value) || Math.abs(value - state.parallelDistance) <= 1e-4) return;
    const mm = state.useInches ? value / 0.0393700787 : value;
    void action("parallel_distance", mm, "SetParallelDistanceInMeasure");
  };
  const commitAngle = () => {
    const value = Number(angleInput);
    if (!Number.isFinite(value) || Math.abs(value) <= 1e-4) return;
    void action("around_center", value, "ReverseRotateInMeasure");
  };
  const bothPlanes = state?.selection[0]?.type === 8 && state?.selection[1]?.type === 8 && state.hitVolumes === 2;
  const face = state?.assemblyMode === "face";
  const point = state?.assemblyMode === "point";
  const buffered = state?.bufferedDistance ?? null;
  const units = state?.units ?? " mm";
  return (
    <section className="popup measure-panel" aria-label="Assemble">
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
              void plater?.measureSetInches(false).then(setState);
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
              void plater?.measureSetInches(true).then(setState);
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
                const next = await plater.assembleSetMode(mode);
                setState(next);
                setHover(null);
                setAngleInput("");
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
                <input
                  type="number"
                  aria-label="Parallel distance"
                  key={`parallel-${state.parallelDistance.toFixed(4)}`}
                  defaultValue={state.parallelDistance.toFixed(2)}
                  onBlur={(event) => commitParallel(event.currentTarget.value)}
                  onKeyDown={(event) => {
                    if (event.key === "Enter") commitParallel(event.currentTarget.value);
                  }}
                />
                {units.trim()}
              </label>
            )}
            {state.assemblyAction?.canAroundCenterOfFaces && (
              <label className="measure-selection">
                Rotate around center:
                <input
                  type="number"
                  aria-label="Rotate around center"
                  value={angleInput}
                  onChange={(event) => setAngleInput(event.target.value)}
                  onBlur={commitAngle}
                  onKeyDown={(event) => {
                    if (event.key === "Enter") commitAngle();
                  }}
                />
                °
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
                <input
                  type="number"
                  aria-label={`Distance ${axis}`}
                  defaultValue={buffered[index].toFixed(2)}
                  disabled={!state?.xyzEnabled[index]}
                  onBlur={(event) => {
                    if (state?.xyzEnabled[index]) void xyz(index, Number(event.target.value));
                  }}
                  onKeyDown={(event) => {
                    if (event.key === "Enter" && state?.xyzEnabled[index])
                      void xyz(index, Number(event.currentTarget.value));
                  }}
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
