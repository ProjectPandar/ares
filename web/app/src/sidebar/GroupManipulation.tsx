import { useEffect, useState } from "react";
import type { CoordinateType, PlaterSession, Scene } from "@ares-slicer/wasm";
import { ObjectIcon } from "../shell/icons";
import { editSelectionTransform } from "../state/plates";
import { flatSelectionKeys, type SelectionTransformState } from "../state/selectionTransform";
import { setCoordinateType, useApp } from "../state/store";
import { lengthFromDisplay, lengthToDisplay, lengthUnit } from "../state/units";
import { changes, CoordinatesCombo, Fields, type Axis } from "./ManipulationFields";
import { ObjectManipulationAlign } from "./ObjectManipulationAlign";
import { Section } from "./Section";

const RADIANS = Math.PI / 180;

/**
 * `GizmoObjectManipulation` Group operations (`GizmoObjectManipulation.cpp:185-193, 304-470,
 * 755-900, 1097-1155, 1360-1405`): every field starts at the reset value (Translate/Rotate 0,
 * Scale 100, Size the common box), each edit is one relative `transformSelection` call with one
 * snapshot, and the fields return to the start values afterwards. MultipleFullObject is World
 * only (`:847-855`); the mode comes from `state/selectionMode.ts`.
 */
export function GroupManipulation({
  scene,
  plater,
  state,
  worldOnly,
  disabled,
  coordinates,
  object,
}: {
  scene: Scene;
  plater: PlaterSession;
  state: SelectionTransformState;
  worldOnly: boolean;
  disabled: boolean;
  coordinates: CoordinateType;
  object: number;
}) {
  const useInches = useApp((app) => app.useInches);
  const assembleView = useApp((app) => app.assembleView);
  const unit = lengthUnit(useInches);
  const effective: CoordinateType = worldOnly ? "world" : coordinates;
  const keys = flatSelectionKeys(state.keys);
  const signature = keys.join(",");
  const [geometry, setGeometry] = useState<{ signature: string; size: number[] } | null>(null);
  const [uniform, setUniform] = useState(true);
  useEffect(() => {
    if (!scene || assembleView) return;
    let stale = false;
    const selected = signature.split(",").map(Number);
    void plater.selectionGeometry(selected, "world").then(
      ({ size }) => !stale && setGeometry({ signature, size }),
      () => undefined,
    );
    return () => {
      stale = true;
    };
    // `signature` names the selected keys; `scene` refreshes the box after an edit.
  }, [plater, signature, scene, assembleView]);
  const size = geometry?.signature === signature ? geometry.size : null;
  const shownSize = size ? size.map((value) => lengthToDisplay(value, useInches)) : [0, 0, 0];
  const edit = (operation: Parameters<typeof editSelectionTransform>[2], snapshot: string) =>
    editSelectionTransform(state.mode, keys, operation, snapshot);

  return (
    <Section icon={<ObjectIcon />} title="Group operations">
      <CoordinatesCombo value={coordinates} worldOnly={worldOnly} disabled={disabled} onChange={setCoordinateType} />
      <div className="manipulation" role="group" aria-label="Rotate coordinates">
        <span className="manipulation-title">Rotate</span>
        <span className="manipulation-unit" data-testid="rotate-coordinates">
          World
        </span>
      </div>
      <Fields
        name="Translate"
        values={[0, 0, 0]}
        unit={unit}
        disabled={disabled}
        onCommit={(axis: Axis, value) => {
          const mm = lengthFromDisplay(value, useInches);
          if (!changes(0, mm)) return;
          const displacement: [number, number, number] = [0, 0, 0];
          displacement[axis] = mm;
          void edit({ kind: "translate", displacement, coordinates: effective }, "Set Position");
        }}
      />
      <Fields
        name="Rotate (relative)"
        values={[0, 0, 0]}
        unit="°"
        disabled={disabled}
        onCommit={(axis: Axis, degrees) => {
          if (!changes(0, degrees)) return;
          const radians: [number, number, number] = [0, 0, 0];
          radians[axis] = degrees * RADIANS;
          void edit({ kind: "rotate", radians }, "Set orientation");
        }}
      />
      <Fields
        name="Rotate (absolute)"
        values={[0, 0, 0]}
        unit="°"
        disabled={disabled}
        onCommit={(axis: Axis, degrees) => {
          if (!changes(0, degrees)) return;
          const radians: [number, number, number] = [0, 0, 0];
          radians[axis] = degrees * RADIANS;
          void edit({ kind: "rotate", radians }, "set absolute orientation");
        }}
      />
      {!assembleView && (
        <>
          <Fields
            name="Scale"
            values={[100, 100, 100]}
            unit="%"
            disabled={disabled}
            onCommit={(axis: Axis, value) => {
              if (value <= 0 || !changes(100, value)) return;
              const factor: [number, number, number] = uniform ? [value / 100, value / 100, value / 100] : [1, 1, 1];
              if (!uniform) factor[axis] = value / 100;
              void edit({ kind: "scale", factor, coordinates: effective, absolute: false }, "Set scale");
            }}
          />
          <Fields
            name="Size"
            values={shownSize}
            unit={unit}
            disabled={disabled}
            onCommit={(axis: Axis, value) => {
              if (!size || value <= 0 || !changes(shownSize[axis], value)) return;
              const factor: [number, number, number] = [1, 1, 1];
              const ratio = lengthFromDisplay(value, useInches) / size[axis];
              if (uniform) factor.fill(ratio);
              else factor[axis] = ratio;
              void edit({ kind: "scale", factor, coordinates: effective, absolute: false }, "Set scale");
            }}
          />
          <label className="manipulation-toggle">
            <input
              type="checkbox"
              checked={uniform}
              disabled={disabled}
              onChange={(event) => setUniform(event.target.checked)}
            />
            Uniform scale
          </label>
          <ObjectManipulationAlign object={object} disabled={disabled} coordinates={effective} />
        </>
      )}
    </Section>
  );
}
