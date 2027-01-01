import { useEffect, useState } from "react";
import { ObjectIcon } from "../shell/icons";
import type { CoordinateType, ScaleAndSize } from "@ares-slicer/wasm";
import {
  resetInstanceScale,
  rotateInstance,
  setInstancePosition,
  setInstanceRotation,
  setInstanceScale,
  setInstanceSize,
} from "../state/plates";
import { setCoordinateType, useApp } from "../state/store";
import { lengthFromDisplay, lengthToDisplay, lengthUnit } from "../state/units";
import { takeSnapshot } from "../state/undoRedo";
import { Section } from "./Section";
import { ObjectManipulationAlign } from "./ObjectManipulationAlign";

const AXES = ["X", "Y", "Z"] as const;
type Axis = 0 | 1 | 2;

/** `EPSILON` (`libslic3r.h:52`). */
const EPSILON = 1e-4;

/** `m_cache.*_rounded` (`GizmoObjectManipulation.cpp:251-252`): the value the field shows. */
function rounded(value: number) {
  return Math.round(value * 100) / 100;
}

function changes(shown: number, value: number) {
  return Math.abs(rounded(shown) - value) >= EPSILON;
}

/** A coordinate field committed on Enter or blur; external changes replace the text. */
// A coordinate field committed on Enter or blur; what is being typed stays until then, as in ImGui's active input.
function CoordinateField({
  name,
  label,
  value,
  unit,
  disabled,
  onCommit,
}: {
  name: string;
  label: string;
  value: number;
  unit: string;
  disabled: boolean;
  onCommit: (value: number) => void;
}) {
  // GizmoObjectManipulation shows two decimals (`%.2f`).
  const shown = value.toFixed(2);
  const [draft, setDraft] = useState<string | null>(null);
  const text = draft ?? shown;
  const commit = () => {
    setDraft(null);
    const parsed = Number(text);
    if (text.trim() !== "" && Number.isFinite(parsed) && text !== shown) onCommit(parsed);
  };
  return (
    <label className="manipulation-field">
      <span>{label}</span>
      <input
        className="option-field"
        aria-label={`${name} ${label}`}
        value={text}
        disabled={disabled}
        inputMode="decimal"
        onChange={(event) => setDraft(event.target.value)}
        onBlur={commit}
        onKeyDown={(event) => {
          if (event.key === "Enter") commit();
        }}
      />
      <span className="manipulation-unit">{unit}</span>
    </label>
  );
}

function Fields({
  name,
  values,
  unit,
  disabled,
  onCommit,
}: {
  name: string;
  values: readonly number[];
  unit: string;
  disabled: boolean;
  onCommit: (axis: Axis, value: number) => void;
}) {
  return (
    <div className="manipulation" role="group" aria-label={name}>
      <span className="manipulation-title">{name}</span>
      {AXES.map((label, axis) => (
        <CoordinateField
          key={label}
          name={name}
          label={label}
          value={values[axis]}
          unit={unit}
          disabled={disabled}
          onCommit={(value) => onCommit(axis as Axis, value)}
        />
      ))}
    </div>
  );
}

/**
 * GizmoObjectManipulation for the selected copy: Position, Rotate (World) and Scale/Size in the
 * chosen World/Object coordinates (`docs/architecture/2026-12-23-plater-object-coordinates.md`).
 * Position/Scale/Size use the shared selector (`change_position_value`, `change_scale_value`,
 * `change_size_value`); Rotate stays World (`GLGizmoRotate.cpp:603-612`); fields are disabled while
 * a part is selected, which is the part panel of chain 4.
 */
export function ObjectManipulation() {
  const scene = useApp((state) => state.scene);
  const plater = useApp((state) => state.plater);
  const selected = useApp((state) => state.selectedObject);
  const selectedInstance = useApp((state) => state.selectedInstance);
  const selection = useApp((state) => state.filamentSelection);
  const slicing = useApp((state) => state.slice.status === "slicing");
  const useInches = useApp((state) => state.useInches);
  const object = scene && plater ? scene.objects.findIndex(({ id }) => id === selected) : -1;
  const item = object < 0 ? null : scene!.objects[object];
  const partSelected = selection.some((target) => target.volume !== undefined);
  const multipleObjects =
    new Set(selection.filter((target) => target.volume === undefined).map((target) => target.object)).size > 1;
  const instance =
    item && selectedInstance !== null && selectedInstance >= 0 && selectedInstance < item.instances.length
      ? selectedInstance
      : 0;
  const matrix = item?.instances[instance]?.matrix ?? null;
  const coordinates = useApp((state) => state.coordinates);
  const effective: CoordinateType = multipleObjects ? "world" : coordinates;
  const [fields, setFields] = useState<
    ({ matrix: readonly number[]; coordinates: CoordinateType; degrees: number[] } & ScaleAndSize) | null
  >(null);
  const [uniform, setUniform] = useState(true);

  useEffect(() => {
    if (!plater || !matrix) return;
    let stale = false;
    void Promise.all([
      plater.absoluteRotation(object, instance),
      plater.scaleAndSize(object, instance, effective),
    ]).then(
      ([degrees, scaleAndSize]) => !stale && setFields({ matrix, coordinates: effective, degrees, ...scaleAndSize }),
    );
    return () => {
      stale = true;
    };
  }, [plater, object, instance, matrix, effective]);

  if (!matrix) return null;
  const target = { object, instance };
  const disabled = slicing || partSelected;
  const unit = lengthUnit(useInches);
  const world = effective === "world";
  const currentPosition = world ? [matrix[12], matrix[13], matrix[14]] : [0, 0, 0];
  const radians = (axis: Axis, degrees: number) =>
    [0, 1, 2].map((index) => (index === axis ? (degrees * Math.PI) / 180 : 0)) as [number, number, number];
  const currentFields = fields?.matrix === matrix && fields.coordinates === effective ? fields : null;
  return (
    <Section icon={<ObjectIcon />} title="Object operations">
      <div className="manipulation" role="group" aria-label="Coordinates">
        <span className="manipulation-title">Coordinates</span>
        <select
          className="option-field"
          aria-label="Coordinate system"
          value={effective}
          disabled={slicing || multipleObjects}
          onChange={(event) => setCoordinateType(event.target.value as CoordinateType)}
        >
          <option value="world">World</option>
          {!multipleObjects && <option value="object">Object</option>}
        </select>
      </div>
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
      <ObjectManipulationAlign object={object} disabled={slicing} coordinates={effective} />
    </Section>
  );
}
