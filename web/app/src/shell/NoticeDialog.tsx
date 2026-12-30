import { useEffect, useRef } from "react";
import { useApp } from "../state/store";
import { DialogHeader } from "./DialogHeader";

export function NoticeDialog() {
  const notice = useApp((state) => state.noticeDialog);
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    if (notice && dialog.current && !dialog.current.open) dialog.current.showModal();
  }, [notice]);
  if (!notice) return null;
  return (
    <dialog
      ref={dialog}
      className="dialog"
      aria-labelledby="notice-title"
      onClose={() => notice.resolve()}
      onCancel={(event) => {
        event.preventDefault();
        dialog.current?.close();
      }}
    >
      <DialogHeader id="notice-title" title={notice.title} close={() => dialog.current?.close()} />
      <div className="dialog-body" style={{ whiteSpace: "pre-wrap" }}>
        {notice.text}
      </div>
      <form method="dialog" className="dialog-footer">
        <button className="button primary" value="ok">
          OK
        </button>
      </form>
    </dialog>
  );
}
