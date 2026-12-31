import type { CutPlaneState } from "@ares-slicer/wasm";
import { lengthFromDisplay, lengthToDisplay, lengthUnit } from "../state/units";

export function PlanarRows({
  plane,
  useInches,
  positionEdit,
  setPositionEdit,
  busy,
  edit,
  setPlaneCenter,
  resetDisabled,
  onReset,
}: {
  plane: CutPlaneState;
  useInches: boolean;
  positionEdit: { base: number; value: number } | null;
  setPositionEdit: (edit: { base: number; value: number } | null) => void;
  busy: boolean;
  edit: (action: () => Promise<void>) => void;
  setPlaneCenter: (center: [number, number, number]) => Promise<void>;
  resetDisabled: boolean;
  onReset: () => void;
}) {
  return (
    <>
      <div className="cut-row cut-size">
        <span className="cut-label">Size</span>
        <span>
          {[0, 1, 2]
            .map((axis) => lengthToDisplay(plane.boundsMax[axis] - plane.boundsMin[axis], useInches).toFixed(2))
            .join(" x ")}{" "}
          {lengthUnit(useInches)}
        </span>
      </div>
      <div className="cut-row cut-position-row">
        <span className="cut-label">Cut position</span>
        <span>Z:</span>
        <input
          type="number"
          className="option-field"
          aria-label="Cut position"
          step="0.01"
          disabled={busy}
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
        <button
          type="button"
          className="round-icon-button"
          aria-label="Reset cutting plane"
          title="Reset cutting plane"
          disabled={busy || resetDisabled}
          onClick={onReset}
        >
          ↺
        </button>
      </div>
    </>
  );
}
