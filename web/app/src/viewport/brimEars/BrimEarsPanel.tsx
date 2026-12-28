import {
  deleteAllBrimEars,
  deleteSelectedBrimEars,
  editBrimEarSelectedRadius,
  finishBrimEarRadiusStep,
  setBrimEarDetectionRadius,
  setBrimEarMaxAngle,
  setBrimEarNewRadius,
  setBrimEarsBrimTypePainted,
  useBrimEars,
} from "./state";
import "./brimEars.css";

/**
 * `GLGizmoBrimEars::on_render_input_window` (`GLGizmoBrimEars.cpp:704-834`): the radius,
 * max-angle and detection-radius sliders, Remove, the warning link and Done. Auto-generate is
 * added by the automatic-generation slice.
 */
export function BrimEarsPanel({ onDone }: { onDone: () => void }) {
  const view = useBrimEars((state) => state.view);
  if (!view) return null;
  const radius = view.newPointHeadRadius;
  const invalid = view.invalidCount;
  const warning = `${invalid} invalid brim ear${invalid === 1 ? "" : "s"}`;
  const detectionMax = Math.max(0, view.detectionRadiusMax);
  return (
    <section className="popup brim-ears-panel" aria-label="Brim Ears">
      <header className="dialog-header">
        <div className="dialog-heading">
          <h1>Brim Ears</h1>
        </div>
      </header>
      <div className="dialog-body">
        <div className="brim-ears-field">
          <label htmlFor="brim-ear-radius">Brim ear radius</label>
          <input
            id="brim-ear-radius"
            type="range"
            min={0.1}
            max={100}
            step={0.1}
            value={radius}
            onInput={(event) => void editBrimEarSelectedRadius(Number(event.currentTarget.value))}
            onPointerUp={finishBrimEarRadiusStep}
            onKeyUp={finishBrimEarRadiusStep}
          />
          <input
            aria-label="Brim ear radius value"
            className="brim-ears-number"
            type="number"
            min={0.1}
            max={100}
            step={0.05}
            value={Number(radius.toFixed(2))}
            onChange={(event) => {
              const value = Number(event.target.value);
              if (Number.isFinite(value) && value >= 0.1 && value <= 100) void setBrimEarNewRadius(value);
            }}
          />
        </div>
        <div className="brim-ears-field">
          <label htmlFor="brim-ear-max-angle">Max angle</label>
          <input
            id="brim-ear-max-angle"
            type="range"
            min={0}
            max={180}
            step={0.1}
            value={view.maxAngle}
            onInput={(event) => void setBrimEarMaxAngle(Number(event.currentTarget.value))}
          />
          <span className="brim-ears-value">{view.maxAngle.toFixed(1)}</span>
        </div>
        <div className="brim-ears-field">
          <label htmlFor="brim-ear-detection-radius">Detection radius</label>
          <input
            id="brim-ear-detection-radius"
            type="range"
            min={0}
            max={detectionMax}
            step={0.1}
            value={Math.min(view.detectionRadius, detectionMax)}
            onInput={(event) => void setBrimEarDetectionRadius(Number(event.currentTarget.value))}
          />
          <span className="brim-ears-value">{view.detectionRadius.toFixed(1)}</span>
        </div>
        <div className="brim-ears-row">
          <span>Create</span>
          <button
            type="button"
            className="button"
            title="Generate brim ears using Max angle and Detection radius"
            disabled
          >
            Auto-generate
          </button>
        </div>
        <div className="brim-ears-row">
          <span>Remove</span>
          <button
            type="button"
            className="button"
            disabled={view.selectionEmpty}
            onClick={() => void deleteSelectedBrimEars()}
          >
            Selected
          </button>
          <button
            type="button"
            className="button"
            disabled={view.entries.length === 0}
            onClick={() => void deleteAllBrimEars()}
          >
            All
          </button>
        </div>
        <div className="brim-ears-shortcuts" aria-label="Shortcuts">
          <span>Left mouse button: Add or Select</span>
          <span>Right mouse button: Remove</span>
          <span>Ctrl+Mouse wheel: Brim ear radius</span>
        </div>
        <div className="brim-ears-actions">
          <button type="button" className="button" onClick={onDone}>
            Done
          </button>
        </div>
        {(view.brimNotPainted || invalid > 0) && (
          <div className="brim-ears-warnings" role="alert">
            {view.brimNotPainted && (
              <>
                <p>Warning: The brim type is not set to "painted", the brim ears will not take effect!</p>
                <button type="button" className="brim-ears-link" onClick={() => void setBrimEarsBrimTypePainted()}>
                  Set the brim type of this object to "painted"
                </button>
              </>
            )}
            {invalid > 0 && <p>{`Warning: ${warning}`}</p>}
          </div>
        )}
      </div>
    </section>
  );
}
