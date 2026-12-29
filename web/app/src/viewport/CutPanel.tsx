import type { CutPlacement } from "@ares-slicer/wasm";
import { useId, useLayoutEffect, useState } from "react";
import { cutFrame, useCutPlane } from "../state/cutPlane";
import { cutObject, cutObjectToParts, cutObjectWithConnectors } from "../state/cutOps";
import { enterGizmo, leaveGizmo } from "../state/undoRedo";
import { ConnectorPanel } from "./ConnectorPanel";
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
  const setPlaneRotation = useCutPlane(({ setRotation }) => setRotation);
  const resetPlane = useCutPlane(({ reset }) => reset);
  const cutConnectors = useCutPlane(({ connectors: list }) => list);
  const cutValidation = useCutPlane(({ validation: state }) => state);
  const editingConnectors = useCutPlane(({ editing }) => editing);
  const setEditingConnectors = useCutPlane(({ setEditing }) => setEditing);
  const [keepUpper, setKeepUpper] = useState(true);
  const [keepLower, setKeepLower] = useState(true);
  const [placeUpper, setPlaceUpper] = useState(true);
  const [placeLower, setPlaceLower] = useState(false);
  const [flipUpper, setFlipUpper] = useState(false);
  const [flipLower, setFlipLower] = useState(false);
  const [keepAsParts, setKeepAsParts] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  useLayoutEffect(() => {
    enterGizmo();
    openPlane(object, instance).catch((failure: Error) => setError(failure.message));
    return () => {
      void leaveGizmo();
      void closePlane();
    };
  }, [object, instance, openPlane, closePlane]);
  const edit = (action: () => Promise<void>) => {
    setError(null);
    action().catch((failure: Error) => setError(failure.message));
  };
  const number = (label: string, value: number, apply: (next: number) => Promise<void>) => (
    <label className="cut-field">
      <span>{label}</span>
      <input
        type="number"
        className="option-field"
        aria-label={label}
        step="0.01"
        value={Number.isFinite(value) ? value : ""}
        disabled={busy || !plane}
        onChange={(event) => {
          const next = Number(event.target.value);
          if (event.target.value !== "" && Number.isFinite(next)) edit(() => apply(next));
        }}
      />
      <span className="cut-unit">{label.startsWith("Cut rotation") ? "°" : "mm"}</span>
    </label>
  );
  const atInitial =
    !plane ||
    (plane.center.every((value, axis) => value === plane.initialCenter[axis]) &&
      plane.rotationDegrees.every((value) => value === 0));
  const hasConnectors = cutConnectors.length > 0;
  const effectiveKeepUpper = hasConnectors || keepUpper;
  const effectiveKeepLower = hasConnectors || keepLower;
  const partsDisabled = busy || keepAsParts;
  const invalidConnectors = (cutValidation?.invalid.length ?? 0) > 0;
  const canPerform =
    !busy &&
    plane !== null &&
    cutValidation !== null &&
    !invalidConnectors &&
    (keepAsParts || effectiveKeepUpper || effectiveKeepLower);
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
    setBusy(true);
    setError(null);
    const placement: CutPlacement = {
      upper: placeUpper ? "placeOnCut" : flipUpper ? "flip" : "keepOrientation",
      lower: placeLower ? "placeOnCut" : flipLower ? "flip" : "keepOrientation",
    };
    try {
      const frame = cutFrame(plane);
      if (hasConnectors) await cutObjectWithConnectors(object, instance, frame, placement);
      else if (keepAsParts) await cutObjectToParts(object, instance, frame);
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
            {plane && (
              <>
                {number("Cut position X", plane.center[0], (value) =>
                  setPlaneCenter([value, plane.center[1], plane.center[2]]),
                )}
                {number("Cut position Y", plane.center[1], (value) =>
                  setPlaneCenter([plane.center[0], value, plane.center[2]]),
                )}
                {number("Cut position", plane.center[2], (value) =>
                  setPlaneCenter([plane.center[0], plane.center[1], value]),
                )}
                {number("Cut rotation X", plane.rotationDegrees[0], (value) =>
                  setPlaneRotation([value, plane.rotationDegrees[1], plane.rotationDegrees[2]]),
                )}
                {number("Cut rotation Y", plane.rotationDegrees[1], (value) =>
                  setPlaneRotation([plane.rotationDegrees[0], value, plane.rotationDegrees[2]]),
                )}
                {number("Cut rotation Z", plane.rotationDegrees[2], (value) =>
                  setPlaneRotation([plane.rotationDegrees[0], plane.rotationDegrees[1], value]),
                )}
              </>
            )}
            <button type="button" className="button" disabled={busy || atInitial} onClick={() => edit(resetPlane)}>
              Reset cutting plane
            </button>
            <div className="cut-section-title">After cut</div>
            <button
              type="button"
              className="button"
              disabled={busy || !keepUpper || !keepLower || keepAsParts}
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
                checked={keepAsParts}
                disabled={busy || hasConnectors}
                onChange={(event) => toggleParts(event.target.checked)}
              />
              Cut to parts
            </label>
            <div className="cut-actions">
              <button type="button" className="button" disabled={!canPerform} onClick={() => void perform()}>
                Perform cut
              </button>
              <button type="button" className="button" disabled={busy} onClick={onClose}>
                Cancel
              </button>
            </div>
          </>
        )}
        <CutWarnings validation={cutValidation} keepAny={effectiveKeepUpper || effectiveKeepLower} />
        {!editingConnectors && error && (
          <p className="cut-error" role="alert">
            {error}
          </p>
        )}
      </div>
    </section>
  );
}
