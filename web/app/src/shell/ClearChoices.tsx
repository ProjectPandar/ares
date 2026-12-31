import { clearSavePresetChoice, clearSaveProjectChoice } from "../state/persistence";

/** The "Clear my choice on..." rows of the Control page (Preferences.cpp:1975-1990). */
export function ClearChoices() {
  return (
    <section className="preferences-group">
      <h2>Clear my choice on...</h2>
      <div className="field">
        <span>Unsaved projects</span>
        <button
          type="button"
          className="button"
          aria-label="Clear my choice on the unsaved projects."
          onClick={clearSaveProjectChoice}
        >
          Clear
        </button>
      </div>
      <div className="field">
        <span>Unsaved presets</span>
        <button
          type="button"
          className="button"
          aria-label="Clear my choice on the unsaved presets."
          onClick={clearSavePresetChoice}
        >
          Clear
        </button>
      </div>
    </section>
  );
}
