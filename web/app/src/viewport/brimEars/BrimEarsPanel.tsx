import {
  autoGenerateBrimEars,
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
import { showToolError } from "../../state/toolError";
import "./brimEars.css";

/**
 * `GLGizmoBrimEars::on_render_input_window` (`GLGizmoBrimEars.cpp:704-834`): the radius,
 * max-angle and detection-radius sliders and number fields, Remove, the warning link and Done.
 */
export function BrimEarsPanel({ onDone }: { onDone: () => void }) {
  const view = useBrimEars((state) => state.view);
  if (!view) return null;
  const radius = view.newPointHeadRadius;
  const invalid = view.invalidCount;
  const warning = `${invalid} invalid brim ear${invalid === 1 ? "" : "s"}`;
  const detectionMax = Math.max(0, view.detectionRadiusMax);
  const detectionSliderMax = Math.trunc(detectionMax);
  const run = (work: Promise<unknown>) => void work.catch(showToolError);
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
            onInput={(event) => run(editBrimEarSelectedRadius(Number(event.currentTarget.value)))}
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
              if (Number.isFinite(value) && value >= 0.1 && value <= 100) run(setBrimEarNewRadius(value));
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
            onInput={(event) => run(setBrimEarMaxAngle(Number(event.currentTarget.value)))}
          />
          <input
            aria-label="Max angle value"
            className="brim-ears-number"
            type="number"
            min={0}
            max={180}
            step={0.05}
            value={Number(view.maxAngle.toFixed(2))}
            onChange={(event) => {
              const value = Number(event.target.value);
              if (Number.isFinite(value) && value >= 0 && value <= 180) run(setBrimEarMaxAngle(value));
            }}
          />
        </div>
        <div className="brim-ears-field">
          <label htmlFor="brim-ear-detection-radius">Detection radius</label>
          <input
            id="brim-ear-detection-radius"
            type="range"
            min={0}
            max={detectionSliderMax}
            step={0.1}
            value={Math.min(view.detectionRadius, detectionSliderMax)}
            onInput={(event) => run(setBrimEarDetectionRadius(Number(event.currentTarget.value)))}
          />
          <input
            aria-label="Detection radius value"
            className="brim-ears-number"
            type="number"
            min={0}
            max={detectionMax}
            step={0.05}
            value={Number(view.detectionRadius.toFixed(2))}
            onChange={(event) => {
              const value = Number(event.target.value);
              if (Number.isFinite(value) && value >= 0 && value <= detectionMax) {
                run(setBrimEarDetectionRadius(value));
              }
            }}
          />
        </div>
        <div className="brim-ears-row">
          <span>Create</span>
          <button
            type="button"
            className="button"
            title="Generate brim ears using Max angle and Detection radius"
            onClick={() => run(autoGenerateBrimEars())}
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
            onClick={() => run(deleteSelectedBrimEars())}
          >
            Selected
          </button>
          <button
            type="button"
            className="button"
            disabled={view.entries.length === 0}
            onClick={() => run(deleteAllBrimEars())}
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
                <button type="button" className="brim-ears-link" onClick={() => run(setBrimEarsBrimTypePainted())}>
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
