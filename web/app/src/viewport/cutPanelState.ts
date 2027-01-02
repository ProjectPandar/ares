import type { CutGroove, CutGrooveMetrics, CutPlaneState } from "@ares-slicer/wasm";
import type { PointerEvent as ReactPointerEvent } from "react";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { cutFrame, useCutPlane } from "../state/cutPlane";
import {
  cutObject,
  cutObjectByContour,
  cutObjectToParts,
  cutObjectWithConnectors,
  cutObjectWithGroove,
} from "../state/cutOps";
import { enterGizmo, leaveGizmo } from "../state/undoRedo";
import { useApp } from "../state/store";
import { bedFromSettings } from "./bedShape";
import type { Viewport } from "./Viewport";

function gapLimit(settings: Parameters<typeof bedFromSettings>[0], count: number) {
  const bed = bedFromSettings(settings);
  const widths = [0, 1].map((axis) => {
    const values = bed.polygon.map((point) => point[axis]);
    return Math.max(...values) - Math.min(...values);
  });
  return Math.max(...widths) / Math.max(count - 1, 1);
}

export function useCutGrooveState(plane: CutPlaneState | null, viewport: Viewport | null) {
  const [grooveMode, setGrooveMode] = useState(false);
  const [groove, setGroove] = useState<CutGroove>({
    depth: 1,
    width: 4,
    flapAngleDegrees: 60,
    grooveAngleDegrees: 0,
    depthTolerance: 0.1,
    widthTolerance: 0.1,
    count: 1,
    gap: 10,
  });
  const [metrics, setMetrics] = useState<CutGrooveMetrics | null>(null);
  const [initial, setInitial] = useState({ depth: 1, width: 4 });
  /** `m_groove_editing`: a slider of the Dovetail rows is held. */
  const [sliding, setSliding] = useState(false);
  const holdSlider = (event: ReactPointerEvent) => {
    if ((event.target as HTMLInputElement).type !== "range") return;
    setSliding(true);
    const end = () => setSliding(false);
    window.addEventListener("pointerup", end, { once: true });
    window.addEventListener("pointercancel", end, { once: true });
  };
  const initialized = useRef(false);
  const grooveMetrics = useCutPlane(({ grooveMetrics: measure }) => measure);
  const settings = useApp((state) => state.scene?.settings ?? null);
  useEffect(() => {
    if (!plane || !viewport || initialized.current) return;
    const mean = [0, 1, 2].reduce((total, axis) => total + plane.boundsMax[axis] - plane.boundsMin[axis], 0) / 9;
    const depth = Math.min(Math.max(1, 16 * viewport.measurePixelSize(plane.center)), mean);
    const width = Math.min(4 * depth, mean);
    setInitial({ depth, width });
    initialized.current = true;
    setGroove((current) => ({ ...current, depth, width }));
  }, [plane, viewport]);
  useEffect(() => {
    if (!grooveMode || !plane) return;
    let cancelled = false;
    const measure = async () => {
      const next = await grooveMetrics(cutFrame(plane), groove);
      if (!cancelled) setMetrics(next);
    };
    void measure();
    return () => {
      cancelled = true;
    };
  }, [grooveMode, plane, groove, grooveMetrics]);
  const meanSize = plane
    ? [0, 1, 2].reduce((total, axis) => total + plane.boundsMax[axis] - plane.boundsMin[axis], 0) / 9
    : 0;
  const count = groove.count ?? 1;
  const gap = groove.gap ?? 10;
  const gapMax = gapLimit(settings, count);
  const rangeValid =
    groove.depth >= 1 &&
    groove.depth <= meanSize &&
    groove.width >= 1 &&
    groove.width <= meanSize &&
    groove.flapAngleDegrees >= 30 &&
    groove.flapAngleDegrees <= 120 &&
    groove.grooveAngleDegrees >= 0 &&
    groove.grooveAngleDegrees <= 15 &&
    count >= 1 &&
    count <= 100 &&
    gap >= 1 &&
    metrics?.valid === true;
  return {
    grooveMode,
    setGrooveMode,
    groove,
    setGroove,
    initial,
    metrics,
    meanSize,
    gapMax,
    grooveValid: !grooveMode || rangeValid,
    sliding,
    holdSlider,
  };
}

