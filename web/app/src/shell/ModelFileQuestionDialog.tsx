import { type KeyboardEvent, useEffect, useRef, useState } from "react";
import { DialogHeader } from "./DialogHeader";
import { useApp } from "../state/store";

/** `MessageDialog` Yes/No questions and the multi-file Auto-Drop choice. */
export function ModelFileQuestionDialog() {
  const prompt = useApp((state) => state.modelFileQuestion);
  if (!prompt) return null;
  return <Dialog key={prompt.id} prompt={prompt} />;
}

function Dialog({ prompt }: { prompt: NonNullable<ReturnType<typeof useApp.getState>["modelFileQuestion"]> }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const previousFocus = useRef<HTMLElement | null>(null);
  const settled = useRef(false);
  const [autoDrop, setAutoDrop] = useState(true);
  useEffect(() => {
    previousFocus.current = document.activeElement as HTMLElement | null;
    dialog.current!.showModal();
  }, []);
  const finish = (result: { yes: boolean; autoDrop: boolean } | null) => {
    if (settled.current) return;
    settled.current = true;
    dialog.current?.close();
    const previous = previousFocus.current;
    prompt.resolve(result);
    queueMicrotask(() => previous?.focus());
  };
  return (
    <dialog
      ref={dialog}
      className="dialog"
      aria-labelledby="model-file-question-title"
      aria-describedby="model-file-question-message"
      onCancel={(event) => {
        event.preventDefault();
        finish(null);
      }}
      onClose={() => finish(null)}
      onKeyDown={(event: KeyboardEvent<HTMLDialogElement>) => {
        if (event.key !== "Tab") return;
        const controls = event.currentTarget.querySelectorAll<HTMLElement>("button, input");
        const first = controls[0];
        const last = controls[controls.length - 1];
        if (event.target === (event.shiftKey ? first : last)) {
          event.preventDefault();
          (event.shiftKey ? last : first).focus();
        }
      }}
    >
      <DialogHeader
        id="model-file-question-title"
        title={prompt.title}
        description={prompt.message}
        descriptionId="model-file-question-message"
        close={() => finish(null)}
      />
      <div className="dialog-body">
        {prompt.showAutoDrop && (
          <label className="check">
            <input type="checkbox" checked={autoDrop} onChange={(event) => setAutoDrop(event.target.checked)} />
            <span>Auto-Drop</span>
          </label>
        )}
      </div>
      <footer className="dialog-footer">
        <button type="button" className="button" onClick={() => finish({ yes: false, autoDrop })}>
          No
        </button>
        <button type="button" className="button primary" onClick={() => finish({ yes: true, autoDrop })}>
          Yes
        </button>
      </footer>
    </dialog>
  );
}
