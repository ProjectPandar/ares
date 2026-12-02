import { type RefObject, useState } from "react";
import { type LayerHeightReset, editLayerHeightProfile } from "../state/layerHeight";
import { LayerHeightBrush } from "./LayerHeightBrush";

export function LayerHeightPopup({ onClose, brushWidth }: { onClose: () => void; brushWidth: RefObject<number> }) {
  const [quality, setQuality] = useState(0.5);
  const [radius, setRadius] = useState(5);
  const [keepMin, setKeepMin] = useState(false);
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
          <label className="field">
            <span>Radius</span>
            <input
              type="range"
              min={1}
              max={10}
              step={1}
              value={radius}
              disabled={busy}
              onChange={(event) => setRadius(event.target.valueAsNumber)}
            />
          </label>
          <label className="check">
            <input
              type="checkbox"
              checked={keepMin}
              disabled={busy}
              onChange={(event) => setKeepMin(event.target.checked)}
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
