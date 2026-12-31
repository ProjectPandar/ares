import { useApp } from "../state/store";
import {
  applyMeshBoolean,
  clearMeshBooleanSource,
  clearMeshBooleanTool,
  selectMeshBooleanSource,
  selectMeshBooleanTool,
  setMeshBooleanDeleteInput,
  setMeshBooleanOperation,
  useMeshBoolean,
  type MeshBooleanOperation,
} from "./meshBoolean/state";
import "./meshBooleanPanel.css";

const TABS: [MeshBooleanOperation, string][] = [
  ["union", "Union"],
  ["difference", "Difference"],
  ["intersection", "Intersection"],
];

/** `GLGizmoMeshBoolean::on_render_input_window` (`GLGizmoMeshBoolean.cpp:231-440`). */
export function MeshBooleanPanel({ onClose }: { onClose: () => void }) {
  const state = useMeshBoolean();
  const scene = useApp((store) => store.scene);
  const blocked = useApp(
    (store) => store.arranging || store.orienting || store.loadingFile || store.slice.status === "slicing",
  );
  const object = scene?.objects.find(({ id }) => id === state.objectId);
  const name = (volume: number | null) =>
    volume === null ? "" : (object?.volumes.find(({ id }) => id === volume)?.name ?? "");
  const difference = state.operation === "difference";
  const intersection = state.operation === "intersection";
  const deleteInput = difference ? state.deleteDifference : state.deleteIntersection;
  const enabled = state.source !== null && state.tool !== null && !state.running && !blocked;
  return (
    <section className="popup mesh-boolean-panel" aria-label="Mesh Boolean">
      <header className="dialog-header">
        <div className="dialog-heading">
          <h1>Mesh Boolean</h1>
        </div>
      </header>
      <div className="dialog-body">
        <div className="mesh-boolean-tabs" role="tablist" aria-label="Operation">
          {TABS.map(([operation, label]) => (
            <button
              key={operation}
              type="button"
              role="tab"
              aria-selected={state.operation === operation}
              className={state.operation === operation ? "selected" : ""}
              disabled={state.running}
              onClick={() => setMeshBooleanOperation(operation)}
            >
              {label}
            </button>
          ))}
        </div>
        <div className="mesh-boolean-row">
          <span>{difference ? "Subtract from" : "Part 1"}</span>
          <button
            type="button"
            className={state.selecting === "source" ? "mesh-boolean-select selected" : "mesh-boolean-select"}
            disabled={state.running}
            onClick={selectMeshBooleanSource}
          >
            {state.source !== null ? "1 selected" : "Select"}
          </button>
          {state.source !== null && (
            <>
              <span className="mesh-boolean-name">{name(state.source)}</span>
              <button
                type="button"
                className="mesh-boolean-clear"
                aria-label="Clear part 1"
                disabled={state.running}
                onClick={clearMeshBooleanSource}
              >
                ×
              </button>
            </>
          )}
        </div>
        <div className="mesh-boolean-row">
          <span>{difference ? "Subtract with" : "Part 2"}</span>
          <button
            type="button"
            className={state.selecting === "tool" ? "mesh-boolean-select selected" : "mesh-boolean-select"}
            disabled={state.running}
            onClick={selectMeshBooleanTool}
          >
            {state.tool !== null ? "1 selected" : "Select"}
          </button>
          {state.tool !== null && (
            <>
              <span className="mesh-boolean-name">{name(state.tool)}</span>
              <button
                type="button"
                className="mesh-boolean-clear"
                aria-label="Clear part 2"
                disabled={state.running}
                onClick={clearMeshBooleanTool}
              >
                ×
              </button>
            </>
          )}
        </div>
        {state.operation !== "union" && (
          <label className="mesh-boolean-check">
            <input
              type="checkbox"
              checked={deleteInput}
              disabled={state.running}
              onChange={(event) =>
                setMeshBooleanDeleteInput(intersection ? "intersection" : "difference", event.target.checked)
              }
            />
            Delete input
          </label>
        )}
        <button
          type="button"
          className="button mesh-boolean-operate"
          disabled={!enabled}
          aria-busy={state.running}
          onClick={() => void applyMeshBoolean()}
        >
          {state.operation === "union" ? "Union" : difference ? "Difference" : "Intersection"}
        </button>
        <div className="mesh-boolean-actions">
          <button type="button" className="button" disabled={state.running} onClick={onClose}>
            Done
          </button>
        </div>
      </div>
    </section>
  );
}
