import { useState } from "react";
import type {
  DecomposeComponentState,
  DecomposeDialogState,
  DecomposeMode,
  DecomposeModeState,
} from "@ares-slicer/wasm";
import { DialogHeader } from "./DialogHeader";

function Components({ components }: { components: readonly DecomposeComponentState[] }) {
  return (
    <div className="ti-decompose-components">
      {components.map((component, index) => (
        <span className="ti-decompose-component" key={`${component.colorHex}-${component.ratio}-${index}`}>
          {index > 0 && <span className="ti-decompose-plus">+</span>}
          <span className="ti-decompose-component-item">
            <span className="ti-decompose-swatch" style={{ background: component.colorHex }} />
            <span>{component.ratio}%</span>
          </span>
        </span>
      ))}
    </div>
  );
}

function ModeCard({
  mode,
  title,
  selected,
  onSelect,
}: {
  mode: DecomposeModeState;
  title: string;
  selected: boolean;
  onSelect: () => void;
}) {
  return (
    <label className={`ti-decompose-card ${selected ? "selected" : ""}`}>
      <span className="ti-decompose-card-head">
        <span>{title}</span>
        <input type="checkbox" aria-label={title} checked={selected} onChange={onSelect} />
      </span>
      <span className="ti-decompose-card-divider" />
      <Components components={mode.components} />
    </label>
  );
}

export function TextureImportDecompose({
  data,
  onPreferred,
  onCancel,
  onConfirm,
}: {
  data: DecomposeDialogState;
  onPreferred: (type: string) => void;
  onCancel: () => void;
  onConfirm: (mode: DecomposeMode) => void;
}) {
  const [selected, setSelected] = useState<DecomposeMode>(data.initialMode);
  const find = (mode: DecomposeMode) => data.modes.find((entry) => entry.mode === mode);
  const selectedVisible = find(selected)?.visible;
  const effective = (selectedVisible ? find(selected) : undefined) ?? find(data.initialMode) ?? data.modes[0];
  const modeCard = (mode: DecomposeMode, title: string) => {
    const entry = find(mode);
    if (!entry || !entry.visible) return null;
    return (
      <ModeCard mode={entry} title={title} selected={effective.mode === mode} onSelect={() => setSelected(mode)} />
    );
  };
  const hasArbitrary = find("materialList")?.visible ?? false;
  const hasStandard = (find("cmyw")?.visible ?? false) || (find("rybw")?.visible ?? false);
  const optionIndex = Math.max(
    0,
    data.options.findIndex((option) => option.filamentType === data.preferredType),
  );
  const projectOptions = data.options
    .map((option, index) => ({ option, index }))
    .filter(({ option }) => option.group === "project");
  const standardOptions = data.options
    .map((option, index) => ({ option, index }))
    .filter(({ option }) => option.group === "standard");
  return (
    <div className="ti-decompose-overlay" role="dialog" aria-modal="true" aria-labelledby="ti-decompose-title">
      <div className="ti-decompose-dialog">
        <DialogHeader id="ti-decompose-title" title="Decompose Color" close={onCancel} />
        <div className="dialog-body ti-decompose-body">
          <select
            className="ti-decompose-type"
            aria-label="Material type"
            value={optionIndex}
            onChange={(event) => onPreferred(data.options[Number(event.target.value)].filamentType)}
          >
            <optgroup label="Project Filament List">
              {projectOptions.map(({ option, index }) => (
                <option key={index} value={index}>
                  {option.label}
                </option>
              ))}
            </optgroup>
            <optgroup label="Standard Mode Recommendations">
              {standardOptions.map(({ option, index }) => (
                <option key={index} value={index}>
                  {option.label}
                </option>
              ))}
            </optgroup>
          </select>
          <div className="ti-decompose-target">
            <h2>Target Color</h2>
            <span className="ti-decompose-swatch" style={{ background: data.targetColorHex }} />
            <span>{`RGB: ${data.targetRgb[0]}, ${data.targetRgb[1]}, ${data.targetRgb[2]}`}</span>
            <span className="ti-decompose-arrow" aria-hidden="true">
              →
            </span>
            <span className="ti-decompose-swatch" style={{ background: effective.matchedColorHex }} />
            <span className="ti-decompose-matched">{`RGB: ${effective.matchedRgb[0]}, ${effective.matchedRgb[1]}, ${effective.matchedRgb[2]}`}</span>
          </div>
          <div className="ti-decompose-divider" />
          <h2>Select Color Decomposition</h2>
          <div className="ti-decompose-modes">
            {hasArbitrary && (
              <section>
                <h3>Arbitrary Mode</h3>
                {modeCard("materialList", "Material List")}
              </section>
            )}
            {hasStandard && (
              <section>
                <h3>Standard Mode</h3>
                <div className="ti-decompose-standard">
                  {modeCard("cmyw", "CMYW")}
                  {modeCard("rybw", "RYBW")}
                </div>
              </section>
            )}
          </div>
          {data.noCardsHint && (
            <p className="ti-decompose-hint">
              At least two filaments of the same material type are required for decomposition
            </p>
          )}
          {effective.warning && (
            <p className="ti-decompose-warning" role="alert">
              {effective.warning}
            </p>
          )}
        </div>
        <div className="dialog-footer">
          <button type="button" className="button" onClick={onCancel}>
            Cancel
          </button>
          <button
            type="button"
            className="button primary"
            disabled={!effective.visible || !effective.ok}
            onClick={() => onConfirm(effective.mode)}
          >
            OK
          </button>
        </div>
      </div>
    </div>
  );
}