export function useCutSidesState() {
  const [keepUpper, setKeepUpper] = useState(true);
  const [keepLower, setKeepLower] = useState(true);
  const [placeUpper, setPlaceUpper] = useState(true);
  const [placeLower, setPlaceLower] = useState(false);
  const [flipUpper, setFlipUpper] = useState(false);
  const [flipLower, setFlipLower] = useState(false);
  const [keepAsParts, setKeepAsParts] = useState(false);
  const toggleParts = (checked: boolean) => {
    setKeepAsParts(checked);
    if (checked) {
      setKeepUpper(true);
      setKeepLower(true);
      setPlaceUpper(false);
      setPlaceLower(false);
      setFlipUpper(false);
      setFlipLower(false);
    }
  };
  const changePlace = (side: "upper" | "lower", value: boolean) => {
    if (side === "upper") {
      setPlaceUpper(value);
      if (value) setFlipUpper(false);
    } else {
      setPlaceLower(value);
      if (value) setFlipLower(false);
    }
  };
  const changeFlip = (side: "upper" | "lower", value: boolean) => {
    if (side === "upper") {
      setFlipUpper(value);
      if (value) setPlaceUpper(false);
    } else {
      setFlipLower(value);
      if (value) setPlaceLower(false);
    }
  };
  return {
    keepUpper,
    keepLower,
    placeUpper,
    placeLower,
    flipUpper,
    flipLower,
    keepAsParts,
    setKeepUpper,
    setKeepLower,
    toggleParts,
    changePlace,
    changeFlip,
  };
}

export interface CutExecution {
  object: number;
  instance: number;
  plane: CutPlaneState;
  grooveMode: boolean;
  groove: CutGroove;
  keepUpper: boolean;
  keepLower: boolean;
  keepAsParts: boolean;
  hasConnectors: boolean;
  selectionValid: boolean;
  placement: ReturnType<typeof placementOf>;
  onClose: () => void;
  setBusy: (busy: boolean) => void;
  setError: (error: string | null) => void;
}

export function placementOf(sides: ReturnType<typeof useCutSidesState>): {
  upper: "keepOrientation" | "placeOnCut" | "flip";
  lower: "keepOrientation" | "placeOnCut" | "flip";
} {
  return {
    upper: sides.placeUpper ? "placeOnCut" : sides.flipUpper ? "flip" : "keepOrientation",
    lower: sides.placeLower ? "placeOnCut" : sides.flipLower ? "flip" : "keepOrientation",
  };
}

export async function runCutAction(action: CutExecution) {
  action.setBusy(true);
  action.setError(null);
  try {
    const frame = cutFrame(action.plane);
    if (action.grooveMode) {
      await cutObjectWithGroove(
        action.object,
        action.instance,
        frame,
        action.groove,
        action.keepUpper,
        action.keepLower,
        action.placement,
      );
    } else if (action.selectionValid) {
      await cutObjectByContour(action.object, action.instance, {
        plane: frame,
        selected: action.plane.parts!,
        keepUpper: action.keepUpper,
        keepLower: action.keepLower,
        placement: action.placement,
      });
    } else if (action.hasConnectors) {
      await cutObjectWithConnectors(action.object, action.instance, frame, action.placement);
    } else if (action.keepAsParts) {
      await cutObjectToParts(action.object, action.instance, frame);
    } else {
      await cutObject(action.object, action.instance, frame, action.keepUpper, action.keepLower, action.placement);
    }
    action.onClose();
  } catch (failure) {
    action.setError((failure as Error).message);
    action.setBusy(false);
  }
}

