import { useEffect, useRef, useState } from "react";
import { useApp } from "../state/store";

/** `MessageDialog` Yes/No questions and the multi-file Auto-Drop choice. */
export function ModelFileQuestionDialog() {
  const prompt = useApp((state) => state.modelFileQuestion);
  if (!prompt) return null;
  return <Dialog key={`${prompt.title}:${prompt.message}`} prompt={prompt} />;
}

function Dialog({ prompt }: { prompt: NonNullable<ReturnType<typeof useApp.getState>["modelFileQuestion"]> }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const settled = useRef(false);
  const [autoDrop, setAutoDrop] = useState(true);
  useEffect(() => dialog.current!.showModal(), []);
  const finish = (result: { yes: boolean; autoDrop: boolean } | null) => {
    if (settled.current) return;
    settled.current = true;
    dialog.current?.close();
    prompt.resolve(result);
  };
  return (
    <dialog
      ref={dialog}
      className="dialog"
      aria-labelledby="model-file-question-title"
      onCancel={(event) => {
        event.preventDefault();
        finish(null);
      }}
      onClose={() => finish(null)}
    >
      <header className="shortcuts-header">
        <h2 id="model-file-question-title">{prompt.title}</h2>
      </header>
      <div className="dialog-body">
        <p>{prompt.message}</p>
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
