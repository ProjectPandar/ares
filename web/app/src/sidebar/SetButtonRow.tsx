/** An option edited in its own window (`create_line_with_widget` with the button "Set …"). */
export function SetButtonRow({
  option,
  label,
  tooltip,
  edited,
  onReset,
  onOpen,
}: {
  option: string;
  label: string;
  tooltip?: string;
  edited: boolean;
  onReset?: () => void;
  onOpen?: () => void;
}) {
  return (
    <div className={`option-row${edited ? " edited" : ""}`} data-testid={`option-${option}`}>
      <span className="option-label" title={tooltip}>
        {label}
      </span>
      {edited && onReset && (
        <button
          className="option-reset"
          type="button"
          title="Revert to original value"
          aria-label={`Revert ${option}`}
          onClick={onReset}
        >
          ↺
        </button>
      )}
      <span className="option-value">
        <button type="button" className="button" data-option={option} disabled={!onOpen} onClick={onOpen}>
          Set …
        </button>
      </span>
    </div>
  );
}
