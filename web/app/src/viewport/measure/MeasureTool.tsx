import type { MeasureFeatureView, MeasureState } from "@ares-slicer/wasm";
import { useCallback, useEffect, useRef, useState } from "react";
import { useApp } from "../../state/store";
import type { Viewport } from "../Viewport";
import { buildMeasureOverlay } from "./overlay";
import "./measure.css";

type Hit = { target: [number, number, number]; face: number; point: [number, number, number] };

/** GLGizmoMeasure's window: feature selection, distance/angle table, unit toggle and reset/copy/Done. */
export function MeasureTool({ viewport, onClose }: { viewport: Viewport | null; onClose: () => void }) {
  const plater = useApp((state) => state.plater);
  const [state, setState] = useState<MeasureState | null>(null);
  const [hover, setHover] = useState<MeasureFeatureView | null>(null);
  const [pending, setPending] = useState(0);
  const [error, setError] = useState<string | null>(null);
  const pendingRef = useRef(0);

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
        const next = await busy(() => plater.measureOpen());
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
    };
  }, [plater, viewport, busy]);

  useEffect(() => {
    if (!viewport) return;
    viewport.setMeasureOverlay(state ? buildMeasureOverlay(state, hover) : null);
  }, [viewport, state, hover]);

  useEffect(() => {
    if (!plater) return;
    const onKey = (event: KeyboardEvent) => {
      const target = event.target as HTMLElement | null;
      if (target?.closest("input,textarea,select")) return;
      if (event.key === "Escape") {
        event.preventDefault();
        event.stopImmediatePropagation();
        const escape = async () => {
          try {
            const { handled, state: next } = await busy(() => plater.measureEscape());
            setHover(null);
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
        void busy(() => plater.measureReset(0))
          .then(setState)
          .catch((reason: unknown) => setError(String(reason)));
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [plater, onClose, busy]);

  useEffect(() => {
    if (!viewport || !plater) return;
    const canvas = viewport.container.querySelector("canvas");
    if (!canvas) return;
    const controller = new AbortController();
    const { signal } = controller;
    let down: { x: number; y: number } | null = null;
    let latest: Hit | null = null;
    let dirty = false;
    let hovering = false;

    const pick = (hit: Hit, pointSelection: boolean) => {
      setError(null);
      void busy(() => plater.measurePick(hit.target, hit.face, hit.point, pointSelection))
        .then(setState)
        .catch((reason: unknown) => setError(String(reason)));
    };
    const runHover = async () => {
      if (hovering) return;
      hovering = true;
      while (dirty && !controller.signal.aborted) {
        dirty = false;
        const hit = latest;
        if (!hit) {
          setHover(null);
          continue;
        }
        try {
          const feature = await plater.measureHover(hit.target, hit.face, hit.point);
          if (!controller.signal.aborted) setHover(feature);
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
    canvas.addEventListener(
      "pointerup",
      (event) => {
        if (event.button !== 0) return;
        const start = down;
        down = null;
        if (!start || Math.hypot(event.clientX - start.x, event.clientY - start.y) > 4) return;
        const hit = viewport.measureHit(event.clientX, event.clientY);
        if (hit) pick(hit, event.shiftKey);
      },
      { capture: true, signal },
    );
    canvas.addEventListener(
      "pointermove",
      (event) => {
        if (event.buttons !== 0) return;
        latest = viewport.measureHit(event.clientX, event.clientY);
        dirty = true;
        void runHover();
      },
      { signal },
    );
    canvas.addEventListener(
      "pointerleave",
      () => {
        latest = null;
        dirty = true;
        void runHover();
      },
      { signal },
    );
    return () => {
      controller.abort();
    };
  }, [viewport, plater, busy]);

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
  const reset = (which: 1 | 2) => {
    if (!plater) return;
    setError(null);
    void busy(() => plater.measureReset(which))
      .then(setState)
      .catch((reason: unknown) => setError(String(reason)));
  };
  const inches = (useInches: boolean) => {
    if (!plater) return;
    setError(null);
    void busy(() => plater.measureSetInches(useInches))
      .then(setState)
      .catch((reason: unknown) => setError(String(reason)));
  };

  return (
    <section className="popup measure-panel" aria-label="Measure">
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
    </section>
  );
}
