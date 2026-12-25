import { useEffect, useRef } from "react";
import { useApp } from "../state/store";
import { DialogHeader } from "./DialogHeader";

/** The question before a whole object of a cut is deleted (`delete_object_from_model`, Plater.cpp:10755-10763). */
export function CutDeleteDialog() {
  const resolve = useApp((state) => state.cutDeletePrompt);
  const dialog = useRef<HTMLDialogElement>(null);
  const cancel = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    if (!resolve) return;
    dialog.current!.showModal();
    // The dialog focuses its first button; `wxCANCEL_DEFAULT`.
    cancel.current!.focus();
  }, [resolve]);
  if (!resolve) return null;
  return (
    <dialog
      ref={dialog}
      className="dialog"
      role="alertdialog"
      aria-labelledby="cut-delete-title"
      onClose={() => resolve(dialog.current?.returnValue === "delete")}
    >
      <DialogHeader id="cut-delete-title" title="Delete object which is a part of cut object" />
      <div className="dialog-body">
        <p>
          You are trying to delete an object which is a part of a cut object.
          <br />
          This action will break a cut correspondence.
          <br />
          After that, model consistency can&apos;t be guaranteed.
        </p>
      </div>
      <form method="dialog" className="dialog-footer">
        <button className="button" value="delete">
          Delete
        </button>
        <button ref={cancel} className="button primary">
          Cancel
        </button>
      </form>
    </dialog>
  );
}
