import type { CutConnectorType } from "@ares-slicer/wasm";
import { useEffect, useRef } from "react";
import { ConnectorChoiceRows, ConnectorSizeRows, ConnectorSnapRows } from "./ConnectorFields";
import { CONNECTOR_SHORTCUTS } from "./CutShortcuts";
import { ShortcutHelp } from "./ShortcutHelp";
import { applySettings, ResetArrow, selectedSettings } from "./connectorSettings";
import { useCutPlane, type ConnectorSettings } from "../state/cutPlane";

/** `GLGizmoCut3D::render_connectors_input_window` (`GLGizmoCut.cpp:2451-2554`). */
export function ConnectorPanel() {
  const plane = useCutPlane(({ state: value }) => value);
  const connectors = useCutPlane(({ connectors: value }) => value);
  const selected = useCutPlane(({ selected: value }) => value);
  const settings = useCutPlane(({ settings: value }) => value);
  const setSettings = useCutPlane(({ setSettings: action }) => action);
  const updateSelected = useCutPlane(({ updateSelected: action }) => action);
  const connectorClear = useCutPlane(({ connectorClear: action }) => action);
  const cancelConnectors = useCutPlane(({ cancelConnectors: action }) => action);
  const setEditing = useCutPlane(({ setEditing: action }) => action);
  const flip = useCutPlane(({ flip: action }) => action);
  const error = useCutPlane(({ error: value }) => value);
  const rotating = useRef(false);

  useEffect(() => {
    if (selected.some(Boolean)) setSettings(selectedSettings(connectors, selected));
  }, [connectors, selected, setSettings]);

  if (!plane) return null;
  const meanSize =
    (plane.boundsMax[0] -
      plane.boundsMin[0] +
      (plane.boundsMax[1] - plane.boundsMin[1]) +
      (plane.boundsMax[2] - plane.boundsMin[2])) /
    9;
  const depthMin = settings.type === "snap" ? (settings.size ?? meanSize) : 1;
  const apply = (patch: Partial<ConnectorSettings>, snapshot?: string) => {
    setSettings({ ...settings, ...patch });
    void updateSelected((connector) => applySettings(connector, patch), snapshot);
  };
  const applyRotation = (angle: number) => {
    apply({ angle }, rotating.current ? undefined : "Edited: Rotation");
    rotating.current = true;
  };
  const endRotation = () => {
    rotating.current = false;
  };
  const typeChanged = (type: CutConnectorType) => {
    const patch: Partial<ConnectorSettings> = { type };
    if (type === "dowel") patch.style = "prism";
    if (type === "snap") patch.shape = "circle";
    apply(patch);
  };
  return (
    <>
      <div className="cut-connector-heading">
        <span className="cut-group-heading">Connectors</span>
        <ResetArrow
          label="Remove connectors"
          ariaLabel="Remove connectors"
          disabled={connectors.length === 0}
          onClick={() => void connectorClear()}
        />
        <button type="button" className="button" disabled={connectors.length === 0} onClick={() => void flip()}>
          Flip cut plane
        </button>
      </div>
      {error && (
        <p className="cut-error" role="alert">
          {error}
        </p>
      )}
      <ConnectorChoiceRows settings={settings} apply={apply} typeChanged={typeChanged} />
      <ConnectorSizeRows
        settings={settings}
        apply={apply}
        applyRotation={applyRotation}
        endRotation={endRotation}
        meanSize={meanSize}
        depthMin={depthMin}
      />
      {settings.type === "snap" && <ConnectorSnapRows settings={settings} apply={apply} />}
      <hr className="cut-separator" />
      <div className="cut-actions cut-connector-actions">
        <div className="cut-actions-left">
          <ShortcutHelp shortcuts={CONNECTOR_SHORTCUTS} />
        </div>
        <div className="cut-actions-right">
          <button type="button" className="button primary" onClick={() => void setEditing(false)}>
            Confirm connectors
          </button>
          <button
            type="button"
            className="button"
            onClick={() => {
              void cancelConnectors();
              void setEditing(false);
            }}
          >
            Cancel
          </button>
        </div>
      </div>
    </>
  );
}
