import type { CutGroove, CutGrooveMetrics, CutPlacement } from "@ares-slicer/wasm";
import { useEffect, useId, useLayoutEffect, useRef, useState } from "react";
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
import type { Viewport } from "./Viewport";
import { bedFromSettings } from "./bedShape";
import { AfterCutRows } from "./AfterCutRows";
import { ConnectorPanel } from "./ConnectorPanel";
import { CutWarnings } from "./CutWarnings";
import { GrooveRows } from "./GrooveRows";
import { PlanarRows } from "./PlanarRows";
import "./cutPanel.css";

/**
 * `GLGizmoCut3D`'s planar cut window (`GLGizmoCut.cpp:2906-3060`): Cut position,
 * Reset cutting plane, the upper/lower Keep/Place on cut/Flip choices, Cut to parts,
 * Perform cut and Cancel. `perform_cut` takes the "Cut by Plane" snapshot and
 * resets the gizmo (`:3581-3598`).
 */
export function CutPanel({
  object,
  instance,
  viewport,
  onClose,
}: {
  object: number;
  instance: number;
  viewport: Viewport | null;
  onClose: () => void;
}) {
  const titleId = useId();
  const plane = useCutPlane(({ state }) => state);
  const openPlane = useCutPlane(({ open }) => open);
  const closePlane = useCutPlane(({ close }) => close);
  const setPlaneCenter = useCutPlane(({ setCenter }) => setCenter);
  const resetPlane = useCutPlane(({ reset }) => reset);
  const resetCut = useCutPlane(({ resetCut: reset }) => reset);
  const grooveMetrics = useCutPlane(({ grooveMetrics: measure }) => measure);
  const cutConnectors = useCutPlane(({ connectors: list }) => list);
  const cutValidation = useCutPlane(({ validation: state }) => state);
  const editingConnectors = useCutPlane(({ editing }) => editing);
  const setEditingConnectors = useCutPlane(({ setEditing }) => setEditing);
  const planeError = useCutPlane(({ error }) => error);
  const setPlaneError = useCutPlane(({ setError }) => setError);
  const [keepUpper, setKeepUpper] = useState(true);
  const [keepLower, setKeepLower] = useState(true);
  const [placeUpper, setPlaceUpper] = useState(true);
  const [placeLower, setPlaceLower] = useState(false);
  const [flipUpper, setFlipUpper] = useState(false);
  const [flipLower, setFlipLower] = useState(false);
  const [keepAsParts, setKeepAsParts] = useState(false);
  const useInches = useApp((state) => state.useInches);
  const [positionEdit, setPositionEdit] = useState<{ base: number; value: number } | null>(null);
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
  const [busy, setBusy] = useState(false);
  const [metrics, setMetrics] = useState<CutGrooveMetrics | null>(null);
  const settings = useApp((state) => state.scene?.settings ?? null);
  const selectionValid = plane?.parts != null;
  const selectionOneObject = selectionValid && plane?.partsOneObject === true;
  const [error, setError] = useState<string | null>(null);
  const effectiveKeepAsParts = selectionValid || grooveMode ? false : keepAsParts;
  const grooveInitialized = useRef(false);
  const [grooveInitial, setGrooveInitial] = useState({ depth: 1, width: 4 });
  useEffect(() => {
    if (!plane || !viewport || grooveInitialized.current) return;
    const mean = [0, 1, 2].reduce((total, axis) => total + plane.boundsMax[axis] - plane.boundsMin[axis], 0) / 9;
    const depth = Math.min(Math.max(1, 16 * viewport.measurePixelSize(plane.center)), mean);
    const width = Math.min(4 * depth, mean);
    setGrooveInitial({ depth, width });
    grooveInitialized.current = true;
    setGroove((current) => ({ ...current, depth, width }));
  }, [plane, viewport]);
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
  const atInitial =
    !plane ||
    (plane.center.every((value, axis) => value === plane.initialCenter[axis]) &&
      plane.rotationDegrees.every((value) => value === 0));
  const hasConnectors = cutConnectors.length > 0;
  const effectiveKeepUpper = hasConnectors || keepUpper;
  const effectiveKeepLower = hasConnectors || keepLower;
  const partsDisabled = busy || effectiveKeepAsParts;
  const invalidConnectors = (cutValidation?.invalid.length ?? 0) > 0;
  const meanSize = plane
    ? [0, 1, 2].reduce((total, axis) => total + plane.boundsMax[axis] - plane.boundsMin[axis], 0) / 9
    : 0;
  const grooveCount = groove.count ?? 1;
  const grooveGap = groove.gap ?? 10;
  const bed = bedFromSettings(settings);
  const bedWidths = [0, 1].map((axis) => {
    const values = bed.polygon.map((point) => point[axis]);
    return Math.max(...values) - Math.min(...values);
  });
  const gapMax = Math.max(...bedWidths) / Math.max(grooveCount - 1, 1);
  const grooveValid =
    !grooveMode ||
    (groove.depth >= 1 &&
      groove.depth <= meanSize &&
      groove.width >= 1 &&
      groove.width <= meanSize &&
      groove.flapAngleDegrees >= 30 &&
      groove.flapAngleDegrees <= 120 &&
      groove.grooveAngleDegrees >= 0 &&
      groove.grooveAngleDegrees <= 15 &&
      grooveCount >= 1 &&
      grooveCount <= 100 &&
      grooveGap >= 1 &&
      metrics?.valid === true);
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
  const canPerform =
    !busy &&
    plane !== null &&
    cutValidation !== null &&
    grooveValid &&
    (effectiveKeepAsParts || effectiveKeepUpper || effectiveKeepLower) &&
    (grooveMode || !invalidConnectors);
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
  const perform = async () => {
    if (!plane) return;
    setBusy(true);
    setError(null);
    const placement: CutPlacement = {
      upper: placeUpper ? "placeOnCut" : flipUpper ? "flip" : "keepOrientation",
      lower: placeLower ? "placeOnCut" : flipLower ? "flip" : "keepOrientation",
    };
    try {
      const frame = cutFrame(plane);
      if (grooveMode)
        await cutObjectWithGroove(object, instance, frame, groove, effectiveKeepUpper, effectiveKeepLower, placement);
      else if (selectionValid)
        await cutObjectByContour(object, instance, {
          plane: frame,
          selected: plane.parts!,
          keepUpper: effectiveKeepUpper,
          keepLower: effectiveKeepLower,
          placement,
        });
      else if (hasConnectors) await cutObjectWithConnectors(object, instance, frame, placement);
      else if (effectiveKeepAsParts) await cutObjectToParts(object, instance, frame);
      else await cutObject(object, instance, frame, effectiveKeepUpper, effectiveKeepLower, placement);
      onClose();
    } catch (failure) {
      setError((failure as Error).message);
      setBusy(false);
    }
  };
  return (
    <section className="popup cut-panel" aria-labelledby={titleId}>
      <header className="dialog-header">
        <div className="dialog-heading">
          <h1 id={titleId}>Cut</h1>
        </div>
      </header>
      <div className="dialog-body">
        {editingConnectors ? (
          <ConnectorPanel />
        ) : (
          <>
            <label className="cut-field">
              <span>Mode</span>
              <select
                aria-label="Cut mode"
                className="option-field"
                value={grooveMode ? "groove" : "planar"}
                disabled={busy || hasConnectors}
                onChange={(event) => setGrooveMode(event.target.value === "groove")}
              >
                <option value="planar">Planar</option>
                <option value="groove">Dovetail</option>
              </select>
            </label>
            {grooveMode && (
              <GrooveRows
                groove={groove}
                initial={grooveInitial}
                disabled={busy || !plane}
                gapMax={gapMax}
                metrics={metrics}
                setGroove={setGroove}
              />
            )}
            {plane && !grooveMode && (
              <PlanarRows
                plane={plane}
                useInches={useInches}
                positionEdit={positionEdit}
                setPositionEdit={setPositionEdit}
                busy={busy}
                edit={edit}
                setPlaneCenter={setPlaneCenter}
              />
            )}
            <button
              type="button"
              className="button"
              disabled={busy || atInitial}
              onClick={() => {
                setPositionEdit(null);
                void edit(resetPlane);
              }}
            >
              Reset cutting plane
            </button>
            <AfterCutRows
              busy={busy}
              grooveMode={grooveMode}
              hasConnectors={hasConnectors}
              selectionValid={selectionValid}
              selectionOneObject={selectionOneObject}
              keepAsParts={effectiveKeepAsParts}
              connectorsDisabled={
                busy || grooveMode || !keepUpper || !keepLower || effectiveKeepAsParts || selectionOneObject
              }
              resetDisabled={busy || (atInitial && !hasConnectors && plane?.parts == null)}
              canPerform={canPerform}
              lockKeep={hasConnectors}
              sideDisabled={partsDisabled}
              upper={{
                keep: effectiveKeepUpper,
                place: placeUpper,
                flip: flipUpper,
                onKeep: setKeepUpper,
                onPlace: (value) => {
                  setPlaceUpper(value);
                  if (value) setFlipUpper(false);
                },
                onFlip: (value) => {
                  setFlipUpper(value);
                  if (value) setPlaceUpper(false);
                },
              }}
              lower={{
                keep: effectiveKeepLower,
                place: placeLower,
                flip: flipLower,
                onKeep: setKeepLower,
                onPlace: (value) => {
                  setPlaceLower(value);
                  if (value) setFlipLower(false);
                },
                onFlip: (value) => {
                  setFlipLower(value);
                  if (value) setPlaceLower(false);
                },
              }}
              onAddConnectors={() => void setEditingConnectors(true)}
              onToggleParts={toggleParts}
              onReset={() => {
                setPositionEdit(null);
                void resetCut();
              }}
              onPerform={() => void perform()}
              onClose={onClose}
            />
          </>
        )}
        <CutWarnings
          validation={cutValidation}
          keepAny={effectiveKeepUpper || effectiveKeepLower}
          grooveInvalid={grooveMode && cutValidation?.validContour !== false && metrics !== null && !metrics.valid}
        />
        {!editingConnectors && (error || planeError) && (
          <p className="cut-error" role="alert">
            {error ?? planeError}
          </p>
        )}
      </div>
    </section>
  );
}
