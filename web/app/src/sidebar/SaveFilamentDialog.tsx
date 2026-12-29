import { useEffect, useRef, useState } from "react";
import { DialogHeader } from "../shell/DialogHeader";
import { presetCatalog } from "../state/presetCatalog";
import { overrideTokens } from "../state/presetSlice";
import { saveFilamentPreset } from "../state/presets";
import { useApp } from "../state/store";

/** SavePresetDialog for Filament (`SavePresetDialog.cpp:202-293`). */
export function SaveFilamentDialog({ source, slot, onClose }: { source: string; slot: number; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const imports = useApp((state) => state.presetImports);
  const vendors = useApp((state) => state.vendors);
  const printer = useApp((state) => state.presetSelection?.printer);
  const [name, setName] = useState("");
  const [detach, setDetach] = useState(false);
  const [project, setProject] = useState(false);
  const [validation, setValidation] = useState<{
    name: string;
    imports: typeof imports;
    vendors: typeof vendors;
    status?: "valid" | "warning" | "invalid";
    message?: string;
    overwrite?: boolean;
    error?: string;
  }>();
  const [saveError, setSaveError] = useState<string>();
  const [busy, setBusy] = useState(false);
  const [warning, setWarning] = useState<string | null>(null);
  const [warnSuppress, setWarnSuppress] = useState(false);
  const warningDialog = useRef<HTMLDialogElement>(null);
  const filamentDrafts = useApp((state) => state.filamentDrafts);
  const draft = filamentDrafts[source] ?? {};
  useEffect(() => dialog.current!.showModal(), []);
  useEffect(() => {
    if (warning && warningDialog.current && !warningDialog.current.open) warningDialog.current.showModal();
  }, [warning]);
  useEffect(() => {
    if (!name) return;
    let stale = false;
    void (async () => {
      try {
        const check = await (await presetCatalog()).presetCheckName("filament", name, source);
        if (!stale)
          setValidation({
            name,
            imports,
            vendors,
            status: check.status,
            message: check.message,
            overwrite: check.overwrite,
          });
      } catch (error) {
        if (!stale) setValidation({ name, imports, vendors, status: "invalid", message: (error as Error).message });
      }
    })();
    return () => {
      stale = true;
    };
  }, [name, source, imports, vendors]);
  const checked = validation?.name === name && validation.imports === imports && validation.vendors === vendors;
  const invalid = !name || !checked || validation?.status === "invalid";
  const message = saveError ?? (checked ? validation.message : undefined);
  async function checkWarning() {
    const tokens = await overrideTokens(draft);
    const warningMessage = await (await presetCatalog()).presetTemperatureWarning(source, tokens);
    if (warningMessage) {
      setWarning(warningMessage);
      return;
    }
    await save();
  }
  async function save() {
    setBusy(true);
    setSaveError(undefined);
    try {
      await saveFilamentPreset(source, name, slot, {
        overwrite: validation?.overwrite === true,
        detach,
        save_to_project: project,
        active_printer: printer ?? undefined,
      });
      dialog.current?.close();
      onClose();
    } catch (error) {
      setSaveError((error as Error).message);
      setBusy(false);
    }
  }
  return (
    <dialog
      ref={dialog}
      className="dialog"
      aria-labelledby="save-filament-title"
      onClose={(event) => {
        event.stopPropagation();
        onClose();
      }}
      onCancel={(event) => busy && event.preventDefault()}
    >
      <DialogHeader
        id="save-filament-title"
        title="Save preset"
        close={busy ? undefined : () => dialog.current!.close()}
      />
      <form
        onSubmit={(event) => {
          event.preventDefault();
          if (!invalid && !busy) void checkWarning();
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
          <label className="option-check-target">
            <input
              type="checkbox"
              checked={detach}
              disabled={busy}
              onChange={(event) => setDetach(event.target.checked)}
            />
            <span>Detach from parent</span>
          </label>
          <label className="option-check-target">
            <input
              type="checkbox"
              checked={project}
              disabled={busy}
              onChange={(event) => setProject(event.target.checked)}
            />
            <span>Save preset inside project</span>
          </label>
        </div>
        <footer className="dialog-footer">
          <button type="button" className="button" disabled={busy} onClick={() => dialog.current!.close()}>
            Cancel
          </button>
          <button className="button primary" disabled={invalid || busy}>
            OK
          </button>
        </footer>
      </form>
      {warning && (
        <dialog
          ref={warningDialog}
          className="dialog"
          aria-labelledby="temperature-warning-title"
          onCancel={(event) => {
            event.stopPropagation();
            setWarning(null);
          }}
          onClose={(event) => {
            event.stopPropagation();
            setWarning(null);
          }}
        >
          <DialogHeader
            id="temperature-warning-title"
            title="Temperature Safety Check"
            close={() => setWarning(null)}
          />
          <div className="dialog-body">
            <p style={{ whiteSpace: "pre-line" }}>{warning}</p>
            <label className="option-check-target">
              <input
                type="checkbox"
                checked={warnSuppress}
                onChange={(event) => setWarnSuppress(event.target.checked)}
              />
              <span>Don't warn again for this preset</span>
            </label>
          </div>
          <footer className="dialog-footer">
            <button type="button" className="button" onClick={() => setWarning(null)}>
              Back
            </button>
            <button
              type="button"
              className="button primary"
              onClick={() => {
                if (warnSuppress)
                  void presetCatalog().then((catalog) => catalog.suppressFilamentTemperatureWarning(source));
                setWarning(null);
                void save();
              }}
            >
              Continue
            </button>
          </footer>
        </dialog>
      )}
    </dialog>
  );
}
