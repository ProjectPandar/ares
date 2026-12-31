import type { CutGroove, CutGrooveMetrics } from "@ares-slicer/wasm";
import { NumberField } from "./NumberField";

const approx = (a: number, b: number) => Math.abs(a - b) < 1e-6;

function ResetArrow({ label, disabled, onClick }: { label: string; disabled: boolean; onClick: () => void }) {
  return (
    <button
      type="button"
      className="round-icon-button"
      aria-label={label}
      title="Reset"
      disabled={disabled}
      onClick={onClick}
    >
      ↺
    </button>
  );
}

function Range({
  label,
  value,
  min,
  max,
  step,
  disabled,
  wide,
  onChange,
}: {
  label: string;
  value: number;
  min: number;
  max: number;
  step: number;
  disabled: boolean;
  wide?: boolean;
  onChange: (value: number) => void;
}) {
  return (
    <input
      type="range"
      className={`cut-slider${wide ? " cut-slider-wide" : ""}`}
      aria-label={`${label} slider`}
      min={min}
      max={max}
      step={step}
      value={Number.isFinite(value) ? Math.min(Math.max(value, min), max) : min}
      disabled={disabled}
      onChange={(event) => onChange(Number(event.target.value))}
    />
  );
}

type GrooveProps = {
  groove: CutGroove;
  disabled: boolean;
  setGroove: (groove: CutGroove) => void;
};

function SizeRows({
  groove,
  disabled,
  initial,
  meanSize,
  setGroove,
}: GrooveProps & { initial: { depth: number; width: number }; meanSize: number }) {
  return (
    <>
      {(
        [
          ["Depth", "Dovetail depth", groove.depth, initial.depth, groove.depthTolerance, "Dovetail depth tolerance"],
          ["Width", "Dovetail width", groove.width, initial.width, groove.widthTolerance, "Dovetail width tolerance"],
        ] as const
      ).map(([label, name, value, initialValue, tolerance, toleranceName]) => (
        <div className="cut-slider-row" key={name}>
          <span className="cut-label">{label}</span>
          <Range
            label={name}
            value={value}
            min={1}
            max={meanSize}
            step={0.05}
            disabled={disabled}
            onChange={(next) => setGroove({ ...groove, [label === "Depth" ? "depth" : "width"]: next })}
          />
          <NumberField
            label={label}
            ariaLabel={name}
            hideLabel
            value={value}
            step={0.05}
            disabled={disabled}
            unit="mm"
            onChange={(next) => setGroove({ ...groove, [label === "Depth" ? "depth" : "width"]: next })}
          />
          <Range
            label={toleranceName}
            value={tolerance}
            min={0}
            max={Math.min(0.3 * value, 1.5, 0.5 * meanSize)}
            step={0.05}
            disabled={disabled}
            onChange={(next) =>
              setGroove({ ...groove, [label === "Depth" ? "depthTolerance" : "widthTolerance"]: next })
            }
          />
          <NumberField
            label={`${label} tolerance`}
            ariaLabel={toleranceName}
            hideLabel
            value={tolerance}
            step={0.05}
            disabled={disabled}
            unit="mm"
            onChange={(next) =>
              setGroove({ ...groove, [label === "Depth" ? "depthTolerance" : "widthTolerance"]: next })
            }
          />
          <ResetArrow
            label={`Reset ${name}`}
            disabled={disabled || (approx(value, initialValue) && approx(tolerance, 0.1))}
            onClick={() =>
              setGroove({
                ...groove,
                [label === "Depth" ? "depth" : "width"]: initialValue,
                [label === "Depth" ? "depthTolerance" : "widthTolerance"]: 0.1,
              })
            }
          />
        </div>
      ))}
    </>
  );
}

