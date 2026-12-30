/**
 * Filament picks, slot edits and printer choices, one after the other: each of upstream's events runs to its end
 * on the GUI thread, so none starts from the state before an earlier one.
 */
let edits: Promise<void> = Promise.resolve();

export function queueFilamentEdit<T>(run: () => Promise<T>): Promise<T> {
  const edit = edits.then(run);
  edits = edit.then(
    () => undefined,
    () => undefined,
  );
  return edit;
}

/** Settles once every queued edit has committed. A later selection change awaits it before it reads. */
export function filamentPicksCommitted() {
  return edits;
}
