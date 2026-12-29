import { useEffect, useRef, useState } from "react";
import { DialogHeader } from "../shell/DialogHeader";
import { presetCatalog } from "../state/presetCatalog";
import { overrideTokens } from "../state/presetSlice";
import { useApp } from "../state/store";
import { suppressTemperatureWarning, temperatureWarningSuppressed } from "../state/temperatureWarnings";
import { saveFilamentPreset } from "../state/presets";
import { developerMode, initialSaveName, presetNameContext, presetSaveContext, saveParent } from "./presetSaveContext";

/** SavePresetDialog for Filament (`SavePresetDialog.cpp:202-293`). */
export function SaveFilamentDialog({ source, slot, onClose }: { source: string; slot: number; onClose: () => void }) {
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
    imports: typeof imports;
    vendors: typeof vendors;
    status?: "valid" | "warning" | "invalid";
    message?: string;
    overwrite?: boolean;
    project_embedded?: boolean;
    error?: string;
  }>();
  const [saveError, setSaveError] = useState<string>();
  const [busy, setBusy] = useState(false);
  const [warning, setWarning] = useState<string | null>(null);
  const [warnSuppress, setWarnSuppress] = useState(false);
  const warningDialog = useRef<HTMLDialogElement>(null);
  const filamentDrafts = useApp((state) => state.filamentDrafts);
  const draft = filamentDrafts[source] ?? {};
  useEffect(() => {
    dialog.current!.showModal();
    let stale = false;
    void presetCatalog()
      .then((catalog) => catalog.presetInfo("filament", source))
      .then((loaded) => {
        if (stale) return;
        setInfo(loaded);
        setProject(loaded.project_embedded);
        if (!touched.current) setName(initialSaveName(source, loaded));
      });
    return () => {
      stale = true;
    };
  }, [source]);
  useEffect(() => {
    if (warning && warningDialog.current && !warningDialog.current.open) warningDialog.current.showModal();
  }, [warning]);
  useEffect(() => {
    if (!name) return;
    let stale = false;
    void (async () => {
      try {
        const check = await (await presetCatalog()).presetCheckName("filament", name, source, presetNameContext());
        if (!stale)
          setValidation({
            name,
            imports,
            vendors,
            status: check.status,
            message: check.message,
            overwrite: check.overwrite,
            project_embedded: check.project_embedded,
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
  const existing = checked && validation?.overwrite === true;
  const destination = existing ? validation?.project_embedded === true : project;
  const invalid = !name || !checked || validation?.status === "invalid";
  const message = saveError ?? (checked ? validation.message : undefined);
  async function checkWarning() {
    if (temperatureWarningSuppressed(source)) {
      await save();
      return;
    }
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
      const context = presetSaveContext();
      await saveFilamentPreset(source, name, slot, {
        overwrite: validation?.overwrite === true,
        detach,
        save_to_project: destination,
        active_printer: context.printer,
        active_process: context.process,
        installed_filaments: context.installed,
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
                name="save-filament-destination"
                checked={!destination}
                disabled={busy || existing}
                onChange={() => setProject(false)}
              />
              <span>User Preset</span>
            </label>
            <label className="option-check-target">
              <input
                type="radio"
                name="save-filament-destination"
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
                if (warnSuppress) suppressTemperatureWarning(source);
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
