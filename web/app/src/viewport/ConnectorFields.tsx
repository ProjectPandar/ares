import type { CutConnectorShape, CutConnectorStyle, CutConnectorType } from "@ares-slicer/wasm";
import { NumberField } from "./NumberField";
import { CONNECTOR_SHAPES, CONNECTOR_STYLES, CONNECTOR_TYPES, ResetArrow, SliderField } from "./connectorSettings";
import { DEFAULT_CONNECTOR_SETTINGS, type ConnectorSettings } from "../state/cutPlane";

type Apply = (patch: Partial<ConnectorSettings>, snapshot?: string) => void;

export function ConnectorChoiceRows({
  settings,
  apply,
  typeChanged,
}: {
  settings: ConnectorSettings;
  apply: Apply;
  typeChanged: (type: CutConnectorType) => void;
}) {
  return (
    <>
      <div className="cut-row cut-radio-row">
        <span className="cut-label">Type</span>
        {CONNECTOR_TYPES.map(({ value, label }) => (
          <label key={value} className="cut-radio">
            <input
              type="radio"
              name="connector-type"
              value={value}
              checked={settings.type === value}
              onChange={() => typeChanged(value)}
            />
            {label}
          </label>
        ))}
      </div>
      <label className="cut-field cut-row">
        <span className="cut-label">Style</span>
        <select
          aria-label="Style"
          className="option-field"
          value={settings.style ?? ""}
          disabled={settings.type !== "plug"}
          onChange={(event) => apply({ style: event.target.value as CutConnectorStyle })}
        >
          <option value="" disabled hidden />
          {CONNECTOR_STYLES.map(({ value, label }) => (
            <option key={value} value={value}>
              {label}
            </option>
          ))}
        </select>
      </label>
      <label className="cut-field cut-row">
        <span className="cut-label">Shape</span>
        <select
          aria-label="Shape"
          className="option-field"
          value={settings.shape ?? ""}
          disabled={settings.type === "snap"}
          onChange={(event) => apply({ shape: event.target.value as CutConnectorShape })}
        >
          <option value="" disabled hidden />
          {CONNECTOR_SHAPES.map(({ value, label }) => (
            <option key={value} value={value}>
              {label}
            </option>
          ))}
        </select>
      </label>
    </>
  );
}

function TwoInputRow({
  label,
  value,
  tolerance,
  min,
  max,
  toleranceMax,
  apply,
}: {
  label: "Depth" | "Size";
  value: number | undefined;
  tolerance: number | undefined;
  min: number;
  max: number;
  toleranceMax: number;
  apply: Apply;
}) {
  const patch = (next: number) => apply(label === "Depth" ? { depth: next } : { size: next });
  const tolerancePatch = (next: number) =>
    apply(label === "Depth" ? { depthTolerance: next } : { sizeTolerance: next });
  return (
    <div className="cut-slider-row">
      <span className="cut-label">{label}</span>
      <SliderField label={label} value={value} min={min} max={max} step={0.05} onChange={patch} />
      <NumberField
        label={label}
        hideLabel
        value={value ?? Number.NaN}
        min={min}
        max={max}
        step={0.05}
        unit="mm"
        onChange={patch}
      />
      <SliderField
        label={`${label} tolerance`}
        value={tolerance}
        min={0}
        max={toleranceMax}
        step={0.05}
        onChange={tolerancePatch}
      />
      <NumberField
        label={`${label} tolerance`}
        hideLabel
        value={tolerance ?? Number.NaN}
        min={0}
        max={toleranceMax}
        step={0.05}
        unit="mm"
        onChange={tolerancePatch}
      />
    </div>
  );
}

export function ConnectorSizeRows({
  settings,
  apply,
  applyRotation,
  endRotation,
  meanSize,
  depthMin,
}: {
  settings: ConnectorSettings;
  apply: Apply;
  applyRotation: (angle: number) => void;
  endRotation: () => void;
  meanSize: number;
  depthMin: number;
}) {
  const toleranceMax = 0.5 * meanSize;
  const angle = settings.angle ?? Number.NaN;
  const rotate = (next: number) => {
    applyRotation(next);
  };
  return (
    <>
      <TwoInputRow
        label="Depth"
        value={settings.depth}
        tolerance={settings.depthTolerance}
        min={depthMin}
        max={meanSize}
        toleranceMax={toleranceMax}
        apply={apply}
      />
      <TwoInputRow
        label="Size"
        value={settings.size}
        tolerance={settings.sizeTolerance}
        min={1}
        max={meanSize}
        toleranceMax={toleranceMax}
        apply={apply}
      />
      <div className="cut-slider-row">
        <span className="cut-label">Rotation</span>
        <SliderField
          label="Rotation"
          value={settings.angle}
          min={0}
          max={180}
          step={1}
          onChange={rotate}
          onEditEnd={endRotation}
        />
        <NumberField
          label="Rotation"
          hideLabel
          value={angle}
          min={0}
          max={180}
          step={1}
          decimals={0}
          unit="°"
          onChange={rotate}
          onEditEnd={endRotation}
        />
        <ResetArrow
          label="Rotation"
          disabled={!Number.isFinite(angle) || Math.abs(angle) < 1e-6}
          onClick={() => apply({ angle: 0 }, "Reset: Rotation")}
        />
      </div>
    </>
  );
}

function SnapRow({
  label,
  value,
  min,
  max,
  initial,
  apply,
}: {
  label: "Bulge" | "Space";
  value: number;
  min: number;
  max: number;
  initial: number;
  apply: Apply;
}) {
  const patch = (next: number) => apply(label === "Bulge" ? { bulge: next / 100 } : { space: next / 100 });
  return (
    <div className="cut-slider-row">
      <span className="cut-label">{label}</span>
      <SliderField label={label} value={value} min={min} max={max} step={0.05} onChange={patch} />
      <NumberField label={label} hideLabel value={value} min={min} max={max} step={0.05} unit="%" onChange={patch} />
      <ResetArrow
        label={label}
        disabled={!Number.isFinite(value) || Math.abs(value - initial) < 1e-6}
        onClick={() => apply(label === "Bulge" ? { bulge: 0.15 } : { space: 0.3 }, `Reset: ${label}`)}
      />
    </div>
  );
}

export function ConnectorSnapRows({ settings, apply }: { settings: ConnectorSettings; apply: Apply }) {
  const bulge = settings.bulge !== undefined ? settings.bulge * 100 : Number.NaN;
  const space = settings.space !== undefined ? settings.space * 100 : Number.NaN;
  const maxBulge = 100 * (settings.space ?? DEFAULT_CONNECTOR_SETTINGS.space ?? 0.3);
  return (
    <>
      <SnapRow label="Bulge" value={bulge} min={5} max={maxBulge} initial={15} apply={apply} />
      <SnapRow label="Space" value={space} min={10} max={50} initial={30} apply={apply} />
    </>
  );
}
