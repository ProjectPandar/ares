export function QuestionBox({
  message,
  busy,
  noLabel = "No",
  onNo,
  onYes,
}: {
  message: string;
  busy: boolean;
  noLabel?: string;
  onNo: () => void;
  onYes: () => void;
}) {
  return (
    <div role="alertdialog" aria-label="Create filament question" className="field question-box">
      <p className="question-text">{message}</p>
      <button type="button" className="button" disabled={busy} onClick={onNo}>
        {noLabel}
      </button>
      <button type="button" className="button primary" disabled={busy} onClick={onYes}>
        Yes
      </button>
    </div>
  );
}
