import type { CutGroove, CutPlacement } from "@ares-slicer/wasm";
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
import { ConnectorPanel } from "./ConnectorPanel";
import { NumberField } from "./NumberField";
import { lengthFromDisplay, lengthToDisplay, lengthUnit } from "../state/units";
import { CutWarnings } from "./CutWarnings";
import "./cutPanel.css";

function SideControls({
  side,
  keep,
  place,
  flip,
  disabled,
  lockKeep,
  busy,
  onKeep,
  onPlace,
  onFlip,
}: {
  side: "upper" | "lower";
  keep: boolean;
  place: boolean;
  flip: boolean;
  disabled: boolean;
  lockKeep?: boolean;
  busy: boolean;
  onKeep: (value: boolean) => void;
  onPlace: (value: boolean) => void;
  onFlip: (value: boolean) => void;
}) {
  const label = side === "upper" ? "Upper part" : "Lower part";
  const controlsDisabled = busy || disabled;
  const keepDisabled = controlsDisabled || lockKeep;
  return (
    <div className="cut-part-row">
      <span className="cut-part-label">{label}</span>
      <label>
        <input
          type="checkbox"
          aria-label={`Keep ${side} part`}
          checked={keep}
          disabled={keepDisabled}
          onChange={(event) => onKeep(event.target.checked)}
        />
        Keep
      </label>
      <label>
        <input
          type="checkbox"
          aria-label={`Place on cut ${side} part`}
          checked={place}
          disabled={controlsDisabled || !keep}
          onChange={(event) => onPlace(event.target.checked)}
        />
        Place on cut
      </label>
      <label>
        <input
          type="checkbox"
          aria-label={`Flip ${side} part`}
          checked={flip}
          disabled={controlsDisabled || !keep}
          onChange={(event) => onFlip(event.target.checked)}
        />
        Flip
      </label>
    </div>
  );
}

/**
 * `GLGizmoCut3D`'s planar cut window (`GLGizmoCut.cpp:2906-3060`): Cut position,
 * Reset cutting plane, the upper/lower Keep/Place on cut/Flip choices, Cut to parts,
 * Perform cut and Cancel. `perform_cut` takes the "Cut by Plane" snapshot and
 * resets the gizmo (`:3581-3598`).
 */
