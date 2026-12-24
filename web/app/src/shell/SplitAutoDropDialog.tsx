import { useEffect, useRef } from "react";
import { useApp } from "../state/store";
import { DialogHeader } from "./DialogHeader";

/** `Plater::priv::split_object` question (`Plater.cpp:11023-11024`). */
export function SplitAutoDropDialog() {
  const resolve = useApp((state) => state.splitAutoDropPrompt);
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    if (resolve) dialog.current!.showModal();
  }, [resolve]);
  if (!resolve) return null;
  return (
    <dialog
      ref={dialog}
      className="dialog"
      aria-labelledby="split-auto-drop-title"
      onClose={() => resolve(dialog.current?.returnValue === "yes")}
    >
      <DialogHeader id="split-auto-drop-title" title="Object with floating parts was detected" />
      <div className="dialog-body">Disable Auto-Drop to preserve Z positioning?</div>
      <form method="dialog" className="dialog-footer">
        <button className="button" value="no">
          No
        </button>
        <button className="button primary" value="yes">
          Yes
        </button>
      </form>
    </dialog>
  );
}
