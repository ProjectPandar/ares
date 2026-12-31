import type { PresetInfo } from "@ares-slicer/wasm";
import { developerMode, saveParent } from "./presetSaveContext";

export function SavePresetFields({
  source,
  info,
  nameLabel,
  name,
  nameDisabled,
  onName,
  message,
  existing,
  project,
  setProject,
  detach,
  setDetach,
  busy,
  radioName,
}: {
  source: string;
  info?: PresetInfo;
  nameLabel: string;
  name: string;
  nameDisabled?: boolean;
  onName: (name: string) => void;
  message?: string;
  existing: boolean;
  project: boolean;
  setProject: (project: boolean) => void;
  detach: boolean;
  setDetach: (detach: boolean) => void;
  busy: boolean;
  radioName: string;
}) {
  const destination = project;
  return (
    <>
      <label className="field">
        <span>{nameLabel}</span>
        <input value={name} disabled={nameDisabled} readOnly={!info} onChange={(event) => onName(event.target.value)} />
      </label>
      {message && <p role="alert">{message}</p>}
      <fieldset className="option-radio-group">
        <label className="option-check-target">
          <input
            type="radio"
            name={radioName}
            checked={!destination}
            disabled={!info || busy || existing}
            onChange={() => setProject(false)}
          />
          <span>User Preset</span>
        </label>
        <label className="option-check-target">
          <input
            type="radio"
            name={radioName}
            checked={destination}
            disabled={!info || busy || existing}
            onChange={() => setProject(true)}
          />
          <span>Preset Inside Project</span>
        </label>
      </fieldset>
      {info && developerMode() && (
        <div className="save-parent">
          <label className="option-check-target">
            <input
              type="checkbox"
              checked={detach}
              disabled={busy}
              onChange={(event) => setDetach(event.target.checked)}
            />
            <span>{saveParent(source, info) ? "Detach from parent" : "Save without parent"}</span>
          </label>
          <span className="save-parent-name">{saveParent(source, info) || "Unique preset"}</span>
        </div>
      )}
    </>
  );
}
