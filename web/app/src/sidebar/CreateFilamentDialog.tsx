import { useEffect, useRef, useState } from "react";
import type { FilamentCloneSource, FilamentCreateChoices, PrinterPresetRow } from "@ares-slicer/wasm";
import { DialogHeader } from "../shell/DialogHeader";
import { commitCreatedPresets } from "../state/presetBatch";
import { presetCatalog } from "../state/presetCatalog";
import { updateCompatible } from "../state/presets";
import { FilamentCreatedDialog, localTimestamp } from "./createFilamentDialogParts";
import {
  AliasPromptBox,
  type AliasPrompt,
  type OverwritePrompt,
  OverwritePromptBox,
  runAliasConfirmation,
} from "./createFilamentPrompts";

export function CreateFilamentDialog({ onClose, onCreated }: { onClose: () => void; onCreated?: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [vendor, setVendor] = useState("");
  const [customVendor, setCustomVendor] = useState(false);
  const [customName, setCustomName] = useState("");
  const [filamentType, setFilamentType] = useState("");
  const [serial, setSerial] = useState("");
  const [choices, setChoices] = useState<FilamentCreateChoices>();
  const [types, setTypes] = useState<string[]>([]);
  const [mode, setMode] = useState<"base" | "copy">("base");
  const [baseId, setBaseId] = useState("");
  const [checkedRows, setCheckedRows] = useState<Record<string, PrinterPresetRow>>({});
  const [machineChoice, setMachineChoice] = useState<Record<string, { checked: boolean; preset: string }>>({});
  const [error, setError] = useState<string>();
  const [busy, setBusy] = useState(false);
  const [aliasPrompt, setAliasPrompt] = useState<AliasPrompt>();
  const [overwritePrompt, setOverwritePrompt] = useState<OverwritePrompt>();
  const [created, setCreated] = useState(false);

  useEffect(() => {
    dialog.current!.showModal();
    void presetCatalog()
      .then((catalog) => catalog.filamentCreateChoices(""))
      .then((result) => setTypes(result.types));
  }, []);

  useEffect(() => {
    if (!filamentType) return;
    let stale = false;
    void presetCatalog()
      .then((catalog) => catalog.filamentCreateChoices(filamentType))
      .then((result) => {
        if (!stale) setChoices(result);
      });
    return () => {
      stale = true;
    };
  }, [filamentType]);

  const baseChoices = choices?.base ?? [];
  const selectedBase = baseChoices.find((choice) => choice.filament_id === baseId);
  const rows = selectedBase?.printers ?? [];
  const sources = (): FilamentCloneSource[] => {
    if (mode === "base") {
      return Object.values(checkedRows).map((row) => ({ preset: row.preset, compatible_printer: row.printer }));
    }
    return Object.entries(machineChoice)
      .filter(([, value]) => value.checked && value.preset)
      .map(([printer, value]) => ({ preset: value.preset, compatible_printer: printer }));
  };

  async function create(skipAlias = false) {
    setError(undefined);
    setBusy(true);
    try {
      const catalog = await presetCatalog();
      const plan = await catalog.filamentCreatePlan({
        vendor: customVendor ? customName : vendor,
        custom_vendor: customVendor,
        filament_type: filamentType,
        serial,
        has_selection: sources().length > 0,
      });
      if (plan.alias_exists && !skipAlias) {
        const id = await catalog.filamentCreateId(plan.preset_name, localTimestamp());
        setAliasPrompt({ presetName: plan.preset_name, id, sources: sources() });
        setBusy(false);
        return;
      }
      const id = await catalog.filamentCreateId(plan.preset_name, localTimestamp());
      const run = async (force: boolean) => {
        const result = await catalog.cloneFilamentPresets({
          sources: sources(),
          name: plan.preset_name,
          filament_id: id,
          vendor: plan.vendor,
          filament_type: plan.filament_type,
          force_rewritten: force,
        });
        if (result.presets.length === 0 && result.failures.length > 0 && !force) {
          setOverwritePrompt({
            message: `Some existing presets have failed to be created, as follows:\n${result.failures.join("\n")}\nDo you want to rewrite it?`,
            retry: () => run(true),
          });
          setBusy(false);
          return;
        }
        await commitCreatedPresets(
          result.presets.map((preset) => ({
            kind: preset.kind,
            name: preset.name,
            document: preset.document,
          })),
          force,
        );
        await updateCompatible();
        setAliasPrompt(undefined);
        setOverwritePrompt(undefined);
        setCreated(true);
        setBusy(false);
      };
      await run(false);
    } catch (cause) {
      setError((cause as Error).message);
      setBusy(false);
    }
  }

  if (created) return <FilamentCreatedDialog onClose={onClose} onCreated={onCreated} />;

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
              disabled={busy}
              onChange={(event) => setCustomName(event.target.value)}
            />
          ) : (
            <select
              aria-label="Vendor"
              value={vendor}
              disabled={busy}
              onChange={(event) => setVendor(event.target.value)}
            >
              <option value="">Select Vendor</option>
              <option value="Acme">Acme</option>
              <option value="3Dgenius">3Dgenius</option>
              <option value="Snapmaker">Snapmaker</option>
              <option value="Generic">Generic</option>
            </select>
          )}
          <label className="option-check-target">
            <input
              type="checkbox"
              checked={customVendor}
              disabled={busy}
              onChange={(event) => setCustomVendor(event.target.checked)}
            />
            <span>Can't find vendor I want</span>
          </label>
        </label>
        <label className="field">
          <span>Type</span>
          <select
            aria-label="Type"
            value={filamentType}
            disabled={busy}
            onChange={(event) => setFilamentType(event.target.value)}
          >
            <option value="">Select Type</option>
            {types.map((type) => (
              <option key={type} value={type}>
                {type}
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
            disabled={busy}
            onChange={(event) => setSerial(event.target.value)}
          />
        </label>
        <h3>Add Filament Preset under this filament</h3>
        <div className="option-radio-group">
          <label className="option-check-target">
            <input
              type="radio"
              name="create-filament-mode"
              checked={mode === "base"}
              disabled={busy}
              onChange={() => {
                setMode("base");
                setBaseId("");
                setCheckedRows({});
                setMachineChoice({});
              }}
            />
            <span>Create Based on Current Filament</span>
          </label>
          <label className="option-check-target">
            <input
              type="radio"
              name="create-filament-mode"
              checked={mode === "copy"}
              disabled={busy}
              onChange={() => {
                setMode("copy");
                setCheckedRows({});
                setMachineChoice({});
              }}
            />
            <span>Copy Current Filament Preset </span>
          </label>
        </div>
        {mode === "base" && (
          <>
            <label className="field">
              <span>Filament Preset</span>
              <select
                aria-label="Filament Preset"
                value={baseId}
                disabled={busy}
                onChange={(event) => setBaseId(event.target.value)}
              >
                <option value="">Select Filament Preset</option>
                {baseChoices.map((choice) => (
                  <option key={choice.filament_id} value={choice.filament_id}>
                    {choice.label}
                  </option>
                ))}
              </select>
            </label>
            <p>We could create the filament presets for your following printer:</p>
            <div role="group" aria-label="Printer presets">
              {rows.map((row) => {
                const key = `${row.printer}|${row.preset}`;
                return (
                  <label key={key} className="option-check-target">
                    <input
                      type="checkbox"
                      checked={key in checkedRows}
                      disabled={busy}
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
        )}
        {mode === "copy" && (
          <>
            <p>
              {
                'We would rename the presets as "Vendor Type Serial @printer you selected".\nTo add preset for more printers, please go to printer selection'
              }
            </p>
            <div role="group" aria-label="Printer filament presets">
              {(choices?.by_printer ?? []).map((entry) => {
                const value = machineChoice[entry.printer] ?? { checked: false, preset: entry.presets[0] ?? "" };
                return (
                  <div key={entry.printer} className="field">
                    <label className="option-check-target">
                      <input
                        type="checkbox"
                        aria-label={entry.printer}
                        checked={value.checked}
                        disabled={busy}
                        onChange={(event) =>
                          setMachineChoice({
                            ...machineChoice,
                            [entry.printer]: { ...value, checked: event.target.checked },
                          })
                        }
                      />
                      <span>{entry.printer}</span>
                    </label>
                    <select
                      aria-label={`Select filament preset for ${entry.printer}`}
                      value={value.preset}
                      disabled={busy}
                      onChange={(event) =>
                        setMachineChoice({
                          ...machineChoice,
                          [entry.printer]: { checked: true, preset: event.target.value },
                        })
                      }
                    >
                      {entry.presets.map((preset) => (
                        <option key={preset} value={preset}>
                          {preset}
                        </option>
                      ))}
                    </select>
                  </div>
                );
              })}
            </div>
          </>
        )}
        {error && <p role="alert">{error}</p>}
        {aliasPrompt && (
          <AliasPromptBox
            prompt={aliasPrompt}
            busy={busy}
            onNo={() => setAliasPrompt(undefined)}
            onYes={() => {
              const prompt = aliasPrompt;
              setAliasPrompt(undefined);
              void runAliasConfirmation(
                prompt,
                { vendor, customVendor, customName, filamentType, serial },
                { setBusy, setError, setOverwritePrompt, setCreated },
              );
            }}
          />
        )}
        {overwritePrompt && (
          <OverwritePromptBox prompt={overwritePrompt} busy={busy} onNo={() => setOverwritePrompt(undefined)} />
        )}
      </div>
      <footer className="dialog-footer">
        <button type="button" className="button" disabled={busy} onClick={() => dialog.current!.close()}>
          Cancel
        </button>
        <button type="button" className="button primary" disabled={busy} onClick={() => void create()}>
          Create
        </button>
      </footer>
    </dialog>
  );
}