function AngleRows({ groove, disabled, setGroove }: GrooveProps) {
  const rows = [
    ["Flap Angle", "Dovetail flap angle", groove.flapAngleDegrees, 60, 30, 120, "flapAngleDegrees"],
    ["Groove Angle", "Dovetail groove angle", groove.grooveAngleDegrees, 0, 0, 15, "grooveAngleDegrees"],
  ] as const;
  return (
    <>
      {rows.map(([label, name, value, initial, min, max, key]) => (
        <div className="cut-slider-row" key={name}>
          <span className="cut-label">{label}</span>
          <Range
            label={name}
            value={value}
            min={min}
            max={max}
            step={1}
            disabled={disabled}
            onChange={(next) => setGroove({ ...groove, [key]: next })}
          />
          <NumberField
            label={label}
            ariaLabel={name}
            hideLabel
            value={value}
            step={1}
            decimals={0}
            disabled={disabled}
            unit="°"
            onChange={(next) => setGroove({ ...groove, [key]: next })}
          />
          <ResetArrow
            label={`Reset ${name}`}
            disabled={disabled || approx(value, initial)}
            onClick={() => setGroove({ ...groove, [key]: initial })}
          />
        </div>
      ))}
    </>
  );
}

function MultipleRows({
  groove,
  disabled,
  gapMax,
  metrics,
  setGroove,
}: GrooveProps & { gapMax: number; metrics: CutGrooveMetrics | null }) {
  const count = groove.count ?? 1;
  const gap = groove.gap ?? 10;
  const step = (delta: number) => setGroove({ ...groove, count: Math.min(Math.max(1, count + delta), 100) });
  return (
    <>
      <div className="cut-group-heading">Multiple:</div>
      <div className="cut-slider-row cut-count-row">
        <span className="cut-label">Count</span>
        <NumberField
          label="Count"
          ariaLabel="Dovetail count"
          hideLabel
          value={count}
          min={1}
          max={100}
          step={1}
          decimals={0}
          disabled={disabled}
          onChange={(value) => setGroove({ ...groove, count: Math.round(value) })}
        />
        <button
          type="button"
          className="button cut-step"
          aria-label="Decrease Dovetail count"
          disabled={disabled || count <= 1}
          onClick={() => step(-1)}
        >
          -
        </button>
        <button
          type="button"
          className="button cut-step"
          aria-label="Increase Dovetail count"
          disabled={disabled || count >= 100}
          onClick={() => step(1)}
        >
          +
        </button>
        <ResetArrow
          label="Reset Dovetail count"
          disabled={disabled || count === 1}
          onClick={() => setGroove({ ...groove, count: 1 })}
        />
      </div>
      <div className="cut-slider-row">
        <span className="cut-label">Gap</span>
        <Range
          label="Dovetail gap"
          value={gap}
          min={1}
          max={gapMax}
          step={0.05}
          disabled={disabled || count === 1}
          onChange={(value) => setGroove({ ...groove, gap: Math.min(Math.max(1, value), gapMax) })}
        />
        <NumberField
          label="Gap"
          ariaLabel="Dovetail gap"
          hideLabel
          wrapperClass={count === 1 ? "cut-disabled" : undefined}
          value={gap}
          min={1}
          max={gapMax}
          step={0.05}
          disabled={disabled || count === 1}
          unit="mm"
          onChange={(value) => setGroove({ ...groove, gap: Math.min(Math.max(1, value), gapMax) })}
        />
        <ResetArrow
          label="Reset Dovetail gap"
          disabled={disabled || count === 1 || approx(gap, 10)}
          onClick={() => setGroove({ ...groove, gap: 10 })}
        />
      </div>
      <div className={`cut-row cut-spacing-row${count === 1 ? " cut-disabled" : ""}`}>
        <span className="cut-label">Spacing</span>
        <span>{metrics ? `${(gap + metrics.width).toFixed(2)}mm` : ""}</span>
      </div>
    </>
  );
}

export function GrooveRows({
  groove,
  initial,
  disabled,
  meanSize,
  gapMax,
  metrics,
  setGroove,
}: GrooveProps & {
  initial: { depth: number; width: number };
  meanSize: number;
  gapMax: number;
  metrics: CutGrooveMetrics | null;
}) {
  return (
    <>
      <div className="cut-group-heading">Groove:</div>
      <SizeRows groove={groove} disabled={disabled} initial={initial} meanSize={meanSize} setGroove={setGroove} />
      <AngleRows groove={groove} disabled={disabled} setGroove={setGroove} />
      <MultipleRows groove={groove} disabled={disabled} gapMax={gapMax} metrics={metrics} setGroove={setGroove} />
    </>
  );
}
