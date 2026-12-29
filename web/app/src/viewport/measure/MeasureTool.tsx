import type { MeasureFeatureView, MeasureState } from "@ares-slicer/wasm";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { applyLayout } from "../../state/plates";
import { storedConfig, saveConfig } from "../../state/persistence";
import { useApp } from "../../state/store";
import { discardSnapshot, takeSnapshot } from "../../state/undoRedo";
import type { Viewport } from "../Viewport";
import { gripperPoint } from "./gripper";
import { buildMeasureOverlay, measureLabels } from "./overlay";
import { measureSelectionMode, measureTargets, targetTriples } from "./selection";
import "./measure.css";

type Hit = { target: [number, number, number]; face: number; point: [number, number, number] };
type ScaleEdit = { value: string };

/** GLGizmoMeasure's window: features/centres, points, dimensions, edit-to-scale, units, reset/copy/Done. */
export function MeasureTool({ viewport, onClose }: { viewport: Viewport | null; onClose: () => void }) {
  const plater = useApp((state) => state.plater);
  const scene = useApp((state) => state.scene);
  const filamentSelection = useApp((state) => state.filamentSelection);
  const [state, setState] = useState<MeasureState | null>(null);
  const [hover, setHover] = useState<MeasureFeatureView | null>(null);
  const [hoverPoint, setHoverPoint] = useState<[number, number, number] | null>(null);
  const [hoveredCenter, setHoveredCenter] = useState<number | null>(null);
  const [pending, setPending] = useState(0);
  const [error, setError] = useState<string | null>(null);
  const [editingScale, setEditingScale] = useState<ScaleEdit | null>(null);
  const [, setTick] = useState(0);
  const pendingRef = useRef(0);
  const stateRef = useRef<MeasureState | null>(null);
  const hoverRef = useRef<MeasureFeatureView | null>(null);
  const shiftRef = useRef(false);
  const lastClientRef = useRef<[number, number] | null>(null);
  const editingRef = useRef<ScaleEdit | null>(null);
  const targets = useMemo(() => measureTargets(scene, filamentSelection), [scene, filamentSelection]);
  const triples = useMemo(() => targetTriples(targets), [targets]);
  const selectionMode = useMemo(() => measureSelectionMode(targets), [targets]);
  const triplesRef = useRef(triples);
  const selectionModeRef = useRef(selectionMode);
  useEffect(() => {
    stateRef.current = state;
    hoverRef.current = hover;
    editingRef.current = editingScale;
    triplesRef.current = triples;
    selectionModeRef.current = selectionMode;
  }, [state, hover, editingScale, triples, selectionMode]);

  const busy = useCallback(<T,>(run: () => Promise<T>): Promise<T> => {
    pendingRef.current += 1;
    setPending(pendingRef.current);
    return run().finally(() => {
      pendingRef.current -= 1;
      setPending(pendingRef.current);
    });
  }, []);

  useEffect(() => {
    if (!plater) return;
    let cancelled = false;
    const open = async () => {
      try {
        const next = await busy(() =>
          plater.measureOpen(triplesRef.current, storedConfig.useInches ?? false, selectionModeRef.current),
        );
        if (!cancelled) setState(next);
      } catch (reason) {
        if (!cancelled) setError(String(reason));
      }
    };
    void open();
    return () => {
      cancelled = true;
      void plater.measureClose().catch(() => undefined);
      viewport?.setMeasureOverlay(null);
      viewport?.setMeasureSelection(null);
    };
  }, [plater, viewport, busy]);

  useEffect(() => {
    if (!viewport) return;
    viewport.setMeasureSelection(triples);
  }, [viewport, triples]);

  useEffect(() => {
    if (!plater) return;
    let cancelled = false;
    void (async () => {
      try {
        const next = await plater.measureSetSelection(triples, selectionMode);
        if (!cancelled) setState(next);
      } catch (reason) {
        if (!cancelled) setError(String(reason));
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
        const next = await plater.measureState();
        if (!cancelled) setState(next);
      } catch (reason) {
        if (!cancelled) setError(String(reason));
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [plater, scene]);

  useEffect(() => {
    if (!viewport) return;
    viewport.setMeasureOverlay(state ? buildMeasureOverlay(state, hover, hoverPoint, hoveredCenter, viewport) : null);
  }, [viewport, state, hover, hoverPoint, hoveredCenter]);

  useEffect(() => {
    if (!viewport) return;
    return viewport.subscribeDraw(() => setTick((tick) => tick + 1));
  }, [viewport]);

  const centerAt = useCallback(
    (clientX: number, clientY: number, current: MeasureState | null): number | null => {
      if (!viewport || !current) return null;
      let best: { slot: number; distance: number } | null = null;
      current.selection.forEach((feature, slot) => {
        if (!feature) return;
        const center = feature.isCenter ? feature.p1 : feature.center;
        if (!center) return;
        const [sx, sy] = viewport.worldToClient(center);
        const distance = Math.hypot(clientX - sx, clientY - sy);
        if (distance <= 11 && (!best || distance < best.distance)) best = { slot, distance };
      });
      return best ? (best as { slot: number }).slot : null;
    },
    [viewport],
  );

  useEffect(() => {
    if (!viewport || !plater) return;
    const canvas = viewport.container.querySelector("canvas");
    if (!canvas) return;
    const controller = new AbortController();
    const { signal } = controller;
    let down: { x: number; y: number } | null = null;
    let latest: Hit | null = null;
    let latestClient: [number, number] | null = null;
    let dirty = false;
    let hovering = false;

    const pick = (hit: Hit, pointSelection: boolean, point: [number, number, number]) => {
      setError(null);
      void busy(() => plater.measurePick(hit.target, hit.face, point, pointSelection))
        .then(setState)
        .catch((reason: unknown) => setError(String(reason)));
    };
    const pickCenter = (slot: number) => {
      setError(null);
      void busy(() => plater.measurePickCenter(slot as 0 | 1))
        .then(setState)
        .catch((reason: unknown) => setError(String(reason)));
    };
    const refresh = () => {
      dirty = true;
      void runHover();
    };
    const runHover = async () => {
      if (hovering) return;
      hovering = true;
      while (dirty && !controller.signal.aborted) {
        dirty = false;
        const client = latestClient;
        const current = stateRef.current;
        if (!client) {
          setHover(null);
          setHoverPoint(null);
          setHoveredCenter(null);
          continue;
        }
        const center = centerAt(client[0], client[1], current);
        if (center !== null) {
          setHover(null);
          setHoverPoint(null);
          setHoveredCenter(center);
          continue;
        }
        setHoveredCenter(null);
        const hit = latest;
        if (!hit) {
          setHover(null);
          setHoverPoint(null);
          continue;
        }
        try {
          const feature = await plater.measureHover(hit.target, hit.face, hit.point);
          if (controller.signal.aborted) continue;
          setHover(feature);
          if (feature && shiftRef.current) {
            const ray = viewport.measureRay(client[0], client[1]);
            const size = viewport.measurePixelSize(hit.point);
            setHoverPoint(gripperPoint(feature, ray, size));
          } else {
            setHoverPoint(null);
          }
        } catch {
          if (!controller.signal.aborted) {
            setHover(null);
            setHoverPoint(null);
          }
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
    canvas.addEventListener(
      "pointerup",
      (event) => {
        if (event.button !== 0 || event.ctrlKey || event.metaKey) return;
        const start = down;
        down = null;
        if (!start || Math.hypot(event.clientX - start.x, event.clientY - start.y) > 4) return;
        const center = centerAt(event.clientX, event.clientY, stateRef.current);
        if (center !== null) {
          pickCenter(center);
          return;
        }
        const hit = viewport.measureHit(event.clientX, event.clientY);
        if (!hit) return;
        if (event.shiftKey && hoverRef.current) {
          const ray = viewport.measureRay(event.clientX, event.clientY);
          const size = viewport.measurePixelSize(hit.point);
          const point = gripperPoint(hoverRef.current, ray, size) ?? hit.point;
          pick(hit, true, point);
        } else {
          pick(hit, false, hit.point);
        }
      },
      { capture: true, signal },
    );
    canvas.addEventListener(
      "pointermove",
      (event) => {
        latestClient = [event.clientX, event.clientY];
        lastClientRef.current = latestClient;
        if (event.buttons !== 0) return;
        latest = viewport.measureHit(event.clientX, event.clientY);
        refresh();
      },
      { signal },
    );
    canvas.addEventListener(
      "pointerleave",
      () => {
        latestClient = null;
        latest = null;
        lastClientRef.current = null;
        refresh();
      },
      { signal },
    );
    return () => {
      controller.abort();
    };
  }, [viewport, plater, busy, centerAt]);

  const rehover = useCallback(() => {
    const client = lastClientRef.current;
    if (!client || !viewport) {
      setHoverPoint(null);
      return;
    }
    const feature = hoverRef.current;
    if (!shiftRef.current || !feature) {
      setHoverPoint(null);
      return;
    }
    const hit = viewport.measureHit(client[0], client[1]);
    if (!hit) {
      setHoverPoint(null);
      return;
    }
    const ray = viewport.measureRay(client[0], client[1]);
    const size = viewport.measurePixelSize(hit.point);
    setHoverPoint(gripperPoint(feature, ray, size));
  }, [viewport]);

  useEffect(() => {
    if (!plater) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Shift") {
        shiftRef.current = event.type === "keydown";
        if (shiftRef.current) rehover();
        else setHoverPoint(null);
        return;
      }
      const target = event.target as HTMLElement | null;
      if (target?.closest("input,textarea,select") || editingRef.current) return;
      if (event.key === "Escape") {
        event.preventDefault();
        event.stopImmediatePropagation();
        const escape = async () => {
          try {
            const { handled, state: next } = await busy(() => plater.measureEscape());
            setHover(null);
            setHoverPoint(null);
            setState(next);
            if (!handled) onClose();
          } catch (reason) {
            setError(String(reason));
          }
        };
        void escape();
      } else if (event.key === "Delete" || event.key === "Backspace") {
        event.preventDefault();
        event.stopImmediatePropagation();
        setHover(null);
        setHoverPoint(null);
        void busy(() => plater.measureReset(0))
          .then(setState)
          .catch((reason: unknown) => setError(String(reason)));
      }
    };
    window.addEventListener("keydown", onKey, true);
    window.addEventListener("keyup", onKey, true);
    return () => {
      window.removeEventListener("keydown", onKey, true);
      window.removeEventListener("keyup", onKey, true);
    };
  }, [plater, onClose, busy, rehover]);

  useEffect(() => {
    if (!viewport) return;
    viewport.setMeasureBusy(pending > 0);
    return () => viewport.setMeasureBusy(false);
  }, [viewport, pending]);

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
  const apply = <T,>(run: () => Promise<T>, done: (value: T) => void) => {
    setError(null);
    void (async () => {
      try {
        done(await busy(run));
      } catch (reason) {
        setError(String(reason));
      }
    })();
  };
  const reset = (which: 1 | 2) => apply(() => plater!.measureReset(which), setState);
  const inches = (useInches: boolean) => {
    saveConfig({ useInches });
    apply(() => plater!.measureSetInches(useInches), setState);
  };
  const scaleAll = async () => {
    if (!plater || !editingScale || !state?.dimension.distance) return;
    const value = Number(editingScale.value);
    const old = state.dimension.distance.value;
    if (!Number.isFinite(value) || value <= 0 || old <= 0 || value === old) return;
    const ratio = value / old;
    setError(null);
    takeSnapshot("Scale");
    try {
      const layout = await busy(() => plater.measureScale(ratio));
      applyLayout(layout, useApp.getState().currentPlate);
      const next = await plater.measureState();
      setState(next);
      setEditingScale(null);
    } catch (reason) {
      await discardSnapshot();
      setError(String(reason));
    }
  };

  const scaleDialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const dialog = scaleDialog.current;
    if (!dialog) return;
    if (editingScale && !dialog.open) dialog.showModal();
    if (!editingScale && dialog.open) dialog.close();
  }, [editingScale]);
  const labels = state ? measureLabels(state) : [];
  const buffered = state?.bufferedDistance ?? null;

  return (
    <section
      className="popup measure-panel"
      aria-label="Measure"
      data-measure-hover={hover?.label ?? ""}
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
      </dialog>
    </section>
  );
}
