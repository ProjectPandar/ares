import { CommitNumberField } from "./EmbossFields";
import type { SvgVolumeSettings } from "@ares-slicer/wasm";

/** Size row (`GLGizmoSVG::draw_size`, `GLGizmoSVG.cpp:1707-1853`). */
export function SvgSizeRow({
  settings,
  keepRatio,
  shapePoints,
  disabled,
  canReset,
  onKeepRatio,
  onLockedWidth,
  onWidth,
  onHeight,
  onReset,
}: {
  settings: SvgVolumeSettings;
  keepRatio: boolean;
  shapePoints: number;
  disabled: boolean;
  canReset: boolean;
  onKeepRatio: (keep: boolean) => void;
  onLockedWidth: (width: number) => void;
  onWidth: (width: number | null) => void;
  onHeight: (height: number | null) => void;
  onReset: () => void;
}) {
  const width = Number(settings.width.toFixed(2));
  const height = Number(settings.height.toFixed(2));
  return (
    <div className="svg-size-row">
      <span className="svg-row-label" title={`Scale also changes amount of curve samples (${shapePoints})`}>
        Size
      </span>
      {keepRatio ? (
        <div className="svg-size-slider">
          <input
            type="range"
            aria-label="Width"
            min={5}
            max={100}
            step="any"
            value={width}
            disabled={disabled}
            onChange={(event) => onLockedWidth(Number(event.target.value))}
          />
          <span className="svg-size-value">
            {settings.width.toFixed(2)} x {settings.height.toFixed(2)} mm
          </span>
        </div>
      ) : (
        <div className="svg-size-inputs">
          <CommitNumberField
            label="Width"
            value={width}
            min={0.01}
            max={10000}
            step={0.1}
            unit="mm"
            disabled={disabled}
            onCommit={onWidth}
          />
          <CommitNumberField
            label="Height"
            value={height}
            min={0.01}
            max={10000}
            step={0.1}
            unit="mm"
            disabled={disabled}
            onCommit={onHeight}
          />
        </div>
      )}
      <button
        type="button"
        className="button svg-lock-button"
        aria-label="Lock aspect ratio"
        aria-pressed={keepRatio}
        title="Lock/unlock the aspect ratio of the SVG."
        disabled={disabled}
        onClick={() => onKeepRatio(!keepRatio)}
      >
        {keepRatio ? "🔒" : "🔓"}
      </button>
      {canReset && (
        <button
          type="button"
          className="button"
          aria-label="Reset scale"
          title="Reset scale"
          disabled={disabled}
          onClick={onReset}
        >
          Reset
        </button>
      )}
    </div>
  );
}
