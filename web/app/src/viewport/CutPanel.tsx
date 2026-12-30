import type { CutPlacement } from "@ares-slicer/wasm";
import { useId, useState } from "react";
import { cutObject, cutObjectToParts } from "../state/cutOps";
import { useApp } from "../state/store";
import { lengthFromDisplay, lengthToDisplay, lengthUnit } from "../state/units";
import "./cutPanel.css";

function transform(matrix: readonly number[], point: readonly [number, number, number]) {
  return [
    matrix[0] * point[0] + matrix[4] * point[1] + matrix[8] * point[2] + matrix[12],
    matrix[1] * point[0] + matrix[5] * point[1] + matrix[9] * point[2] + matrix[13],
    matrix[2] * point[0] + matrix[6] * point[1] + matrix[10] * point[2] + matrix[14],
  ] as const;
}

function instanceBounds(objectIndex: number, instanceIndex: number) {
  const scene = useApp.getState().scene;
  const object = scene?.objects[objectIndex];
  const instance = object?.instances[instanceIndex];
  const empty = {
    center: [0, 0, 0] as [number, number, number],
    centerZ: 0,
    size: [0, 0, 0] as [number, number, number],
  };
  if (!scene || !object || !instance) return empty;
  const minimum = [Number.POSITIVE_INFINITY, Number.POSITIVE_INFINITY, Number.POSITIVE_INFINITY];
  const maximum = [Number.NEGATIVE_INFINITY, Number.NEGATIVE_INFINITY, Number.NEGATIVE_INFINITY];
  for (const volume of object.volumes) {
    if (volume.type !== "ModelPart") continue;
    for (let index = 0; index < volume.vertexCount; index += 1) {
      const offset = (volume.vertexOffset + index) * 3;
      const local = transform(volume.matrix, [
        scene.positions[offset],
        scene.positions[offset + 1],
        scene.positions[offset + 2],
      ]);
      const world = transform(instance.matrix, local);
      for (let axis = 0; axis < 3; axis += 1) {
        minimum[axis] = Math.min(minimum[axis]!, world[axis]!);
        maximum[axis] = Math.max(maximum[axis]!, world[axis]!);
      }
    }
  }
  if (!Number.isFinite(minimum[0]!)) return empty;
  return {
    center: [0, 1, 2].map((axis) => (minimum[axis]! + maximum[axis]!) / 2) as [number, number, number],
    centerZ: (minimum[2]! + maximum[2]!) / 2,
    size: [maximum[0]! - minimum[0]!, maximum[1]! - minimum[1]!, maximum[2]! - minimum[2]!] as [number, number, number],
  };
}

function SideControls({
  side,
  keep,
  place,
  flip,
  disabled,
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
  busy: boolean;
  onKeep: (value: boolean) => void;
  onPlace: (value: boolean) => void;
  onFlip: (value: boolean) => void;
}) {
  const label = side === "upper" ? "Upper part" : "Lower part";
  const controlsDisabled = busy || disabled;
  return (
    <div className="cut-part-row">
      <span className="cut-part-label">{label}</span>
      <label>
        <input
          type="checkbox"
          aria-label={`Keep ${side} part`}
          checked={keep}
          disabled={controlsDisabled}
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
  const useInches = useApp((state) => state.useInches);
  const [bounds] = useState(() => instanceBounds(object, instance));
  const center = bounds.center;
  const initialZ = bounds.centerZ;
  const [z, setZ] = useState(initialZ);
  const [keepUpper, setKeepUpper] = useState(true);
  const [keepLower, setKeepLower] = useState(true);
  const [placeUpper, setPlaceUpper] = useState(true);
  const [placeLower, setPlaceLower] = useState(false);
  const [flipUpper, setFlipUpper] = useState(false);
  const [flipLower, setFlipLower] = useState(false);
  const [keepAsParts, setKeepAsParts] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const partsDisabled = busy || keepAsParts;
  const canPerform = !busy && Number.isFinite(z) && (keepAsParts || keepUpper || keepLower);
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
    const plane = {
      center: [center[0], center[1], z] as const,
      rotation: [1, 0, 0, 0, 1, 0, 0, 0, 1] as const,
    };
    try {
      if (keepAsParts) await cutObjectToParts(object, instance, plane);
      else await cutObject(object, instance, plane, keepUpper, keepLower, placement);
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
        <div className="cut-size">
          Size: {bounds.size.map((value) => lengthToDisplay(value, useInches).toFixed(2)).join(" x ")}{" "}
          {lengthUnit(useInches)}
        </div>
        <label className="cut-field">
          <span>Cut position</span>
          <input
            type="number"
            className="option-field"
            aria-label="Cut position"
            step="0.01"
            value={Number.isFinite(z) ? (useInches ? lengthToDisplay(z, true).toFixed(2) : z) : ""}
            disabled={busy}
            onChange={(event) =>
              setZ(event.target.value === "" ? Number.NaN : lengthFromDisplay(Number(event.target.value), useInches))
            }
          />
          <span className="cut-unit">{lengthUnit(useInches)}</span>
        </label>
        <button
          type="button"
          className="button"
          disabled={busy || Math.abs(z - initialZ) < 1e-9}
          onClick={() => setZ(initialZ)}
        >
          Reset cutting plane
        </button>
        <div className="cut-section-title">After cut</div>
        <SideControls
          side="upper"
          keep={keepUpper}
          place={placeUpper}
          flip={flipUpper}
          disabled={partsDisabled}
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
          keep={keepLower}
          place={placeLower}
          flip={flipLower}
          disabled={partsDisabled}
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
            disabled={busy}
            onChange={(event) => toggleParts(event.target.checked)}
          />
          Cut to parts
        </label>
        {error && (
          <p className="cut-error" role="alert">
            {error}
          </p>
        )}
        <div className="cut-actions">
          <button type="button" className="button" disabled={!canPerform} onClick={() => void perform()}>
            Perform cut
          </button>
          <button type="button" className="button" disabled={busy} onClick={onClose}>
            Cancel
          </button>
        </div>
      </div>
    </section>
  );
}
