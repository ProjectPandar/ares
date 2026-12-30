import { useEffect, useId } from "react";
import {
  applySimplify,
  closeSimplify,
  DETAIL_LABELS,
  openSimplify,
  setSimplifyDetail,
  setSimplifyMode,
  setSimplifyRatio,
  setSimplifyWireframe,
} from "../state/simplify";
import { useApp } from "../state/store";

/** `GLGizmoSimplify::on_render_input_window`: mode, detail/ratio, preview count, wireframe, Apply/Cancel. */
export function SimplifyPanel() {
  const tool = useApp((state) => state.simplify);
  const selected = useApp((state) => state.selectedObject);
  const titleId = useId();
  useEffect(() => {
    if (!tool) return;
    const state = useApp.getState();
    if (state.simplify !== tool) return;
    if (state.selectedObject === null) {
      closeSimplify();
      return;
    }
    if (state.selectedObject !== tool.objectId) {
      const target = state.scene?.objects.find(({ id }) => id === state.selectedObject);
      if (target?.volumes.length === 1) openSimplify(target.id, target.volumes[0].id);
      else closeSimplify();
    }
    // Only selection changes switch or close the open tool.
    // oxlint-disable-next-line react/exhaustive-deps
  }, [selected]);
  if (!tool) return null;
  const shownCount = tool.useCount ? tool.wantedCount : (tool.resultCount ?? tool.origCount);
  const canApply = !tool.running && tool.preview !== null;
  return (
    <section className="popup simplify-panel" aria-labelledby={titleId}>
      <header className="dialog-header">
        <div className="dialog-heading">
          <h1 id={titleId}>Simplify</h1>
        </div>
      </header>
      <div className="dialog-body">
        <div className="simplify-row">
          <span>Mesh name:</span>
          <span className="simplify-name">{tool.volumeName}</span>
        </div>
        <div className="simplify-row">
          <span>Triangles:</span>
          <span data-testid="simplify-count">{shownCount}</span>
        </div>
        <hr />
        <div className="simplify-row">
          <label>
            <input
              type="radio"
              name="simplify-mode"
              aria-label="Detail level"
              checked={!tool.useCount}
              onChange={() => setSimplifyMode(false)}
            />
            Detail level
          </label>
          <select
            aria-label="Detail level"
            value={String(tool.detail)}
            disabled={tool.useCount}
            onChange={(event) => setSimplifyDetail(Number(event.target.value))}
          >
            {DETAIL_LABELS.map((label, index) => (
              <option key={label} value={String(index)}>
                {label}
              </option>
            ))}
          </select>
        </div>
        <div className="simplify-row">
          <label>
            <input
              type="radio"
              name="simplify-mode"
              aria-label="Decimate ratio"
              checked={tool.useCount}
              onChange={() => setSimplifyMode(true)}
            />
            Decimate ratio
          </label>
          <input
            type="range"
            aria-label="Decimate ratio"
            min="0"
            max="100"
            step="0.05"
            value={tool.ratio}
            disabled={!tool.useCount}
            onChange={(event) => setSimplifyRatio(Number(event.target.value))}
          />
          <input
            type="number"
            aria-label="Decimate ratio value"
            min="0"
            max="100"
            step="0.05"
            value={Number(tool.ratio.toFixed(2))}
            disabled={!tool.useCount}
            onChange={(event) => setSimplifyRatio(Number(event.target.value))}
          />
        </div>
        <div className="simplify-count-line">{shownCount === 1 ? "1 triangle" : `${shownCount} triangles`}</div>
        <label className="simplify-wireframe">
          <input
            type="checkbox"
            checked={tool.showWireframe}
            onChange={(event) => setSimplifyWireframe(event.target.checked)}
          />
          Show wireframe
        </label>
        <div className="simplify-running" data-testid="simplify-running" data-running={String(tool.running)}>
          {tool.running ? (
            <>
              <progress max="100" value={tool.progress} />
              <span>{tool.progress}%</span>
            </>
          ) : null}
        </div>
        {tool.error && <p role="alert">{tool.error}</p>}
        <div className="simplify-actions">
          <button
            type="button"
            className="button primary"
            disabled={!canApply}
            title={tool.running ? "Unable to apply when processing preview" : undefined}
            onClick={() => void applySimplify()}
          >
            Apply
          </button>
          <button type="button" className="button" onClick={closeSimplify}>
            Cancel
          </button>
        </div>
      </div>
    </section>
  );
}
