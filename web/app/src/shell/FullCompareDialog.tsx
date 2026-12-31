import { type ReactNode, useEffect, useId, useRef } from "react";
import { DialogHeader } from "./DialogHeader";

function compareTokens(text: string): string[] {
  const normalized = text.includes("\n") ? text : text.replaceAll(" ", "\n");
  return normalized.split("\n").filter((token) => token.length > 0);
}

function compareRanges(text: string, other: string) {
  const mine = new Set(compareTokens(text));
  const theirs = new Set(compareTokens(other));
  const ranges: { start: number; end: number }[] = [];
  for (const token of [...mine].filter((entry) => !theirs.has(entry)).sort()) {
    const start = text.indexOf(token);
    if (start < 0) continue;
    const end = start + token.length;
    const last = ranges[ranges.length - 1];
    if (last && start <= last.end) last.end = Math.max(last.end, end);
    else ranges.push({ start, end });
  }
  return ranges;
}

function CompareText({ text, other }: { text: string; other: string }) {
  const ranges = compareRanges(text, other);
  const parts: ReactNode[] = [];
  let cursor = 0;
  for (const range of ranges) {
    if (range.start > cursor) parts.push(text.slice(cursor, range.start));
    parts.push(
      <strong key={`${range.start}:${range.end}`} className="unsaved-compare-modified">
        {text.slice(range.start, range.end)}
      </strong>,
    );
    cursor = range.end;
  }
  if (cursor < text.length) parts.push(text.slice(cursor));
  return <pre className="unsaved-compare-text">{parts}</pre>;
}

export function FullCompareDialog({
  label,
  oldText,
  newText,
  oldHeader = "Old Value",
  newHeader = "New Value",
  onClose,
}: {
  label: string;
  oldText: string;
  newText: string;
  oldHeader?: string;
  newHeader?: string;
  onClose: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const titleId = useId();
  useEffect(() => {
    if (dialog.current && !dialog.current.open) dialog.current.showModal();
  }, []);
  return (
    <dialog
      ref={dialog}
      className="dialog unsaved-compare-dialog"
      aria-labelledby={titleId}
      onClose={(event) => {
        event.stopPropagation();
        onClose();
      }}
      onCancel={(event) => {
        event.preventDefault();
        event.stopPropagation();
        dialog.current?.close();
      }}
    >
      <DialogHeader id={titleId} title={label} close={() => dialog.current?.close()} />
      <div className="dialog-body unsaved-compare-columns">
        <div className="unsaved-compare-column">
          <h3>{oldHeader}</h3>
          <CompareText text={oldText} other={newText} />
        </div>
        <div className="unsaved-compare-column">
          <h3>{newHeader}</h3>
          <CompareText text={newText} other={oldText} />
        </div>
      </div>
      <footer className="dialog-footer">
        <button type="button" className="button primary" onClick={() => dialog.current?.close()}>
          OK
        </button>
      </footer>
    </dialog>
  );
}
