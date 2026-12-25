import { useEffect, useRef } from "react";
import { deleteAllConnectors, invalidateCutInfo } from "../state/cutInfo";
import { useApp } from "../state/store";
import { DialogHeader } from "./DialogHeader";

const PART = { connector: "connector", solid: "solid part", negative: "negative volume" } as const;

/** `ObjectList::del_from_cut_object` (GUI_ObjectList.cpp:2969-2996). The part itself stays. */
export function CutPartDialog() {
  const prompt = useApp((state) => state.cutPrompt);
  const dialog = useRef<HTMLDialogElement>(null);
  const cancel = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    if (!prompt) return;
    dialog.current!.showModal();
    // The dialog focuses its first button; `wxCANCEL_DEFAULT`.
    cancel.current!.focus();
  }, [prompt]);
  if (!prompt) return null;
  const connector = prompt.part === "connector";
  return (
    <dialog
      ref={dialog}
      className="dialog"
      role="alertdialog"
      aria-labelledby="cut-part-title"
      onClose={() => {
        const answer = dialog.current?.returnValue;
        useApp.setState({ cutPrompt: null });
        if (answer === "invalidate") void invalidateCutInfo(prompt.object);
        if (answer === "connectors") void deleteAllConnectors(prompt.object);
      }}
    >
      <DialogHeader id="cut-part-title" title={`Delete ${PART[prompt.part]} from object which is a part of cut`} />
      <div className="dialog-body">
        <p>
          This action will break a cut correspondence.
          <br />
          After that, model consistency can&apos;t be guaranteed.
        </p>
        <p>To manipulate with solid parts or negative volumes you have to invalidate cut information first.</p>
        {connector && <p>To save cut correspondence you can delete all connectors from all related objects.</p>}
      </div>
      <form method="dialog" className="dialog-footer">
        <button className="button" value="invalidate">
          Invalidate cut info
        </button>
        {connector && (
          <button className="button" value="connectors">
            Delete all connectors
          </button>
        )}
        <button ref={cancel} className="button primary">
          Cancel
        </button>
      </form>
    </dialog>
  );
}
