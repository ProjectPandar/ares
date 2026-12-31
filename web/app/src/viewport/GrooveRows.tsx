import type { CutGroove, CutGrooveMetrics } from "@ares-slicer/wasm";
import { NumberField } from "./NumberField";

const approx = (a: number, b: number) => Math.abs(a - b) < 1e-6;

function ResetButton({ label, disabled, onClick }: { label: string; disabled: boolean; onClick: () => void }) {
  return (
    <button type="button" className="button" aria-label={label} disabled={disabled} onClick={onClick}>
      Reset
    </button>
  );
}

function ResetField({
  label,
  value,
  min,
  max,
  step,
  decimals = 2,
  unit,
  disabled,
  resetLabel,
  resetDisabled,
  resetValue,
  onChange,
}: {
  label: string;
  value: number;
  min?: number;
  max?: number;
  step: number;
  decimals?: number;
  unit?: string;
  disabled: boolean;
  resetLabel: string;
  resetDisabled: boolean;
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
        decimals={decimals}
        disabled={disabled}
        unit={unit}
        onChange={onChange}
      />
      <ResetButton label={resetLabel} disabled={disabled || resetDisabled} onClick={() => onChange(resetValue)} />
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
  const depthDefault = approx(groove.depth, initial.depth) && approx(groove.depthTolerance, 0.1);
  const widthDefault = approx(groove.width, initial.width) && approx(groove.widthTolerance, 0.1);
  return (
    <>
      <div className="cut-reset-row">
        <NumberField
          label="Dovetail depth"
          value={groove.depth}
          step={0.01}
          disabled={disabled}
          unit="mm"
          onChange={(depth) => setGroove({ ...groove, depth })}
        />
        <NumberField
          label="Dovetail depth tolerance"
          value={groove.depthTolerance}
          step={0.01}
          disabled={disabled}
          unit="mm"
          onChange={(depthTolerance) => setGroove({ ...groove, depthTolerance })}
        />
        <ResetButton
          label="Reset Dovetail depth"
          disabled={disabled || depthDefault}
          onClick={() => setGroove({ ...groove, depth: initial.depth, depthTolerance: 0.1 })}
        />
      </div>
      <div className="cut-reset-row">
        <NumberField
          label="Dovetail width"
          value={groove.width}
          step={0.01}
          disabled={disabled}
          unit="mm"
          onChange={(width) => setGroove({ ...groove, width })}
        />
        <NumberField
          label="Dovetail width tolerance"
          value={groove.widthTolerance}
          step={0.01}
          disabled={disabled}
          unit="mm"
          onChange={(widthTolerance) => setGroove({ ...groove, widthTolerance })}
        />
        <ResetButton
          label="Reset Dovetail width"
          disabled={disabled || widthDefault}
          onClick={() => setGroove({ ...groove, width: initial.width, widthTolerance: 0.1 })}
        />
      </div>
      <ResetField
        label="Dovetail flap angle"
        value={groove.flapAngleDegrees}
        step={1}
        decimals={0}
        unit="°"
        disabled={disabled}
        resetLabel="Reset Dovetail flap angle"
        resetDisabled={approx(groove.flapAngleDegrees, 60)}
        resetValue={60}
        onChange={(flapAngleDegrees) => setGroove({ ...groove, flapAngleDegrees })}
      />
      <ResetField
        label="Dovetail groove angle"
        value={groove.grooveAngleDegrees}
        step={1}
        decimals={0}
        unit="°"
        disabled={disabled}
        resetLabel="Reset Dovetail groove angle"
        resetDisabled={approx(groove.grooveAngleDegrees, 0)}
        resetValue={0}
        onChange={(grooveAngleDegrees) => setGroove({ ...groove, grooveAngleDegrees })}
      />
      <ResetField
        label="Dovetail count"
        value={count}
        min={1}
        max={100}
        step={1}
        decimals={0}
        disabled={disabled}
        resetLabel="Reset Dovetail count"
        resetDisabled={count === 1}
        resetValue={1}
        onChange={(value) => setGroove({ ...groove, count: Math.round(value) })}
      />
      <div className="cut-reset-row">
        <NumberField
          label="Dovetail gap"
          value={gap}
          min={1}
          max={gapMax}
          step={0.01}
          disabled={disabled || count === 1}
          unit="mm"
          onChange={(value) => setGroove({ ...groove, gap: Math.min(Math.max(1, value), gapMax) })}
        />
        <ResetButton
          label="Reset Dovetail gap"
          disabled={disabled || count === 1 || approx(gap, 10)}
          onClick={() => setGroove({ ...groove, gap: 10 })}
        />
      </div>
      <div className="cut-field cut-spacing-row">
        <span>Spacing</span>
        <span>{metrics ? `${(gap + metrics.width).toFixed(2)}mm` : ""}</span>
      </div>
    </>
  );
}
