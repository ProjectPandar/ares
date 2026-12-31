import type { MeasureFeatureView, MeasureState } from "@ares-slicer/wasm";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import { applyLayout } from "../../state/plates";
import { showToolError } from "../../state/toolError";
import { storedConfig } from "../../state/persistence";
import { useApp } from "../../state/store";
import { discardSnapshot, enterGizmo, leaveGizmo, takeSnapshot } from "../../state/undoRedo";
import type { Viewport } from "../Viewport";
import { gripperPoint } from "./gripper";
import { buildMeasureOverlay } from "./overlay";
import { measureSelectionMode, measureTargets, targetTriples } from "./selection";

let flipVolume2 = false;

type Hit = { target: [number, number, number]; face: number; point: [number, number, number] };

export function useAssemblyTool(viewport: Viewport | null, onClose: () => void) {
  const onCloseRef = useRef(onClose);
  useEffect(() => {
    onCloseRef.current = onClose;
  }, [onClose]);
  const plater = useApp((s) => s.plater);
  const scene = useApp((s) => s.scene);
  const filamentSelection = useApp((s) => s.filamentSelection);
  const [state, setState] = useState<MeasureState | null>(null);
  const [hover, setHover] = useState<MeasureFeatureView | null>(null);
  const [hoverPoint, setHoverPoint] = useState<[number, number, number] | null>(null);
  const [pending, setPending] = useState(0);
  const [error, setError] = useState<string | null>(null);
  const [flip, setFlipState] = useState(flipVolume2);
  const setFlip = (checked: boolean) => {
    flipVolume2 = checked;
    setFlipState(checked);
  };
  const [angle, setAngle] = useState(0);
  const stateRef = useRef<MeasureState | null>(null);
  const hoverRef = useRef<MeasureFeatureView | null>(null);
  const shiftRef = useRef(false);
  const pendingRef = useRef(0);
  const targets = useMemo(() => measureTargets(scene, filamentSelection), [scene, filamentSelection]);
  const triples = useMemo(() => targetTriples(targets), [targets]);
  const selectionMode = useMemo(() => measureSelectionMode(targets), [targets]);
  const triplesRef = useRef(triples);
  const modeRef = useRef(selectionMode);
  const busy = useCallback(<T>(run: () => Promise<T>): Promise<T> => {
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
        if (!cancelled) {
          onCloseRef.current();
          showToolError(reason);
        }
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
        const next = await plater.assembleState();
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
    let down: { x: number; y: number } | null = null;
    canvas.addEventListener(
      "pointerdown",
      (event) => {
        if (event.button !== 0) return;
        down = { x: event.clientX, y: event.clientY };
        canvas.setPointerCapture(event.pointerId);
      },
      { signal },
    );
    canvas.addEventListener(
      "pointerup",
      (event) => {
        if (canvas.hasPointerCapture(event.pointerId)) canvas.releasePointerCapture(event.pointerId);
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
      "pointercancel",
      (event) => {
        down = null;
        if (canvas.hasPointerCapture(event.pointerId)) canvas.releasePointerCapture(event.pointerId);
      },
      { signal },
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
      if (name === "around_center") setAngle(0);
    } catch (reason) {
      await discardSnapshot();
      if (name === "reverse_rotation") {
        flipVolume2 = !flipVolume2;
        setFlipState(flipVolume2);
      }
      setError(String(reason));
    }
  };
  const xyz = async (axis: number, value: number) => {
    if (!plater || !Number.isFinite(value)) return;
    const shown = (state?.bufferedDistance as [number, number, number] | null)?.[axis];
    if (shown !== undefined && Math.abs(value - shown) <= 1e-4) return;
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
  const commitParallel = (value: number) => {
    if (!state || !Number.isFinite(value) || Math.abs(value - state.parallelDistance) <= 1e-4) return;
    void action("parallel_distance", value, "SetParallelDistanceInMeasure");
  };
  const commitAngle = (value: number) => {
    if (!Number.isFinite(value) || Math.abs(value) <= 1e-4) return;
    void action("around_center", value, "ReverseRotateInMeasure");
  };
  const bothPlanes = state?.selection[0]?.type === 8 && state?.selection[1]?.type === 8 && state.hitVolumes === 2;
  const face = state?.assemblyMode === "face";
  const point = state?.assemblyMode === "point";
  const buffered = state?.bufferedDistance ?? null;

  return {
    plater,
    state,
    setState,
    setError,
    setHover,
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
    onClose,
  };
}
