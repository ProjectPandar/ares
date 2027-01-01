import { useState } from "react";
import type { CoordinateType } from "@ares-slicer/wasm";

export const AXES = ["X", "Y", "Z"] as const;
export type Axis = 0 | 1 | 2;

/** `EPSILON` (`libslic3r.h:52`). */
export const EPSILON = 1e-4;

/** `m_cache.*_rounded` (`GizmoObjectManipulation.cpp:251-252`): the value the field shows. */
export function rounded(value: number) {
  return Math.round(value * 100) / 100;
}

export function changes(shown: number, value: number) {
  return Math.abs(rounded(shown) - value) >= EPSILON;
}

/** A coordinate field committed on Enter or blur; external changes replace the text. */
export function CoordinateField({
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
  // A coordinate field committed on Enter or blur; what is being typed stays until then, as in ImGui's active input.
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

export function Fields({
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

/** The World/Object coordinate selector (`GizmoObjectManipulation.cpp:835-872, 1365-1385`). */
export function CoordinatesCombo({
  value,
  worldOnly,
  disabled,
  onChange,
}: {
  value: CoordinateType;
  worldOnly: boolean;
  disabled: boolean;
  onChange: (value: CoordinateType) => void;
}) {
  return (
    <div className="manipulation" role="group" aria-label="Coordinates">
      <span className="manipulation-title">Coordinates</span>
      <select
        className="option-field"
        aria-label="Coordinate system"
        value={worldOnly ? "world" : value}
        disabled={disabled || worldOnly}
        onChange={(event) => onChange(event.target.value as CoordinateType)}
      >
        <option value="world">World</option>
        {!worldOnly && <option value="object">Object</option>}
      </select>
    </div>
  );
}
