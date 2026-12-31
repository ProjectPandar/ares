import type { CutConnector, CutConnectorShape, CutConnectorStyle, CutConnectorType } from "@ares-slicer/wasm";
import { useEffect, useRef } from "react";
import { NumberField } from "./NumberField";
import { DEFAULT_CONNECTOR_SETTINGS, type ConnectorSettings, useCutPlane } from "../state/cutPlane";

const TYPES: { value: CutConnectorType; label: string }[] = [
  { value: "plug", label: "Plug" },
  { value: "dowel", label: "Dowel" },
  { value: "snap", label: "Snap" },
];
const STYLES: { value: CutConnectorStyle; label: string }[] = [
  { value: "prism", label: "Prism" },
  { value: "frustum", label: "Frustum" },
];
const SHAPES: { value: CutConnectorShape; label: string }[] = [
  { value: "circle", label: "Circle" },
  { value: "hexagon", label: "Hexagon" },
  { value: "square", label: "Square" },
  { value: "triangle", label: "Triangle" },
];

function fromConnector(connector: CutConnector): ConnectorSettings {
  return {
    type: connector.attributes.type,
    style: connector.attributes.style,
    shape: connector.attributes.shape,
    size: connector.radius * 2,
    depth: connector.height,
    depthTolerance: connector.heightTolerance,
    sizeTolerance: connector.radiusTolerance * 2,
    angle: (connector.zAngle * 180) / Math.PI,
    space: connector.spaceProportion,
    bulge: connector.bulgeProportion,
  };
}

function applySettings(connector: CutConnector, patch: Partial<ConnectorSettings>): CutConnector {
  const next = { ...connector, attributes: { ...connector.attributes } };
  if (patch.size !== undefined) next.radius = patch.size / 2;
  if (patch.sizeTolerance !== undefined) next.radiusTolerance = patch.sizeTolerance / 2;
  if (patch.depth !== undefined) next.height = patch.depth;
  if (patch.depthTolerance !== undefined) next.heightTolerance = patch.depthTolerance;
  if (patch.angle !== undefined) next.zAngle = (patch.angle * Math.PI) / 180;
  if (patch.space !== undefined) next.spaceProportion = patch.space;
  if (patch.bulge !== undefined) next.bulgeProportion = patch.bulge;
  if (patch.type !== undefined) next.attributes.type = patch.type;
  if (patch.style !== undefined) next.attributes.style = patch.style;
  if (patch.shape !== undefined) next.attributes.shape = patch.shape;
  return next;
}

function selectedSettings(connectors: CutConnector[], selected: boolean[]): ConnectorSettings {
  const values = connectors.filter((_, index) => selected[index]).map(fromConnector);
  if (values.length === 0) return {};
  const same = <K extends keyof ConnectorSettings>(key: K): ConnectorSettings[K] => {
    const first = values[0][key];
    return values.every((value) => value[key] === first) ? first : undefined;
  };
  return {
    type: same("type"),
    style: same("style"),
    shape: same("shape"),
    size: same("size"),
    depth: same("depth"),
    depthTolerance: same("depthTolerance"),
    sizeTolerance: same("sizeTolerance"),
    angle: same("angle"),
    space: same("space"),
    bulge: same("bulge"),
  };
}

function SliderField({
  label,
  value,
  min,
  max,
  step,
  disabled,
  onChange,
  onEditEnd,
}: {
  label: string;
  value: number | undefined;
  min: number;
  max: number;
  step: number;
  disabled?: boolean;
  onChange: (value: number) => void;
  onEditEnd?: () => void;
}) {
  return (
    <input
      type="range"
      aria-label={`${label} slider`}
      min={min}
      max={max}
      step={step}
      value={value !== undefined && Number.isFinite(value) ? value : min}
      disabled={disabled || value === undefined}
      onChange={(event) => onChange(Number(event.target.value))}
      onPointerUp={onEditEnd}
      onPointerCancel={onEditEnd}
      onKeyUp={onEditEnd}
      onBlur={onEditEnd}
    />
  );
}

