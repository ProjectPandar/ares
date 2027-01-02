import { type KeyboardEvent, useEffect, useRef, useState } from "react";
import type { FilamentBaseChoice, FilamentCreateChoices, PrinterPresetRow } from "@ares-slicer/wasm";
import { DialogHeader } from "../shell/DialogHeader";
import { presetCatalog } from "../state/presetCatalog";
import { useApp } from "../state/store";
import { FilamentCreatedDialog } from "./createFilamentDialogParts";
import { createFilament, type FilamentCreateSource } from "./createFilamentFlow";
import { QuestionBox } from "./createFilamentPrompts";

function blockedKey(choices: FilamentCreateChoices | undefined, event: KeyboardEvent<HTMLInputElement>) {
  if (event.key === "Tab") return false;
  const code = event.key === "Enter" ? 13 : event.key.length === 1 ? event.key.charCodeAt(0) : 0;
  return Boolean(code && choices?.blocked_keys.includes(code));
}

export function CreateFilamentDialog({ onClose }: { onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [vendor, setVendor] = useState("");
  const [customVendor, setCustomVendor] = useState(false);
  const [customName, setCustomName] = useState("");
  const [filamentType, setFilamentType] = useState("");
  const [serial, setSerial] = useState("");
  const [choices, setChoices] = useState<FilamentCreateChoices>();
  const [vendors, setVendors] = useState<string[]>([]);
  const [types, setTypes] = useState<string[]>([]);
  const [mode, setMode] = useState<"base" | "copy">("base");
  const [baseId, setBaseId] = useState("");
  const [checkedRows, setCheckedRows] = useState<Record<string, PrinterPresetRow>>({});
  const [machineChoice, setMachineChoice] = useState<Record<string, { checked: boolean; preset: string }>>({});
  const [error, setError] = useState<string>();
  const [busy, setBusy] = useState(false);
  const [question, setQuestion] = useState<{ message: string; resolve: (yes: boolean) => void }>();
  const [created, setCreated] = useState(false);

  useEffect(() => {
    dialog.current!.showModal();
    const installed = [...useApp.getState().installedFilaments];
    void presetCatalog()
      .then((catalog) => catalog.filamentCreateChoices("", installed))
      .then((result) => {
        setVendors(result.vendors);
        setTypes(result.types);
        setChoices(result);
      })
      .catch((cause: unknown) => setError((cause as Error).message));
  }, []);

  useEffect(() => {
    if (!filamentType) return;
    let stale = false;
    const installed = [...useApp.getState().installedFilaments];
    void presetCatalog()
      .then((catalog) => catalog.filamentCreateChoices(filamentType, installed))
      .then((result) => {
        if (!stale) setChoices(result);
      })
      .catch((cause: unknown) => {
        if (!stale) setError((cause as Error).message);
      });
    return () => {
      stale = true;
    };
  }, [filamentType]);

  const baseChoices = choices?.base ?? [];
  const selectedBase = baseChoices.find((choice) => choice.filament_id === baseId);
  const rows = selectedBase?.printers ?? [];
  const byPrinter = choices?.by_printer ?? [];

  function chooseType(value: string) {
    setFilamentType(value);
    setBaseId("");
    setCheckedRows({});
    setMachineChoice({});
  }

  function chooseBase(choice: FilamentBaseChoice | undefined) {
    setBaseId(choice?.filament_id ?? "");
    setCheckedRows({});
  }

  function sources(): FilamentCreateSource[] {
    if (mode === "base") {
      return Object.values(checkedRows).map((row) => ({
        preset: row.preset,
        compatible_printer: row.printer,
      }));
    }
    return Object.entries(machineChoice)
      .filter(([, value]) => value.checked && value.preset !== "")
      .map(([printer, value]) => ({ preset: value.preset, compatible_printer: printer }));
  }

  async function submit() {
    setError(undefined);
    setBusy(true);
    try {
      const proceed = await createFilament(
        {
          vendor: customVendor ? customName : vendor,
          custom_vendor: customVendor,
          filament_type: filamentType,
          serial,
          has_selection: sources().length > 0,
        },
        sources(),
        (message) => new Promise<boolean>((resolve) => setQuestion({ message, resolve })),
      );
      if (proceed) setCreated(true);
    } catch (cause) {
      setError((cause as Error).message);
    } finally {
      setBusy(false);
    }
  }

  if (created) return <FilamentCreatedDialog onClose={onClose} />;

  return (
    <dialog
      ref={dialog}
      className="dialog"
      aria-labelledby="create-filament-title"
      data-testid="create-filament-dialog"
      onClose={(event) => {
        event.stopPropagation();
        onClose();
      }}
    >
      <DialogHeader
        id="create-filament-title"
        title="Create Filament"
        close={busy ? undefined : () => dialog.current!.close()}
      />
      <div className="dialog-body">
        <h3>Basic Information</h3>
        <label className="field">
          <span>Vendor</span>
          {customVendor ? (
            <input
              aria-label="Custom Vendor"
              placeholder="Input Custom Vendor"
              maxLength={50}
              value={customName}
              onKeyDown={(event) => blockedKey(choices, event) && event.preventDefault()}
              onChange={(event) => setCustomName(event.target.value)}
            />
          ) : (
            <select aria-label="Vendor" value={vendor} onChange={(event) => setVendor(event.target.value)}>
              <option value="">Select Vendor</option>
              {vendors.map((name) => (
                <option key={name} value={name}>
                  {name}
                </option>
              ))}
            </select>
          )}
          <label className="check">
            <input
              type="checkbox"
              aria-label="Can't find vendor I want"
              checked={customVendor}
              onChange={(event) => setCustomVendor(event.target.checked)}
            />
            <span>Can't find vendor I want</span>
          </label>
        </label>
        <label className="field">
          <span>Type</span>
          <select aria-label="Type" value={filamentType} onChange={(event) => chooseType(event.target.value)}>
            <option value="">Select Type</option>
            {types.map((name) => (
              <option key={name} value={name}>
                {name}
              </option>
            ))}
          </select>
        </label>
        <label className="field">
          <span>Serial</span>
          <input
            aria-label="Serial"
            placeholder="e.g. Basic, Matte, Silk, Marble"
            maxLength={50}
            value={serial}
            onKeyDown={(event) => blockedKey(choices, event) && event.preventDefault()}
            onChange={(event) => setSerial(event.target.value)}
          />
        </label>
        {error && <p role="alert">{error}</p>}
        {question ? (
          <QuestionBox
            message={question.message}
            busy={false}
            onNo={() => {
              question.resolve(false);
              setQuestion(undefined);
            }}
            onYes={() => {
              question.resolve(true);
              setQuestion(undefined);
            }}
          />
        ) : (
          <>
            <div className="field">
              <label className="check">
                <input type="radio" checked={mode === "base"} onChange={() => setMode("base")} />
                <span>Create Based on Current Filament</span>
              </label>
              <label className="check">
                <input type="radio" checked={mode === "copy"} onChange={() => setMode("copy")} />
                <span>Copy Current Filament Preset</span>
              </label>
            </div>
            {mode === "base" ? (
              <>
                <label className="field">
                  <span>Filament Preset</span>
                  <select
                    aria-label="Filament Preset"
                    value={selectedBase?.label ?? ""}
                    onChange={(event) => chooseBase(baseChoices.find((choice) => choice.label === event.target.value))}
                  >
                    <option value="">Select Filament Preset</option>
                    {baseChoices.map((choice) => (
                      <option key={choice.label} value={choice.label}>
                        {choice.label}
                      </option>
                    ))}
                  </select>
                </label>
                <div role="group" aria-label="Printer presets" className="field">
                  {rows.map((row, index) => {
                    const key = `${row.printer}|${row.preset}`;
                    return (
                      <label key={`${key}|${index}`} className="check">
                        <input
                          type="checkbox"
                          checked={key in checkedRows}
                          onChange={(event) => {
                            const next = { ...checkedRows };
                            if (event.target.checked) next[key] = row;
                            else delete next[key];
                            setCheckedRows(next);
                          }}
                        />
                        <span>{row.printer}</span>
                      </label>
                    );
                  })}
                </div>
              </>
            ) : (
              <div className="field">
                {byPrinter.map((entry) => {
                  const current = machineChoice[entry.printer] ?? { checked: false, preset: "" };
                  return (
                    <div key={entry.printer} className="field">
                      <span>{entry.printer}</span>
                      <label className="check">
                        <input
                          type="checkbox"
                          aria-label={`Use ${entry.printer}`}
                          checked={current.checked}
                          onChange={(event) =>
                            setMachineChoice({
                              ...machineChoice,
                              [entry.printer]: { ...current, checked: event.target.checked },
                            })
                          }
                        />
                        <select
                          aria-label={`Preset for ${entry.printer}`}
                          value={current.preset}
                          onChange={(event) =>
                            setMachineChoice({
                              ...machineChoice,
                              [entry.printer]: { checked: true, preset: event.target.value },
                            })
                          }
                        >
                          <option value="">Select filament preset</option>
                          {entry.presets.map((preset) => (
                            <option key={preset} value={preset}>
                              {preset}
                            </option>
                          ))}
                        </select>
                      </label>
                    </div>
                  );
                })}
              </div>
            )}
          </>
        )}
      </div>
      <footer className="dialog-footer">
        <button type="button" className="button" disabled={busy} onClick={() => dialog.current!.close()}>
          Cancel
        </button>
        <button type="button" className="button primary" disabled={busy} onClick={() => void submit()}>
          Create
        </button>
      </footer>
    </dialog>
  );
}