export function useCutPlaneEditing(object: number, instance: number, onClose: () => void) {
  const plane = useCutPlane(({ state }) => state);
  const openPlane = useCutPlane(({ open }) => open);
  const closePlane = useCutPlane(({ close }) => close);
  const setPlaneCenter = useCutPlane(({ setCenter }) => setCenter);
  const resetPlane = useCutPlane(({ reset }) => reset);
  const resetCut = useCutPlane(({ resetCut: reset }) => reset);
  const cutConnectors = useCutPlane(({ connectors: list }) => list);
  const cutValidation = useCutPlane(({ validation: state }) => state);
  const editingConnectors = useCutPlane(({ editing }) => editing);
  const setEditingConnectors = useCutPlane(({ setEditing }) => setEditing);
  const planeError = useCutPlane(({ error }) => error);
  const setPlaneError = useCutPlane(({ setError }) => setError);
  const [positionEdit, setPositionEdit] = useState<{ base: number; value: number } | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const closeRef = useRef(onClose);
  useEffect(() => {
    closeRef.current = onClose;
  }, [onClose]);
  useLayoutEffect(() => {
    enterGizmo();
    openPlane(object, instance).catch((failure: Error) => {
      setPlaneError(failure.message);
      useApp.setState({ loadWarning: failure.message });
      closeRef.current();
    });
    return () => {
      void leaveGizmo();
      void closePlane();
    };
  }, [object, instance, openPlane, closePlane, setPlaneError]);
  const edit = (action: () => Promise<void>) => {
    setError(null);
    setPlaneError(null);
    action().catch((failure: Error) => setError(failure.message));
  };
  return {
    plane,
    setPlaneCenter,
    resetPlane,
    resetCut,
    cutConnectors,
    cutValidation,
    editingConnectors,
    setEditingConnectors,
    planeError,
    positionEdit,
    setPositionEdit,
    busy,
    setBusy,
    error,
    setError,
    edit,
  };
}

export function cutPanelDerived(
  ctx: ReturnType<typeof useCutPlaneEditing>,
  groove: ReturnType<typeof useCutGrooveState>,
  sides: ReturnType<typeof useCutSidesState>,
) {
  const atInitial =
    !ctx.plane ||
    (ctx.plane.center.every((value, axis) => value === ctx.plane!.initialCenter[axis]) &&
      ctx.plane.rotationDegrees.every((value) => value === 0));
  const hasConnectors = ctx.cutConnectors.length > 0;
  const selectionValid = ctx.plane?.parts != null;
  const selectionOneObject = selectionValid && ctx.plane?.partsOneObject === true;
  const keepAsParts = selectionValid || groove.grooveMode ? false : sides.keepAsParts;
  const keepUpper = hasConnectors || sides.keepUpper;
  const keepLower = hasConnectors || sides.keepLower;
  const invalidConnectors = (ctx.cutValidation?.invalid.length ?? 0) > 0;
  const canPerform =
    !ctx.busy &&
    ctx.plane !== null &&
    ctx.cutValidation !== null &&
    groove.grooveValid &&
    (keepAsParts || keepUpper || keepLower) &&
    (groove.grooveMode || !invalidConnectors);
  return {
    atInitial,
    hasConnectors,
    selectionValid,
    selectionOneObject,
    keepAsParts,
    keepUpper,
    keepLower,
    canPerform,
    sideDisabled: ctx.busy || keepAsParts,
    connectorsDisabled: ctx.busy || !sides.keepUpper || !sides.keepLower || keepAsParts || selectionOneObject,
    resetDisabled: ctx.busy || (atInitial && !hasConnectors && ctx.plane?.parts == null),
  };
}

export function performCut(
  object: number,
  instance: number,
  onClose: () => void,
  ctx: ReturnType<typeof useCutPlaneEditing>,
  groove: ReturnType<typeof useCutGrooveState>,
  sides: ReturnType<typeof useCutSidesState>,
  derived: ReturnType<typeof cutPanelDerived>,
) {
  if (!ctx.plane) return;
  void runCutAction({
    object,
    instance,
    plane: ctx.plane,
    grooveMode: groove.grooveMode,
    groove: groove.groove,
    keepUpper: derived.keepUpper,
    keepLower: derived.keepLower,
    keepAsParts: derived.keepAsParts,
    hasConnectors: derived.hasConnectors,
    selectionValid: derived.selectionValid,
    placement: placementOf(sides),
    onClose,
    setBusy: ctx.setBusy,
    setError: ctx.setError,
  });
}
