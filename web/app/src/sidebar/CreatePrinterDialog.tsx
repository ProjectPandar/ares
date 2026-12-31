import { useRef } from "react";
import { DialogHeader } from "../shell/DialogHeader";
import { QuestionBox } from "./createFilamentPrompts";
import { PrinterPage } from "./createPrinter/PrinterPage";
import { SuccessPage } from "./createPrinter/SuccessPage";
import { TemplatePage } from "./createPrinter/TemplatePage";
import { useCreatePrinter } from "./createPrinter/useCreatePrinter";

export function CreatePrinterDialog({
  initialNozzle,
  onClose,
  onPrinterSetting,
}: {
  initialNozzle: boolean;
  onClose: () => void;
  onPrinterSetting: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const s = useCreatePrinter(initialNozzle, onClose, dialog);
  const close = () => dialog.current!.close();
  if (s.page === "success") return <SuccessPage onClose={onClose} onPrinterSetting={onPrinterSetting} />;
  return (
    <dialog
      ref={dialog}
      className="dialog"
      aria-labelledby="create-printer-title"
      data-testid="create-printer-dialog"
      onClose={(event) => {
        event.stopPropagation();
        onClose();
      }}
    >
      <DialogHeader id="create-printer-title" title="Create Printer/Nozzle" close={s.busy ? undefined : close} />
      <div className="dialog-body">
        {s.page === "first" ? <PrinterPage s={s} /> : <TemplatePage s={s} />}
        {s.error && <p role="alert">{s.error}</p>}
        {s.page === "first" && s.question && (
          <QuestionBox
            message={s.question.message}
            busy={false}
            noLabel={s.question.noLabel}
            onNo={() => s.question!.resolve(false)}
            onYes={() => s.question!.resolve(true)}
          />
        )}
      </div>
      <footer className="dialog-footer">
        <button type="button" className="button" disabled={s.busy} onClick={close}>
          Cancel
        </button>
        {s.page === "second" && (
          <button type="button" className="button" disabled={s.busy} onClick={() => s.setPage("first")}>
            Return
          </button>
        )}
        {s.page === "first" ? (
          <button type="button" className="button primary" disabled={s.busy} onClick={() => void s.next()}>
            OK
          </button>
        ) : (
          <button type="button" className="button primary" disabled={s.busy} onClick={() => void s.create()}>
            Create
          </button>
        )}
      </footer>
    </dialog>
  );
}
