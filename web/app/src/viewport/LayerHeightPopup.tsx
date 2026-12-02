import { type Dispatch, type RefObject, type SetStateAction, useId, useState } from "react";
import { type LayerHeightReset, editLayerHeightProfile } from "../state/layerHeight";
import { LayerHeightBrush } from "./LayerHeightBrush";

type LayerHeightSettings = { quality: number; radius: number; keepMin: boolean };
export type LayerHeightControls = [LayerHeightSettings, Dispatch<SetStateAction<LayerHeightSettings>>];
const MIN_RADIUS = 1;
const MAX_RADIUS = 10;

function focusSliderInput(input: HTMLInputElement | null) {
  input?.focus();
  input?.select();
}

export function LayerHeightPopup({
  onClose,
  brushWidth,
  controls,
}: {
  onClose: () => void;
  brushWidth: RefObject<number>;
  controls: LayerHeightControls;
}) {
  const [{ quality, radius, keepMin }, setControls] = controls;
  const qualitySliderId = useId();
  const [qualityText, setQualityText] = useState<string>();
  const commitQuality = (value: number) => {
    if (Number.isFinite(value)) {
      setControls((current) => ({ ...current, quality: Math.min(1, Math.max(0, value)) }));
    }
  };
  const sliderId = useId();
  const [radiusText, setRadiusText] = useState<string>();
  const [editingSlider, setEditingSlider] = useState(false);
  const commitRadius = (value: number) => {
    if (Number.isFinite(value)) {
      setControls((current) => ({ ...current, radius: Math.max(MIN_RADIUS, Math.min(MAX_RADIUS, Math.trunc(value))) }));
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
          <div className="field layer-height-value">
            <label htmlFor={qualitySliderId}>Quality / Speed</label>
            <input
              id={qualitySliderId}
              type="range"
              min={0}
              max={1}
              step={0.01}
              value={quality}
              disabled={busy}
              onChange={(event) => commitQuality(event.currentTarget.valueAsNumber)}
            />
            <input
              type="number"
              aria-label="Quality / Speed value"
              min={0}
              max={1}
              step={0.01}
              value={qualityText ?? quality.toFixed(2)}
              disabled={busy}
              onChange={(event) => setQualityText(event.currentTarget.value)}
              onBlur={(event) => {
                commitQuality(event.currentTarget.valueAsNumber);
                setQualityText(undefined);
              }}
              onKeyDown={(event) => {
                if (event.key === "Enter") event.currentTarget.blur();
              }}
            />
          </div>
          <button
            className="button"
            type="button"
            disabled={busy}
            onClick={() => void apply(() => editLayerHeightProfile({ op: "adaptive", quality }))}
          >
            Adaptive
          </button>
          <div className="field layer-height-value">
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
              onChange={(event) => {
                const checked = event.currentTarget.checked;
                setControls((current) => ({ ...current, keepMin: checked }));
              }}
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
