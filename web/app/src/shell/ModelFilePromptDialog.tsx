import { useEffect, useRef } from "react";
import { DialogHeader } from "./DialogHeader";
import { useApp } from "../state/store";

/** The named model-file questions (`Plater.cpp:9908-9964`). */
export function ModelFilePromptDialog() {
  const prompt = useApp((state) => state.modelFilePrompt);
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    if (prompt && !dialog.current!.open) dialog.current!.showModal();
  }, [prompt]);
  if (!prompt) return null;
  const answer = (yes: boolean) => {
    if (useApp.getState().modelFilePrompt === prompt) prompt.resolve(yes);
  };
  const yesNo = prompt.kind === "unit" || prompt.kind === "multipart" || prompt.kind === "tooLarge";
  const singleLabel = prompt.kind === "tooLargeMesh" ? "Yes" : "OK";
  return (
    <dialog
      ref={dialog}
      className="dialog"
      aria-labelledby="model-file-prompt-title"
      aria-describedby="model-file-prompt-message"
      onCancel={(event) => {
        event.preventDefault();
        answer(false);
      }}
    >
      <DialogHeader
        id="model-file-prompt-title"
        title={prompt.title}
        description={prompt.message}
        descriptionId="model-file-prompt-message"
        close={yesNo ? () => answer(false) : undefined}
      />
      <footer className="dialog-footer">
        {yesNo ? (
          <>
            <button className="button" onClick={() => answer(false)}>
              No
            </button>
            <button className="button primary" onClick={() => answer(true)}>
              Yes
            </button>
          </>
        ) : (
          <button className="button primary" onClick={() => answer(true)}>
            {singleLabel}
          </button>
        )}
      </footer>
    </dialog>
  );
}
