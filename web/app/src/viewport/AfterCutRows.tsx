import { CUT_SHORTCUTS } from "./CutShortcuts";
import { ShortcutHelp } from "./ShortcutHelp";

function SideControls({
  side,
  keep,
  place,
  flip,
  disabled,
  lockKeep,
  busy,
  onKeep,
  onPlace,
  onFlip,
}: {
  side: "upper" | "lower";
  keep: boolean;
  place: boolean;
  flip: boolean;
  disabled: boolean;
  lockKeep?: boolean;
  busy: boolean;
  onKeep: (value: boolean) => void;
  onPlace: (value: boolean) => void;
  onFlip: (value: boolean) => void;
}) {
  const label = side === "upper" ? "Upper part" : "Lower part";
  const controlsDisabled = busy || disabled;
  const keepDisabled = controlsDisabled || lockKeep;
  return (
    <div className="cut-part-row">
      <span className="cut-part-label">
        <span className={`cut-part-marker ${side}`} aria-hidden="true" />
        {label}
      </span>
      <label>
        <input
          type="checkbox"
          aria-label={`Keep ${side} part`}
          checked={keep}
          disabled={keepDisabled}
          onChange={(event) => onKeep(event.target.checked)}
        />
        Keep
      </label>
      <label>
        <input
          type="checkbox"
          aria-label={`Place on cut ${side} part`}
          checked={place}
          disabled={controlsDisabled || !keep}
          onChange={(event) => onPlace(event.target.checked)}
        />
        Place on cut
      </label>
      <label>
        <input
          type="checkbox"
          aria-label={`Flip ${side} part`}
          checked={flip}
          disabled={controlsDisabled || !keep}
          onChange={(event) => onFlip(event.target.checked)}
        />
        Flip
      </label>
    </div>
  );
}

export interface SideChoice {
  keep: boolean;
  place: boolean;
  flip: boolean;
  onKeep: (value: boolean) => void;
  onPlace: (value: boolean) => void;
  onFlip: (value: boolean) => void;
}

function ActionRow({
  busy,
  grooveMode,
  resetDisabled,
  canPerform,
  selectionOneObject,
  onReset,
  onPerform,
  onClose,
}: {
  busy: boolean;
  grooveMode: boolean;
  resetDisabled: boolean;
  canPerform: boolean;
  selectionOneObject: boolean;
  onReset: () => void;
  onPerform: () => void;
  onClose: () => void;
}) {
  return (
    <>
      <hr className="cut-separator" />
      <div className="cut-actions">
        <div className="cut-actions-left">
          <ShortcutHelp shortcuts={CUT_SHORTCUTS} />
          {!grooveMode && (
            <button
              type="button"
              className="button"
              disabled={resetDisabled}
              title="Reset the cutting plane, remove connectors, and clear part assignments."
              onClick={onReset}
            >
              Reset
            </button>
          )}
        </div>
        <div className="cut-actions-right">
          <button
            type="button"
            className="button primary"
            disabled={!canPerform || selectionOneObject}
            onClick={onPerform}
          >
            Perform cut
          </button>
          <button type="button" className="button" disabled={busy} onClick={onClose}>
            Cancel
          </button>
        </div>
      </div>
    </>
  );
}

export interface AfterCutRowsProps {
  busy: boolean;
  grooveMode: boolean;
  hasConnectors: boolean;
  selectionValid: boolean;
  selectionOneObject: boolean;
  keepAsParts: boolean;
  resetDisabled: boolean;
  canPerform: boolean;
  lockKeep: boolean;
  sideDisabled: boolean;
  upper: SideChoice;
  lower: SideChoice;
  onToggleParts: (checked: boolean) => void;
  onReset: () => void;
  onPerform: () => void;
  onClose: () => void;
}

export function AfterCutRows({
  busy,
  grooveMode,
  hasConnectors,
  selectionValid,
  selectionOneObject,
  keepAsParts,
  resetDisabled,
  canPerform,
  lockKeep,
  sideDisabled,
  upper,
  lower,
  onToggleParts,
  onReset,
  onPerform,
  onClose,
}: AfterCutRowsProps) {
  return (
    <>
      <div className="cut-section-title cut-after-title">After cut:</div>
      <SideControls
        side="upper"
        keep={upper.keep}
        place={upper.place}
        flip={upper.flip}
        disabled={sideDisabled}
        lockKeep={lockKeep}
        busy={busy}
        onKeep={upper.onKeep}
        onPlace={upper.onPlace}
        onFlip={upper.onFlip}
      />
      <SideControls
        side="lower"
        keep={lower.keep}
        place={lower.place}
        flip={lower.flip}
        disabled={sideDisabled}
        lockKeep={lockKeep}
        busy={busy}
        onKeep={lower.onKeep}
        onPlace={lower.onPlace}
        onFlip={lower.onFlip}
      />
      <label className="cut-parts-toggle">
        <input
          type="checkbox"
          aria-label="Cut to parts"
          checked={keepAsParts}
          disabled={busy || hasConnectors || selectionValid || grooveMode}
          onChange={(event) => onToggleParts(event.target.checked)}
        />
        Cut to parts
      </label>
      <ActionRow
        busy={busy}
        grooveMode={grooveMode}
        resetDisabled={resetDisabled}
        canPerform={canPerform}
        selectionOneObject={selectionOneObject}
        onReset={onReset}
        onPerform={onPerform}
        onClose={onClose}
      />
    </>
  );
}