/** `GLGizmoCut3D::render_connectors_input_window` (`GLGizmoCut.cpp:2451-2554`). */
export function ConnectorPanel() {
  const plane = useCutPlane(({ state: value }) => value);
  const connectors = useCutPlane(({ connectors: value }) => value);
  const selected = useCutPlane(({ selected: value }) => value);
  const settings = useCutPlane(({ settings: value }) => value);
  const setSettings = useCutPlane(({ setSettings: action }) => action);
  const updateSelected = useCutPlane(({ updateSelected: action }) => action);
  const connectorClear = useCutPlane(({ connectorClear: action }) => action);
  const cancelConnectors = useCutPlane(({ cancelConnectors: action }) => action);
  const setEditing = useCutPlane(({ setEditing: action }) => action);
  const flip = useCutPlane(({ flip: action }) => action);
  const error = useCutPlane(({ error: value }) => value);
  const setError = useCutPlane(({ setError: action }) => action);
  const rotating = useRef(false);

  useEffect(() => {
    if (selected.some(Boolean)) setSettings(selectedSettings(connectors, selected));
  }, [connectors, selected, setSettings]);

  if (!plane) return null;
  const size = [0, 1, 2].map((axis) => plane.boundsMax[axis] - plane.boundsMin[axis]);
  const meanSize = (size[0] + size[1] + size[2]) / 9;
  const toleranceMax = 0.5 * meanSize;
  const apply = (patch: Partial<ConnectorSettings>, snapshot?: string) => {
    setSettings({ ...settings, ...patch });
    void updateSelected((connector) => applySettings(connector, patch), snapshot);
  };
  const applyRotation = (angle: number) => {
    const snapshot = rotating.current ? undefined : "Edited: Rotation";
    rotating.current = true;
    apply({ angle }, snapshot);
  };
  const endRotation = () => {
    rotating.current = false;
  };
  const resetField = (patch: Partial<ConnectorSettings>, label: string) => {
    setError(null);
    apply(patch, `Reset: ${label}`);
  };
  const typeChanged = (type: CutConnectorType) => {
    const patch: Partial<ConnectorSettings> = { type };
    if (type === "dowel") patch.style = "prism";
    if (type === "snap") patch.shape = "circle";
    apply(patch);
  };
  return (
    <>
      <div className="cut-section-title">Connectors</div>
      {error && (
        <p className="cut-error" role="alert">
          {error}
        </p>
      )}
      <div className="cut-actions">
        <button
          type="button"
          className="button"
          disabled={connectors.length === 0}
          onClick={() => void connectorClear()}
        >
          Remove connectors
        </button>
        <button type="button" className="button" disabled={connectors.length === 0} onClick={() => void flip()}>
          Flip cut plane
        </button>
      </div>
      <fieldset className="cut-connector-type">
        <legend>Type</legend>
        {TYPES.map(({ value, label }) => (
          <label key={value}>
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
      </fieldset>
      <label className="cut-field">
        <span>Style</span>
        <select
          aria-label="Style"
          className="option-field"
          value={settings.style ?? ""}
          disabled={settings.type !== "plug"}
          onChange={(event) => apply({ style: event.target.value as CutConnectorStyle })}
        >
          <option value="" disabled hidden />
          {STYLES.map(({ value, label }) => (
            <option key={value} value={value}>
              {label}
            </option>
          ))}
        </select>
      </label>
      <label className="cut-field">
        <span>Shape</span>
        <select
          aria-label="Shape"
          className="option-field"
          value={settings.shape ?? ""}
          disabled={settings.type === "snap"}
          onChange={(event) => apply({ shape: event.target.value as CutConnectorShape })}
        >
          <option value="" disabled hidden />
          {SHAPES.map(({ value, label }) => (
            <option key={value} value={value}>
              {label}
            </option>
          ))}
        </select>
      </label>
      <div className="cut-section-title">Depth</div>
      <NumberField
        label="Depth"
        value={settings.depth ?? Number.NaN}
        min={settings.type === "snap" ? (settings.size ?? meanSize) : 1}
        max={meanSize}
        step={0.05}
        onChange={(depth) => apply({ depth })}
      />
      <SliderField
        label="Depth"
        value={settings.depth ?? Number.NaN}
        min={settings.type === "snap" ? (settings.size ?? meanSize) : 1}
        max={meanSize}
        step={0.05}
        onChange={(depth) => apply({ depth })}
      />
      <NumberField
        label="Depth tolerance"
        value={settings.depthTolerance ?? Number.NaN}
        min={0}
        max={toleranceMax}
        step={0.05}
        onChange={(depthTolerance) => apply({ depthTolerance })}
      />
      <SliderField
        label="Depth tolerance"
        value={settings.depthTolerance ?? Number.NaN}
        min={0}
        max={toleranceMax}
        step={0.05}
        onChange={(depthTolerance) => apply({ depthTolerance })}
      />
      <div className="cut-section-title">Size</div>
      <NumberField
        label="Size"
        value={settings.size ?? Number.NaN}
        min={1}
        max={meanSize}
        step={0.05}
        onChange={(next) => apply({ size: next })}
      />
      <SliderField
        label="Size"
        value={settings.size ?? Number.NaN}
        min={1}
        max={meanSize}
        step={0.05}
        onChange={(next) => apply({ size: next })}
      />
      <NumberField
        label="Size tolerance"
        value={settings.sizeTolerance ?? Number.NaN}
        min={0}
        max={toleranceMax}
        step={0.05}
        onChange={(sizeTolerance) => apply({ sizeTolerance })}
      />
      <SliderField
        label="Size tolerance"
        value={settings.sizeTolerance ?? Number.NaN}
        min={0}
        max={toleranceMax}
        step={0.05}
        onChange={(sizeTolerance) => apply({ sizeTolerance })}
      />
      <NumberField
        label="Rotation"
        value={settings.angle ?? Number.NaN}
        min={0}
        max={180}
        step={0.05}
        onChange={(angle) => {
          setError(null);
          applyRotation(angle);
        }}
        onEditEnd={endRotation}
      />
      <button
        type="button"
        className="button"
        aria-label="Reset Rotation"
        onClick={() => resetField({ angle: 0 }, "Rotation")}
      >
        Reset
      </button>
      <SliderField
        label="Rotation"
        value={settings.angle ?? Number.NaN}
        min={0}
        max={180}
        step={1}
        onChange={(angle) => {
          setError(null);
          applyRotation(angle);
        }}
        onEditEnd={endRotation}
      />
      {settings.type === "snap" && (
        <>
          <NumberField
            label="Bulge"
            value={settings.bulge !== undefined ? settings.bulge * 100 : Number.NaN}
            min={5}
            max={100 * (settings.space ?? DEFAULT_CONNECTOR_SETTINGS.space ?? 0.3)}
            step={0.05}
            onChange={(value) => apply({ bulge: value / 100 })}
          />
          <button
            type="button"
            className="button"
            aria-label="Reset Bulge"
            onClick={() => resetField({ bulge: 0.15 }, "Bulge")}
          >
            Reset
          </button>
          <NumberField
            label="Space"
            value={settings.space !== undefined ? settings.space * 100 : Number.NaN}
            min={10}
            max={50}
            step={0.05}
            onChange={(value) => apply({ space: value / 100 })}
          />
          <button
            type="button"
            className="button"
            aria-label="Reset Space"
            onClick={() => resetField({ space: 0.3 }, "Space")}
          >
            Reset
          </button>
        </>
      )}
      <div className="cut-actions">
        <button type="button" className="button" onClick={() => void setEditing(false)}>
          Confirm connectors
        </button>
        <button
          type="button"
          className="button"
          onClick={() => {
            void cancelConnectors();
            void setEditing(false);
          }}
        >
          Cancel
        </button>
      </div>
    </>
  );
}
