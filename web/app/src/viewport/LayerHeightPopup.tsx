import { type RefObject, useId, useState } from "react";
import { type LayerHeightReset, editLayerHeightProfile } from "../state/layerHeight";
import { LayerHeightBrush } from "./LayerHeightBrush";

type SmoothingSettings = { radius: number; keepMin: boolean };
export type SmoothingControls = [SmoothingSettings, (settings: SmoothingSettings) => void];
const MIN_RADIUS = 1;
const MAX_RADIUS = 10;

function focusSliderInput(input: HTMLInputElement | null) {
  input?.focus();
  input?.select();
}

export function LayerHeightPopup({
  onClose,
  brushWidth,
  smoothing,
}: {
  onClose: () => void;
  brushWidth: RefObject<number>;
  smoothing: SmoothingControls;
}) {
  const [quality, setQuality] = useState(0.5);
  const [{ radius, keepMin }, setSmoothing] = smoothing;
  const sliderId = useId();
  const [radiusText, setRadiusText] = useState<string>();
  const [editingSlider, setEditingSlider] = useState(false);
  const commitRadius = (value: number) => {
    if (Number.isFinite(value)) {
      setSmoothing({ radius: Math.max(MIN_RADIUS, Math.min(MAX_RADIUS, Math.trunc(value))), keepMin });
    }
  };
  const [busy, setBusy] = useState(false);
  const [revision, setRevision] = useState(0);
  const [error, setError] = useState<string>();
  const [reset, setReset] = useState<LayerHeightReset>();
  const apply = async (run: () => Promise<void>) => {
    setBusy(true);
    setError(undefined);
    try {
      await run();
      setReset(undefined);
      setRevision((value) => value + 1);
    } catch (failure) {
      setError(String(failure));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="popup" role="dialog" aria-labelledby="layer-height-title">
      <header className="dialog-header">
        <div className="dialog-heading">
          <h1 id="layer-height-title">Variable layer height</h1>
        </div>
        <button className="button close" type="button" aria-label="Close" disabled={busy} onClick={onClose}>
          {"×"}
        </button>
      </header>
      <div className="dialog-body">
        <div className="stack">
          <label className="field">
            <span>Quality / Speed</span>
            <input
              type="range"
              min={0}
              max={1}
              step={0.01}
              value={quality}
              disabled={busy}
              onChange={(event) => setQuality(event.target.valueAsNumber)}
            />
          </label>
          <button
            className="button"
            type="button"
            disabled={busy}
            onClick={() => void apply(() => editLayerHeightProfile({ op: "adaptive", quality }))}
          >
            Adaptive
          </button>
          <div className="field layer-height-radius">
            <label htmlFor={sliderId}>Radius</label>
            {editingSlider ? (
              <input
                id={sliderId}
                type="number"
                min={MIN_RADIUS}
                max={MAX_RADIUS}
                step={1}
                defaultValue={radius}
                ref={focusSliderInput}
                onBlur={(event) => {
                  commitRadius(event.currentTarget.valueAsNumber);
                  setEditingSlider(false);
                }}
                onKeyDown={(event) => {
                  if (event.key === "Enter") event.currentTarget.blur();
                }}
              />
            ) : (
              <input
                id={sliderId}
                type="range"
                min={MIN_RADIUS}
                max={MAX_RADIUS}
                step={1}
                value={radius}
                disabled={busy}
                onChange={(event) => commitRadius(event.currentTarget.valueAsNumber)}
                onPointerDown={(event) => {
                  if (event.button === 0 && event.ctrlKey) {
                    event.preventDefault();
                    setEditingSlider(true);
                  }
                }}
              />
            )}
            <input
              type="number"
              aria-label="Radius value"
              min={MIN_RADIUS}
              max={MAX_RADIUS}
              step={1}
              value={radiusText ?? radius}
              disabled={busy}
              onChange={(event) => setRadiusText(event.currentTarget.value)}
              onBlur={() => setRadiusText(undefined)}
              onKeyDown={(event) => {
                if (event.key === "Enter") event.currentTarget.blur();
              }}
            />
          </div>
          <label className="check">
            <input
              type="checkbox"
              checked={keepMin}
              disabled={busy}
              onChange={(event) => setSmoothing({ radius, keepMin: event.currentTarget.checked })}
            />
            <span>Keep min</span>
          </label>
          <button
            className="button"
            type="button"
            disabled={busy}
            onClick={() => void apply(() => editLayerHeightProfile({ op: "smooth", radius, keepMin }))}
          >
            Smooth
          </button>
          <LayerHeightBrush revision={revision} disabled={busy} onResetChange={setReset} width={brushWidth} />
          {error && <span role="alert">{error}</span>}
        </div>
      </div>
      <footer className="dialog-footer">
        <button
          className="button"
          type="button"
          disabled={busy || !reset}
          onClick={() => reset && void apply(reset.run)}
        >
          Reset
        </button>
      </footer>
    </div>
  );
}
