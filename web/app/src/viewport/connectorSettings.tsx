import type { CutConnector, CutConnectorShape, CutConnectorStyle, CutConnectorType } from "@ares-slicer/wasm";
import type { ConnectorSettings } from "../state/cutPlane";

export interface ConnectorOption<T> {
  value: T;
  label: string;
}

export const CONNECTOR_TYPES: ConnectorOption<CutConnectorType>[] = [
  { value: "plug", label: "Plug" },
  { value: "dowel", label: "Dowel" },
  { value: "snap", label: "Snap" },
];
export const CONNECTOR_STYLES: ConnectorOption<CutConnectorStyle>[] = [
  { value: "prism", label: "Prism" },
  { value: "frustum", label: "Frustum" },
];
export const CONNECTOR_SHAPES: ConnectorOption<CutConnectorShape>[] = [
  { value: "circle", label: "Circle" },
  { value: "hexagon", label: "Hexagon" },
  { value: "square", label: "Square" },
  { value: "triangle", label: "Triangle" },
];

export function fromConnector(connector: CutConnector): ConnectorSettings {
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

export function applySettings(connector: CutConnector, patch: Partial<ConnectorSettings>): CutConnector {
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

export function selectedSettings(connectors: CutConnector[], selected: boolean[]): ConnectorSettings {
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

export function SliderField({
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
      className="cut-slider"
      aria-label={`${label} slider`}
      min={min}
      max={max}
      step={step}
      value={value !== undefined && Number.isFinite(value) ? Math.min(Math.max(value, min), max) : min}
      disabled={disabled || value === undefined}
      onChange={(event) => onChange(Number(event.target.value))}
      onPointerUp={onEditEnd}
      onPointerCancel={onEditEnd}
      onKeyUp={onEditEnd}
      onBlur={onEditEnd}
    />
  );
}

export function ResetArrow({
  label,
  ariaLabel,
  disabled,
  onClick,
}: {
  label: string;
  ariaLabel?: string;
  disabled: boolean;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      className="round-icon-button"
      aria-label={ariaLabel ?? `Reset ${label}`}
      title={ariaLabel ?? "Reset"}
      disabled={disabled}
      onClick={onClick}
    >
      ↺
    </button>
  );
}
