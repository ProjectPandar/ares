import { useEffect, useRef } from "react";
import type { OptionMap } from "@ares-slicer/wasm";
import type { MixedDependencyIssue } from "../state/publishDialogEntries";
import { slotColour } from "../state/publishDialogData";
import "./publishDialogMixed.css";

export function PublishWarningDialog({
  values,
  issues,
  onCancel,
  onPublish,
}: {
  values: OptionMap;
  issues: readonly MixedDependencyIssue[];
  onCancel: () => void;
  onPublish: () => void;
}) {
  const cancel = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    cancel.current?.focus();
  }, []);
  const chip = (slot: number, mixed: boolean) => {
    const name = mixed ? `Filament ${slot + 1} (mixed)` : `Filament ${slot + 1}`;
    return (
      <span
        className="publish-warning-chip"
        title={name}
        aria-label={name}
        style={{ background: slotColour(values, slot) }}
      >
        {slot + 1}
      </span>
    );
  };
  return (
    <div className="publish-warning-backdrop">
      <div className="dialog publish-warning-dialog" role="dialog" aria-modal="true" aria-label="Warning">
        <p>Some mixed filaments rely on filaments that will not be published:</p>
        <div className="publish-warning-issues">
          {issues.map((issue) => (
            <div
              key={`${issue.mixedSlot}-${issue.componentSlot}`}
              className="publish-warning-issue"
              aria-label={`Filament ${issue.mixedSlot + 1} (mixed) needs Filament ${issue.componentSlot + 1}, ${
                issue.reason === "disabled" ? "which is not enabled." : "whose material will not be published."
              }`}
            >
              {chip(issue.mixedSlot, true)}
              <span> needs </span>
              {chip(issue.componentSlot, false)}
              <span>
                {issue.reason === "disabled" ? ", which is not enabled." : ", whose material will not be published."}
              </span>
            </div>
          ))}
        </div>
        <p className="publish-warning-hint">
          To publish a mixed filament, enable every filament it uses and choose Full Publish or check its Type
          requirement.
        </p>
        <div className="publish-warning-actions">
          <button ref={cancel} type="button" className="button primary" onClick={onCancel}>
            Cancel
          </button>
          <button type="button" className="button" onClick={onPublish}>
            Publish anyway
          </button>
        </div>
      </div>
    </div>
  );
}
