import { type KeyboardEvent as ReactKeyboardEvent, useEffect, useRef, useState } from "react";
import { chordFromEvent, displayParts, type KeyChord } from "../shortcuts/chords";
import { captureRejection, globalKeyAdvice } from "../shortcuts/captureRules";
import type { ShortcutEntry, ShortcutRegistry } from "../shortcuts/registry";
import { DialogHeader } from "./DialogHeader";

const joinParts = (chord: KeyChord | null, mac: boolean) => displayParts(chord, mac).join(" + ");
const isWindows = () => /Win/.test(navigator.userAgent);

/** ShortcutCaptureDialog (KBShortcutsDialog.cpp:434-574): records one chord, refuses invalid ones, lists conflicts. */
export function ShortcutCaptureDialog({
  entry,
  registry,
  onCancel,
  onDone,
}: {
  entry: ShortcutEntry;
  registry: ShortcutRegistry;
  onCancel: () => void;
  onDone: (chord: KeyChord | null, conflicts: string[]) => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const capture = useRef<HTMLDivElement>(null);
  const mac = registry.platform === "mac";
  const global = (entry.contexts as readonly string[]).includes("Global");
  const hint = global ? globalKeyAdvice(mac) : "Esc cancels, Enter confirms.";
  const [chord, setChord] = useState<KeyChord | null>(() => registry.binding(entry.id));
  const [conflicts, setConflicts] = useState<string[]>([]);
  const [status, setStatus] = useState(hint);
  const [error, setError] = useState(false);
  const [ok, setOk] = useState(false);

  useEffect(() => {
    dialog.current!.showModal();
    capture.current!.focus();
  }, []);

  const reject = (reason: string) => {
    setStatus(reason);
    setError(true);
    setConflicts([]);
    setOk(false);
  };

  const record = (next: KeyChord) => {
    setChord(next);
    const rejection = captureRejection(registry, entry.id, next, isWindows());
    if (rejection) {
      reject(rejection);
      return;
    }
    const found = registry.conflicts(entry.id, next);
    setConflicts(found);
    setError(false);
    setOk(true);
    if (found.length) {
      const names = found.map((id) => registry.info(id).name).join(", ");
      setStatus(`Already assigned to ${names}. Press OK to reassign it.`);
    } else setStatus(hint);
  };

  const onKeyDown = (event: ReactKeyboardEvent<HTMLDialogElement>) => {
    event.preventDefault();
    event.stopPropagation();
    if (!event.ctrlKey && !event.metaKey && !event.shiftKey && !event.altKey) {
      if (event.key === "Escape") {
        onCancel();
        return;
      }
      if (event.key === "Enter") {
        if (ok) onDone(chord, conflicts);
        return;
      }
    }
    const next = chordFromEvent(event.nativeEvent, mac);
    if (next) record(next);
  };

  return (
    <dialog
      ref={dialog}
      className="dialog shortcut-capture"
      aria-labelledby="shortcut-capture-title"
      onKeyDown={onKeyDown}
      onCancel={(event) => {
        event.preventDefault();
        onCancel();
      }}
    >
      <DialogHeader id="shortcut-capture-title" title={entry.name} close={onCancel} />
      <div className="dialog-body">
        <p>
          Press the new shortcut for
          <br />
          &ldquo;{entry.name}&rdquo;
        </p>
        <div
          ref={capture}
          className="shortcut-capture-box"
          tabIndex={-1}
          onClick={() => capture.current!.focus()}
          role="textbox"
          aria-label="Shortcut"
          aria-readonly="true"
        >
          {chord ? joinParts(chord, mac) : "Unbound"}
        </div>
        <p className={`shortcut-capture-status${error ? " error" : ""}`} role="status">
          {status}
        </p>
        <div className="shortcut-dialog-actions">
          <button
            type="button"
            className="button"
            tabIndex={-1}
            onClick={() => {
              setChord(null);
              setConflicts([]);
              onDone(null, []);
            }}
          >
            Unbind
          </button>
          <button
            type="button"
            className="button primary"
            tabIndex={-1}
            disabled={!ok}
            onClick={() => onDone(chord, conflicts)}
          >
            OK
          </button>
          <button type="button" className="button" tabIndex={-1} onClick={onCancel}>
            Cancel
          </button>
        </div>
      </div>
    </dialog>
  );
}
