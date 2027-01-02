import { modeLabel } from "./rules";

export function ModePrompt({
  title,
  requiredMode,
  currentMode,
  onConfirm,
  onCancel,
}: {
  title: string;
  requiredMode: "advanced" | "expert";
  currentMode: string;
  onConfirm: () => void;
  onCancel: () => void;
}) {
  return (
    <div className="sd-mode-backdrop">
      <div className="sd-mode-dialog" role="alertdialog" aria-modal="true" aria-label="Switch settings mode">
        <p>{`"${title}" is a ${modeLabel(requiredMode)} setting. Switch from ${modeLabel(currentMode)} mode to ${modeLabel(requiredMode)} mode to edit it?`}</p>
        <div className="sd-mode-actions">
          <button type="button" onClick={onCancel}>
            Cancel
          </button>
          <button type="button" className="primary" autoFocus onClick={onConfirm}>
            OK
          </button>
        </div>
      </div>
    </div>
  );
}
