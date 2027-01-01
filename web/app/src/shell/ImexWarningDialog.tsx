import { useEffect, useRef, useState } from "react";
import { setImexPreSliceWarnings } from "../state/imexPreSliceWarningsPersistence";
import { useApp } from "../state/store";
import { DialogHeader } from "./DialogHeader";

const TITLE = "IDEX/IQEX Parallel Mode Warning";

/** `RichMessageDialog` of the IDEX/IQEX pre-slice warning (`Plater.cpp:13787-13880`). */
export function ImexWarningDialog() {
  const prompt = useApp((state) => state.imexWarningPrompt);
  const [dontShow, setDontShow] = useState(false);
  const dialog = useRef<HTMLDialogElement>(null);
  const answered = useRef(false);
  useEffect(() => {
    if (prompt && dialog.current && !dialog.current.open) {
      answered.current = false;
      setDontShow(false);
      dialog.current.showModal();
    }
  }, [prompt]);
  if (!prompt) return null;
  const answer = (proceed: boolean) => {
    if (answered.current) return;
    answered.current = true;
    if (dontShow) setImexPreSliceWarnings(false);
    dialog.current?.close();
    prompt.resolve({ proceed, suppress: dontShow });
  };
  return (
    <dialog
      ref={dialog}
      className="dialog"
      role="dialog"
      aria-label={TITLE}
      data-testid="imex-warning-dialog"
      onCancel={(event) => {
        event.preventDefault();
        answer(false);
      }}
    >
      <DialogHeader id="imex-warning-title" title={TITLE} />
      <div className="dialog-body">
        <p className="notice" style={{ whiteSpace: "pre-wrap" }}>
          {prompt.message}
        </p>
        <label className="check">
          <input type="checkbox" checked={dontShow} onChange={(event) => setDontShow(event.currentTarget.checked)} />
          <span>Don't show these warnings again</span>
        </label>
      </div>
      <footer className="dialog-footer">
        <button className="button" type="button" onClick={() => answer(false)}>
          No
        </button>
        <button className="button primary" type="button" autoFocus onClick={() => answer(true)}>
          Yes
        </button>
      </footer>
    </dialog>
  );
}
