import { useEffect, useRef, useState } from "react";
import { DialogHeader } from "../shell/DialogHeader";
import { presetCatalog } from "../state/presetCatalog";
import { saveProcessAs } from "../state/presets";
import { useApp } from "../state/store";

export function SaveProcessDialog({ source, onClose }: { source: string; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const imports = useApp((state) => state.presetImports);
  const vendors = useApp((state) => state.vendors);
  const [name, setName] = useState("");
  const [validation, setValidation] = useState<{
    name: string;
    vendors: typeof vendors;
    imports: typeof imports;
    error?: string;
  }>();
  const [saveError, setSaveError] = useState<string>();
  const [busy, setBusy] = useState(false);
  useEffect(() => dialog.current!.showModal(), []);
  useEffect(() => {
    if (!name) return;
    let stale = false;
    void (async () => {
      try {
        await (await presetCatalog()).processSaveAs(source, name, {});
        if (!stale) setValidation({ name, vendors, imports });
      } catch (error) {
        if (!stale) setValidation({ name, vendors, imports, error: (error as Error).message });
      }
    })();
    return () => {
      stale = true;
    };
  }, [name, source, imports, vendors]);
  const checked = validation?.name === name && validation.vendors === vendors && validation.imports === imports;
  const message = saveError ?? (checked ? validation.error : undefined);
  const valid = !!name && checked && !validation.error;

  async function save() {
    setBusy(true);
    setSaveError(undefined);
    try {
      await saveProcessAs(source, name);
      dialog.current?.close();
    } catch (error) {
      setSaveError((error as Error).message);
      setBusy(false);
    }
  }

  return (
    <dialog
      ref={dialog}
      className="dialog"
      aria-labelledby="save-process-title"
      onClose={onClose}
      onCancel={(event) => {
        if (busy) event.preventDefault();
      }}
    >
      <DialogHeader
        id="save-process-title"
        title="Save preset"
        close={busy ? undefined : () => dialog.current!.close()}
      />
      <form
        onSubmit={(event) => {
          event.preventDefault();
          if (valid && !busy) void save();
        }}
      >
        <div className="dialog-body">
          <label className="field">
            <span>Preset name</span>
            <input
              value={name}
              disabled={busy}
              onChange={(event) => {
                setName(event.target.value);
                setValidation(undefined);
                setSaveError(undefined);
              }}
            />
          </label>
          {message && <p role="alert">{message}</p>}
        </div>
        <footer className="dialog-footer">
          <button type="button" className="button" disabled={busy} onClick={() => dialog.current!.close()}>
            Cancel
          </button>
          <button className="button primary" disabled={!valid || busy}>
            OK
          </button>
        </footer>
      </form>
    </dialog>
  );
}
