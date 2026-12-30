export function QuestionBox({
  message,
  busy,
  onNo,
  onYes,
}: {
  message: string;
  busy: boolean;
  onNo: () => void;
  onYes: () => void;
}) {
  return (
    <div role="alertdialog" aria-label="Create filament question" className="field question-box">
      <p className="question-text">{message}</p>
      <button type="button" className="button" disabled={busy} onClick={onNo}>
        No
      </button>
      <button type="button" className="button primary" disabled={busy} onClick={onYes}>
        Yes
      </button>
    </div>
  );
}
