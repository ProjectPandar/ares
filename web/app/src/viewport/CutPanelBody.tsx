import type { CutPlaneState } from "@ares-slicer/wasm";
import type { useCutGrooveState, useCutSidesState } from "./cutPanelState";
import { AfterCutRows } from "./AfterCutRows";
import { GrooveRows } from "./GrooveRows";
import { PlanarRows } from "./PlanarRows";

export interface CutPanelBodyProps {
  plane: CutPlaneState | null;
  useInches: boolean;
  positionEdit: { base: number; value: number } | null;
  setPositionEdit: (edit: { base: number; value: number } | null) => void;
  busy: boolean;
  edit: (action: () => Promise<void>) => void;
  setPlaneCenter: (center: [number, number, number]) => Promise<void>;
  resetPlaneDisabled: boolean;
  onResetPlane: () => void;
  groove: ReturnType<typeof useCutGrooveState>;
  sides: ReturnType<typeof useCutSidesState>;
  keepUpper: boolean;
  keepLower: boolean;
  hasConnectors: boolean;
  selectionValid: boolean;
  selectionOneObject: boolean;
  keepAsParts: boolean;
  connectorsDisabled: boolean;
  resetDisabled: boolean;
  canPerform: boolean;
  sideDisabled: boolean;
  onAddConnectors: () => void;
  onReset: () => void;
  onPerform: () => void;
  onClose: () => void;
}

export function CutPanelBody(props: CutPanelBodyProps) {
  const g = props.groove;
  const s = props.sides;
  return (
    <>
      <label className="cut-field cut-row">
        <span className="cut-label">Mode</span>
        <select
          aria-label="Cut mode"
          className="option-field"
          value={g.grooveMode ? "groove" : "planar"}
          disabled={props.busy || props.hasConnectors}
          onChange={(event) => g.setGrooveMode(event.target.value === "groove")}
        >
          <option value="planar">Planar</option>
          <option value="groove">Dovetail</option>
        </select>
      </label>
      {props.plane && (
        <PlanarRows
          plane={props.plane}
          useInches={props.useInches}
          positionEdit={props.positionEdit}
          setPositionEdit={props.setPositionEdit}
          busy={props.busy}
          edit={props.edit}
          setPlaneCenter={props.setPlaneCenter}
          resetDisabled={props.resetPlaneDisabled}
          onReset={props.onResetPlane}
        />
      )}
      <hr className="cut-separator" />
      {!g.grooveMode && (
        <>
          <button
            type="button"
            className="button cut-add-connectors"
            disabled={props.connectorsDisabled}
            onClick={props.onAddConnectors}
          >
            {props.hasConnectors ? "Edit connectors" : "Add connectors"}
          </button>
          <hr className="cut-separator" />
        </>
      )}
      {g.grooveMode && (
        <div onPointerDown={g.holdSlider}>
          <GrooveRows
            groove={g.groove}
            initial={g.initial}
            disabled={props.busy || !props.plane}
            meanSize={g.meanSize}
            gapMax={g.gapMax}
            metrics={g.metrics}
            setGroove={g.setGroove}
          />
          <hr className="cut-separator" />
        </div>
      )}
      <AfterCutRows
        busy={props.busy}
        grooveMode={g.grooveMode}
        hasConnectors={props.hasConnectors}
        selectionValid={props.selectionValid}
        selectionOneObject={props.selectionOneObject}
        keepAsParts={props.keepAsParts}
        resetDisabled={props.resetDisabled}
        canPerform={props.canPerform}
        lockKeep={props.hasConnectors}
        sideDisabled={props.sideDisabled}
        upper={{
          keep: props.keepUpper,
          place: s.placeUpper,
          flip: s.flipUpper,
          onKeep: s.setKeepUpper,
          onPlace: (value) => s.changePlace("upper", value),
          onFlip: (value) => s.changeFlip("upper", value),
        }}
        lower={{
          keep: props.keepLower,
          place: s.placeLower,
          flip: s.flipLower,
          onKeep: s.setKeepLower,
          onPlace: (value) => s.changePlace("lower", value),
          onFlip: (value) => s.changeFlip("lower", value),
        }}
        onToggleParts={s.toggleParts}
        onReset={props.onReset}
        onPerform={props.onPerform}
        onClose={props.onClose}
      />
    </>
  );
}
