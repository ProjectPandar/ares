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
      <form
        method="dialog"
        className="dialog-footer"
        onSubmit={(event) => {
          if (
            event.nativeEvent.submitter instanceof HTMLButtonElement &&
            event.nativeEvent.submitter.value === "confirm"
          )
            notice.onConfirm?.();
        }}
      >
        {notice.cancelLabel && (
          <button className="button" value="cancel">
            {notice.cancelLabel}
          </button>
        )}
        {notice.secondaryLabel && (
          <button className="button" value="secondary" onClick={() => notice.onSecondary?.()}>
            {notice.secondaryLabel}
          </button>
        )}
        <button className="button primary" value={notice.onConfirm ? "confirm" : "ok"}>
          {notice.confirmLabel ?? "OK"}
        </button>
      </form>
    </dialog>
  );
}
