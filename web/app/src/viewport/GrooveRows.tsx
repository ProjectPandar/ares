import type { CutGroove, CutGrooveMetrics } from "@ares-slicer/wasm";
import { NumberField } from "./NumberField";

function ResetField({
  label,
  value,
  min,
  max,
  step,
  unit,
  disabled,
  resetLabel,
  resetValue,
  onChange,
}: {
  label: string;
  value: number;
  min?: number;
  max?: number;
  step: number;
  unit: string;
  disabled: boolean;
  resetLabel: string;
  resetValue: number;
  onChange: (value: number) => void;
}) {
  return (
    <div className="cut-reset-row">
      <NumberField
        label={label}
        value={value}
        min={min}
        max={max}
        step={step}
        disabled={disabled}
        unit={unit}
        onChange={onChange}
      />
      <button type="button" className="button" aria-label={resetLabel} onClick={() => onChange(resetValue)}>
        Reset
      </button>
    </div>
  );
}

export function GrooveRows({
  groove,
  initial,
  disabled,
  gapMax,
  metrics,
  setGroove,
}: {
  groove: CutGroove;
  initial: { depth: number; width: number };
  disabled: boolean;
  gapMax: number;
  metrics: CutGrooveMetrics | null;
  setGroove: (groove: CutGroove) => void;
}) {
  const count = groove.count ?? 1;
  const gap = groove.gap ?? 10;
  const unit = "mm";
  return (
    <>
      <ResetField
        label="Dovetail depth"
        value={groove.depth}
        step={0.01}
        unit={unit}
        disabled={disabled}
        resetLabel="Reset Dovetail depth"
        resetValue={initial.depth}
        onChange={(depth) => setGroove({ ...groove, depth })}
      />
      <NumberField
        label="Dovetail depth tolerance"
        value={groove.depthTolerance}
        step={0.01}
        disabled={disabled}
        unit={unit}
        onChange={(depthTolerance) => setGroove({ ...groove, depthTolerance })}
      />
      <ResetField
        label="Dovetail width"
        value={groove.width}
        step={0.01}
        unit={unit}
        disabled={disabled}
        resetLabel="Reset Dovetail width"
        resetValue={initial.width}
        onChange={(width) => setGroove({ ...groove, width })}
      />
      <NumberField
        label="Dovetail width tolerance"
        value={groove.widthTolerance}
        step={0.01}
        disabled={disabled}
        unit={unit}
        onChange={(widthTolerance) => setGroove({ ...groove, widthTolerance })}
      />
      <ResetField
        label="Dovetail flap angle"
        value={groove.flapAngleDegrees}
        step={0.01}
        unit={unit}
        disabled={disabled}
        resetLabel="Reset Dovetail flap angle"
        resetValue={60}
        onChange={(flapAngleDegrees) => setGroove({ ...groove, flapAngleDegrees })}
      />
      <ResetField
        label="Dovetail groove angle"
        value={groove.grooveAngleDegrees}
        step={0.01}
        unit={unit}
        disabled={disabled}
        resetLabel="Reset Dovetail groove angle"
        resetValue={0}
        onChange={(grooveAngleDegrees) => setGroove({ ...groove, grooveAngleDegrees })}
      />
      <ResetField
        label="Dovetail count"
        value={count}
        min={1}
        max={100}
        step={1}
        unit={unit}
        disabled={disabled}
        resetLabel="Reset Dovetail count"
        resetValue={1}
        onChange={(value) => setGroove({ ...groove, count: Math.round(value) })}
      />
      <NumberField
        label="Dovetail gap"
        value={gap}
        min={1}
        max={gapMax}
        step={0.01}
        disabled={disabled || count === 1}
        unit={unit}
        onChange={(value) => setGroove({ ...groove, gap: Math.min(Math.max(1, value), gapMax) })}
      />
      <div className="cut-field cut-spacing-row">
        <span>Spacing</span>
        <span>{metrics ? `${(gap + metrics.width).toFixed(2)}mm` : ""}</span>
      </div>
    </>
  );
}