export function CutPanel({ object, instance, onClose }: { object: number; instance: number; onClose: () => void }) {
  const titleId = useId();
  const plane = useCutPlane(({ state }) => state);
  const openPlane = useCutPlane(({ open }) => open);
  const closePlane = useCutPlane(({ close }) => close);
  const setPlaneCenter = useCutPlane(({ setCenter }) => setCenter);
  const resetPlane = useCutPlane(({ reset }) => reset);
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
  const selectionValid = plane?.parts != null;
  const selectionOneObject = selectionValid && plane?.partsOneObject === true;
  const [error, setError] = useState<string | null>(null);
  const effectiveKeepAsParts = selectionValid ? false : keepAsParts;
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
  const number = (label: string, value: number, apply: (next: number) => Promise<void>) => (
    <NumberField
      label={label}
      value={value}
      step={0.01}
      disabled={busy || !plane}
      unit={label.startsWith("Cut rotation") ? "°" : "mm"}
      onChange={(next) => edit(() => apply(next))}
    />
  );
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
      grooveGap >= 1);
  const canPerform =
    !busy &&
    plane !== null &&
    cutValidation !== null &&
    grooveValid &&
    (grooveMode || (!invalidConnectors && (effectiveKeepAsParts || effectiveKeepUpper || effectiveKeepLower)));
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
      if (grooveMode) await cutObjectWithGroove(object, instance, frame, groove);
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
              <>
                <div className="cut-reset-row">
                  {number("Dovetail depth", groove.depth, async (value) => setGroove({ ...groove, depth: value }))}
                  <button
                    type="button"
                    className="button"
                    aria-label="Reset Dovetail depth"
                    onClick={() => setGroove({ ...groove, depth: 1 })}
                  >
                    Reset
                  </button>
                </div>
                {number("Dovetail depth tolerance", groove.depthTolerance, async (value) =>
                  setGroove({ ...groove, depthTolerance: value }),
                )}
                <div className="cut-reset-row">
                  {number("Dovetail width", groove.width, async (value) => setGroove({ ...groove, width: value }))}
                  <button
                    type="button"
                    className="button"
                    aria-label="Reset Dovetail width"
                    onClick={() => setGroove({ ...groove, width: 4 })}
                  >
                    Reset
                  </button>
                </div>
                {number("Dovetail width tolerance", groove.widthTolerance, async (value) =>
                  setGroove({ ...groove, widthTolerance: value }),
                )}
                <div className="cut-reset-row">
                  {number("Dovetail flap angle", groove.flapAngleDegrees, async (value) =>
                    setGroove({ ...groove, flapAngleDegrees: value }),
                  )}
                  <button
                    type="button"
                    className="button"
                    aria-label="Reset Dovetail flap angle"
                    onClick={() => setGroove({ ...groove, flapAngleDegrees: 60 })}
                  >
                    Reset
                  </button>
                </div>
                <div className="cut-reset-row">
                  {number("Dovetail groove angle", groove.grooveAngleDegrees, async (value) =>
                    setGroove({ ...groove, grooveAngleDegrees: value }),
                  )}
                  <button
                    type="button"
                    className="button"
                    aria-label="Reset Dovetail groove angle"
                    onClick={() => setGroove({ ...groove, grooveAngleDegrees: 0 })}
                  >
                    Reset
                  </button>
                </div>
                <div className="cut-reset-row">
                  {number("Dovetail count", grooveCount, async (value) =>
                    setGroove({ ...groove, count: Math.round(value) }),
                  )}
                  <button
                    type="button"
                    className="button"
                    aria-label="Reset Dovetail count"
                    onClick={() => setGroove({ ...groove, count: 1 })}
                  >
                    Reset
                  </button>
                </div>
                {number("Dovetail gap", grooveGap, async (value) => setGroove({ ...groove, gap: value }))}
              </>
            )}
            {plane && !grooveMode && (
              <>
                <div className="cut-size">
                  <span>Size</span>
                  <span>
                    {[0, 1, 2]
                      .map((axis) =>
                        lengthToDisplay(plane.boundsMax[axis] - plane.boundsMin[axis], useInches).toFixed(2),
                      )
                      .join(" x ")}{" "}
                    {lengthUnit(useInches)}
                  </span>
                </div>
                <label className="cut-field">
                  <span>Cut position</span>
                  <input
                    type="number"
                    className="option-field"
                    aria-label="Cut position"
                    step="0.01"
                    disabled={busy || !plane}
                    value={lengthToDisplay(
                      positionEdit?.base === plane.center[2] ? positionEdit.value : plane.center[2],
                      useInches,
                    ).toFixed(2)}
                    onChange={(event) => {
                      const next = Number(event.target.value);
                      if (event.target.value.trim() === "" || !Number.isFinite(next)) return;
                      const value = lengthFromDisplay(next, useInches);
                      setPositionEdit({ base: plane.center[2], value });
                      void edit(() => setPlaneCenter([plane.center[0], plane.center[1], value]));
                    }}
                  />
                  <span className="cut-unit">{lengthUnit(useInches)}</span>
                </label>
              </>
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
            <div className="cut-section-title">After cut</div>
            <button
              type="button"
              className="button"
              disabled={busy || grooveMode || !keepUpper || !keepLower || effectiveKeepAsParts || selectionOneObject}
              onClick={() => void setEditingConnectors(true)}
            >
              {hasConnectors ? "Edit connectors" : "Add connectors"}
            </button>
            <SideControls
              side="upper"
              keep={effectiveKeepUpper}
              place={placeUpper}
              flip={flipUpper}
              disabled={partsDisabled}
              lockKeep={hasConnectors}
              busy={busy}
              onKeep={setKeepUpper}
              onPlace={(value) => {
                setPlaceUpper(value);
                if (value) setFlipUpper(false);
              }}
              onFlip={(value) => {
                setFlipUpper(value);
                if (value) setPlaceUpper(false);
              }}
            />
            <SideControls
              side="lower"
              keep={effectiveKeepLower}
              place={placeLower}
              flip={flipLower}
              disabled={partsDisabled}
              lockKeep={hasConnectors}
              busy={busy}
              onKeep={setKeepLower}
              onPlace={(value) => {
                setPlaceLower(value);
                if (value) setFlipLower(false);
              }}
              onFlip={(value) => {
                setFlipLower(value);
                if (value) setPlaceLower(false);
              }}
            />
            <label className="cut-parts-toggle">
              <input
                type="checkbox"
                aria-label="Cut to parts"
                checked={effectiveKeepAsParts}
                disabled={busy || hasConnectors || selectionValid}
                onChange={(event) => toggleParts(event.target.checked)}
              />
              Cut to parts
            </label>
            <div className="cut-actions">
              <button
                type="button"
                className="button"
                disabled={busy || (atInitial && !hasConnectors && plane?.parts == null)}
                title="Reset the cutting plane, remove connectors, and clear part assignments."
                onClick={() =>
                  edit(async () => {
                    await resetPlane();
                    if (hasConnectors) await useCutPlane.getState().connectorClear();
                  })
                }
              >
                Reset
              </button>
              <button
                type="button"
                className="button"
                disabled={!canPerform || selectionOneObject}
                onClick={() => void perform()}
              >
                Perform cut
              </button>
              <button type="button" className="button" disabled={busy} onClick={onClose}>
                Cancel
              </button>
            </div>
          </>
        )}
        <CutWarnings validation={cutValidation} keepAny={effectiveKeepUpper || effectiveKeepLower} />
        {!editingConnectors && (error || planeError) && (
          <p className="cut-error" role="alert">
            {error ?? planeError}
          </p>
        )}
      </div>
    </section>
  );
}
