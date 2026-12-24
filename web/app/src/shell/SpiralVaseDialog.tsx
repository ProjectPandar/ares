import { useEffect, useRef } from "react";
import { dismissSpiralVasePrompt } from "../state/spiralVase";
import { useApp } from "../state/store";

/** The moved-object notice (`ConfigManipulation.cpp:1449-1467`): one message naming every moved object. */
export function SpiralVaseDialog() {
  const notices = useApp((state) => state.spiralVasePrompt);
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    if (notices?.length && !dialog.current!.open) dialog.current!.showModal();
  }, [notices]);
  if (!notices?.length) return null;
  return (
    <dialog
      ref={dialog}
      className="dialog"
      role="dialog"
      aria-label="Spiral mode"
      onClose={(event) => {
        event.stopPropagation();
        dismissSpiralVasePrompt();
      }}
    >
      <div className="dialog-body">
        <p className="notice">{notices[0].text}</p>
        <ul>
          {notices.map((notice) => (
            <li key={notice.objectId}>{notice.objectName}</li>
          ))}
        </ul>
      </div>
      <footer className="dialog-footer">
        <button className="button primary" type="button" onClick={() => dialog.current!.close()}>
          OK
        </button>
      </footer>
    </dialog>
  );
}
