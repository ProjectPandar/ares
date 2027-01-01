import { useEffect, useState } from "react";
import { ObjectIcon } from "../shell/icons";
import type { ScaleAndSize } from "@ares-slicer/wasm";
import {
  resetInstanceScale,
  rotateInstance,
  setInstancePosition,
  setInstanceRotation,
  setInstanceScale,
  setInstanceSize,
} from "../state/plates";
import { selectionKind, selectionTransform, singleFullInstance } from "../state/selectionTransform";
import { setCoordinateType, useApp } from "../state/store";
import { lengthFromDisplay, lengthToDisplay, lengthUnit } from "../state/units";
import { takeSnapshot } from "../state/undoRedo";
import { GroupManipulation } from "./GroupManipulation";
import { changes, CoordinatesCombo, Fields, type Axis } from "./ManipulationFields";
import { ObjectManipulationAlign } from "./ObjectManipulationAlign";
import { Section } from "./Section";

/**
 * GizmoObjectManipulation: Object operations for one selected copy (`GizmoObjectManipulation.cpp:130-160,
 * 304-318, 755-900`), Volume operations' disabled fields for one selected volume, and Group
 * operations for several selected instances or parts (`GroupManipulation.tsx`).
 */
export function ObjectManipulation() {
  const scene = useApp((state) => state.scene);
  const plater = useApp((state) => state.plater);
  const selected = useApp((state) => state.selectedObject);
  const selectedInstance = useApp((state) => state.selectedInstance);
  const selection = useApp((state) => state.filamentSelection);
  const slicing = useApp((state) => state.slice.status === "slicing");
  const useInches = useApp((state) => state.useInches);
  const coordinates = useApp((state) => state.coordinates);
  const assembleView = useApp((state) => state.assembleView);
  const object = scene && plater ? scene.objects.findIndex(({ id }) => id === selected) : -1;
  const item = object < 0 ? null : scene!.objects[object];
  const partSelected = selection.some((target) => target.volume !== undefined);
  const instance =
    item && selectedInstance !== null && selectedInstance >= 0 && selectedInstance < item.instances.length
      ? selectedInstance
      : 0;
  // The fields show the volumes of the active canvas (GizmoObjectManipulation.cpp:115-125).
  const copy = item?.instances[instance];
  const matrix = (assembleView ? copy?.assembleTransform : copy?.matrix) ?? null;
  const transform = selectionTransform(scene, selection);
  const kind = transform ? selectionKind(scene, transform.keys) : null;
  const fullInstance = transform ? singleFullInstance(scene, transform.keys) : false;
  const singleVolume = kind === "SingleVolume" || kind === "SingleModifier";
  const group = selection.length > 1 && transform !== null && !fullInstance && !singleVolume;
  const [fields, setFields] = useState<
    ({ matrix: readonly number[]; coordinates: typeof coordinates; degrees: number[] } & ScaleAndSize) | null
  >(null);
  const [uniform, setUniform] = useState(true);
  const effective = coordinates;

  useEffect(() => {
    if (!plater || !matrix || group) return;
    let stale = false;
    void Promise.all([
      plater.absoluteRotation(object, instance, assembleView ? "assemble" : "prepare"),
      plater.scaleAndSize(object, instance, effective),
    ]).then(
      ([degrees, scaleAndSize]) => !stale && setFields({ matrix, coordinates: effective, degrees, ...scaleAndSize }),
    );
    return () => {
      stale = true;
    };
  }, [plater, object, instance, matrix, effective, group, assembleView]);

  if (scene && plater && transform && group)
    return (
      <GroupManipulation
        scene={scene}
        plater={plater}
        state={transform}
        worldOnly={kind === "MultipleFullObject"}
        disabled={slicing}
        coordinates={effective}
        object={object}
      />
    );
  if (!matrix) return null;
  const target = { object, instance };
  const disabled = slicing || (partSelected && !fullInstance);
  const unit = lengthUnit(useInches);
  const world = effective === "world";
  const currentPosition = world ? [matrix[12], matrix[13], matrix[14]] : [0, 0, 0];
  const radians = (axis: Axis, degrees: number) =>
    [0, 1, 2].map((index) => (index === axis ? (degrees * Math.PI) / 180 : 0)) as [number, number, number];
  const currentFields = fields?.matrix === matrix && fields.coordinates === effective ? fields : null;
  return (
    <Section icon={<ObjectIcon />} title="Object operations">
      <CoordinatesCombo value={effective} worldOnly={false} disabled={slicing} onChange={setCoordinateType} />
      <div className="manipulation" role="group" aria-label="Rotate coordinates">
        <span className="manipulation-title">Rotate</span>
        <span className="manipulation-unit" data-testid="rotate-coordinates">
          World
        </span>
      </div>
      <Fields
        name={world ? "Position" : "Relative"}
        values={currentPosition.map((value) => lengthToDisplay(value, useInches))}
        unit={unit}
        disabled={disabled}
        onCommit={(axis, value) => {
          const mm = lengthFromDisplay(value, useInches);
          if (changes(currentPosition[axis], mm)) void setInstancePosition(target, axis, mm, effective);
        }}
      />
      <Fields
        name="Rotate (relative)"
        values={[0, 0, 0]}
        unit="°"
        disabled={disabled}
        onCommit={(axis, degrees) => {
          if (changes(0, degrees)) {
            takeSnapshot();
            void rotateInstance(target, radians(axis, degrees));
          }
        }}
      />
      {currentFields && (
        <>
          <Fields
            name="Rotate (absolute)"
            values={currentFields.degrees}
            unit="°"
            disabled={disabled}
            onCommit={(axis, degrees) => {
              if (changes(currentFields.degrees[axis], degrees)) void setInstanceRotation(target, axis, degrees);
            }}
          />
          {/* The assembly view has only the move and rotate tools (GLGizmosManager.cpp:89-101). */}
          {!assembleView && (
            <>
              <Fields
                name="Scale"
                values={currentFields.scale}
                unit="%"
                disabled={disabled}
                onCommit={(axis, value) => {
                  if (value > 0 && changes(currentFields.scale[axis], value))
                    void setInstanceScale(target, { axis, value, uniform }, effective);
                }}
              />
              {/* m_show_clear_scale (GizmoObjectManipulation.cpp:299); reset_scale_value sets each axis to 100. */}
              {Math.hypot(...currentFields.scale.map((value) => value / 100 - 1)) > 0.001 && (
                <button
                  type="button"
                  className="side-button manipulation-reset"
                  disabled={disabled}
                  onClick={() => void resetInstanceScale(target, uniform, effective)}
                >
                  Reset scale
                </button>
              )}
              <Fields
                name="Size"
                values={currentFields.size.map((value) => lengthToDisplay(value, useInches))}
                unit={unit}
                disabled={disabled}
                onCommit={(axis, value) => {
                  const mm = lengthFromDisplay(value, useInches);
                  if (mm > 0 && changes(currentFields.size[axis], mm))
                    void setInstanceSize(target, { axis, value: mm, uniform }, effective);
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
            </>
          )}
        </>
      )}
      {!assembleView && <ObjectManipulationAlign object={object} disabled={slicing} coordinates={effective} />}
    </Section>
  );
}
