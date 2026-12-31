import { useRef } from "react";
import { createPortal } from "react-dom";
import { DialogHeader } from "../shell/DialogHeader";
import { OrcaIcon } from "../shell/icons";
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
  return createPortal(
    <dialog
      ref={dialog}
      className={`dialog create-printer-dialog ${s.page}`}
      aria-labelledby="create-printer-title"
      data-testid="create-printer-dialog"
      onClose={(event) => {
        event.stopPropagation();
        onClose();
      }}
    >
      <DialogHeader id="create-printer-title" title="Create Printer/Nozzle" close={s.busy ? undefined : close} />
      <div className="dialog-body">
        <div className="create-steps">
          <span className="create-step">
            <OrcaIcon name={s.page === "first" ? "step_1" : "step_is_ok"} size={20} />
            Create Printer
          </span>
          <span className="create-step-line" />
          <span className="create-step">
            <OrcaIcon name={s.page === "first" ? "step_2_ready" : "step_2"} size={20} />
            Import Preset
          </span>
        </div>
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
        {s.page === "second" && (
          <button type="button" className="button footer-return" disabled={s.busy} onClick={() => s.setPage("first")}>
            Return
          </button>
        )}
        <button type="button" className="button" disabled={s.busy} onClick={close}>
          Cancel
        </button>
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
    </dialog>,
    document.body,
  );
}
