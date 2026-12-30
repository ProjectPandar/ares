import { useEffect, useRef, useState } from "react";
import { DialogHeader } from "../shell/DialogHeader";
import { presetCatalog } from "../state/presetCatalog";
import { saveProcessAs } from "../state/presets";
import { savePrinterAs } from "../state/printerPresetActions";
import { useApp } from "../state/store";
import { developerMode, initialSaveName, presetNameContext, presetSaveContext, saveParent } from "./presetSaveContext";

export function SaveProcessDialog({
  source,
  kind = "process",
  onClose,
}: {
  source: string;
  kind?: "process" | "machine";
  onClose: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const imports = useApp((state) => state.presetImports);
  const vendors = useApp((state) => state.vendors);
  const [name, setName] = useState("");
  const touched = useRef(false);
  const [info, setInfo] = useState<import("@ares-slicer/wasm").PresetInfo>();
  const [detach, setDetach] = useState(false);
  const [project, setProject] = useState(false);
  const [validation, setValidation] = useState<{
    name: string;
    vendors: typeof vendors;
    imports: typeof imports;
    status?: "valid" | "warning" | "invalid";
    message?: string;
    overwrite?: boolean;
    project_embedded?: boolean;
    error?: string;
  }>();
  const [saveError, setSaveError] = useState<string>();
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    dialog.current!.showModal();
    let stale = false;
    void presetCatalog()
      .then((catalog) => catalog.presetInfo(kind, source))
      .then((loaded) => {
        if (stale) return;
        setInfo(loaded);
        setProject(loaded.project_embedded);
        if (!touched.current) setName(initialSaveName(source, loaded));
      });
    return () => {
      stale = true;
    };
  }, [kind, source]);
  useEffect(() => {
    if (!name) return;
    let stale = false;
    void (async () => {
      try {
        const check = await (await presetCatalog()).presetCheckName(kind, name, source, presetNameContext());
        if (!stale)
          setValidation({
            name,
            vendors,
            imports,
            status: check.status,
            message: check.message,
            overwrite: check.overwrite,
            project_embedded: check.project_embedded,
          });
      } catch (error) {
        if (!stale) setValidation({ name, vendors, imports, status: "invalid", message: (error as Error).message });
      }
    })();
    return () => {
      stale = true;
    };
  }, [name, source, imports, vendors, kind]);
  const checked = validation?.name === name && validation.vendors === vendors && validation.imports === imports;
  const existing = checked && validation?.overwrite === true;
  const destination = existing ? validation?.project_embedded === true : project;
  const invalid = !name || !checked || validation?.status === "invalid";
  const message = saveError ?? (checked ? validation.message : undefined);

  async function save() {
    setBusy(true);
    setSaveError(undefined);
    try {
      const context = presetSaveContext();
      const options = {
        overwrite: validation?.overwrite === true,
        detach,
        save_to_project: destination,
        active_printer: context.printer,
        active_process: context.process,
        installed_filaments: context.installed,
      };
      if (kind === "machine") await savePrinterAs(source, name, options);
      else await saveProcessAs(source, name, options);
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
      aria-labelledby={`save-${kind}-title`}
      onClose={onClose}
      onCancel={(event) => {
        if (busy) event.preventDefault();
      }}
    >
      <DialogHeader
        id={`save-${kind}-title`}
        title="Save preset"
        close={busy ? undefined : () => dialog.current!.close()}
      />
      <form
        onSubmit={(event) => {
          event.preventDefault();
          if (!invalid && !busy) void save();
        }}
      >
        <div className="dialog-body">
          <label className="field">
            <span>Preset name</span>
            <input
              value={name}
              disabled={busy}
              onChange={(event) => {
                touched.current = true;
                setName(event.target.value);
                setValidation(undefined);
                setSaveError(undefined);
              }}
            />
          </label>
          {message && <p role="alert">{message}</p>}
          <fieldset className="option-radio-group">
            <label className="option-check-target">
              <input
                type="radio"
                name="save-process-destination"
                checked={!destination}
                disabled={busy || existing}
                onChange={() => setProject(false)}
              />
              <span>User Preset</span>
            </label>
            <label className="option-check-target">
              <input
                type="radio"
                name="save-process-destination"
                checked={destination}
                disabled={busy || existing}
                onChange={() => setProject(true)}
              />
              <span>Preset Inside Project</span>
            </label>
          </fieldset>
          {info && developerMode() && (
            <div className="save-parent">
              <label className="option-check-target">
                <input
                  type="checkbox"
                  checked={detach}
                  disabled={busy}
                  onChange={(event) => setDetach(event.target.checked)}
                />
                <span>{saveParent(source, info) ? "Detach from parent" : "Save without parent"}</span>
              </label>
              <span className="save-parent-name">{saveParent(source, info) || "Unique preset"}</span>
            </div>
          )}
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
    </dialog>
  );
}
