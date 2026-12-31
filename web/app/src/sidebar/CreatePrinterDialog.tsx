import { useEffect, useRef, useState } from "react";
import type {
  CompatiblePresets,
  PrinterCreateChoices,
  PrinterCreateInput,
  PrinterCreateOptions,
  PrinterCreatePlan,
  PrinterPage2Choices,
} from "@ares-slicer/wasm";
import { DialogHeader } from "../shell/DialogHeader";
import { commitCreatedPresets } from "../state/presetBatch";
import { presetCatalog } from "../state/presetCatalog";
import { selectCreatedPrinter, selectPrinter, updateCompatible } from "../state/presets";
import { useApp } from "../state/store";
import { localTimestamp } from "./createFilamentFlow";
import { QuestionBox } from "./createFilamentPrompts";

type Page = "first" | "second" | "success";

function Success({ onClose, onPrinterSetting }: { onClose: () => void; onPrinterSetting: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => dialog.current!.showModal(), []);
  const finish = () => {
    dialog.current?.close();
    onClose();
  };
  return (
    <dialog ref={dialog} className="dialog" aria-labelledby="printer-success-title">
      <DialogHeader id="printer-success-title" title="Printer Created Successfully" close={finish} />
      <div className="dialog-body">
        <p className="success-title">Printer Created</p>
        <p className="success-text">Please go to printer settings to edit your presets</p>
      </div>
      <footer className="dialog-footer">
        <button type="button" className="button" onClick={finish}>
          Cancel
        </button>
        <button type="button" className="button primary" onClick={onPrinterSetting}>
          Printer Setting
        </button>
      </footer>
    </dialog>
  );
}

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
  const [page, setPage] = useState<Page>("first");
  const [options, setOptions] = useState<PrinterCreateOptions>();
  const [choices, setChoices] = useState<PrinterCreateChoices>();
  const [createNozzle, setCreateNozzle] = useState(initialNozzle);
  const [vendor, setVendor] = useState("");
  const [model, setModel] = useState("");
  const [sourcePrinter, setSourcePrinter] = useState("");
  const [nozzle, setNozzle] = useState("0.4");
  const [bedX, setBedX] = useState("200");
  const [bedY, setBedY] = useState("200");
  const [originX, setOriginX] = useState("0");
  const [originY, setOriginY] = useState("0");
  const [maxHeight, setMaxHeight] = useState("200");
  const [plan, setPlan] = useState<PrinterCreatePlan>();
  const [basePrinter, setBasePrinter] = useState("");
  const [page2Vendor, setPage2Vendor] = useState("");
  const [page2Model, setPage2Model] = useState("");
  const [page2Choices, setPage2Choices] = useState<PrinterPage2Choices>();
  const [template, setTemplate] = useState(false);
  const [compatible, setCompatible] = useState<CompatiblePresets>();
  const [filaments, setFilaments] = useState<string[]>([]);
  const [processes, setProcesses] = useState<string[]>([]);
  const [error, setError] = useState<string>();
  const [busy, setBusy] = useState(false);
  const [question, setQuestion] = useState<{ message: string; noLabel?: string; resolve: (yes: boolean) => void }>();
  const rewritten = useRef(false);
  const [customModel, setCustomModel] = useState(false);
  const [customVendorName, setCustomVendorName] = useState("");
  const [customModelName, setCustomModelName] = useState("");
  const [customNozzle, setCustomNozzle] = useState(false);
  const [customNozzleValue, setCustomNozzleValue] = useState("");
  const [blockedKeys, setBlockedKeys] = useState<number[]>([]);

  useEffect(() => {
    dialog.current!.showModal();
    void presetCatalog()
      .then((catalog) =>
        Promise.all([
          catalog.printerCreateOptions(),
          catalog.printerCreateChoices(),
          catalog.filamentCreateChoices("", []),
        ]),
      )
      .then(([opts, list, filament]) => {
        setBlockedKeys(filament.blocked_keys);
        setOptions(opts);
        setChoices(list);
        setBedX(opts.bed_x);
        setBedY(opts.bed_y);
        setOriginX(opts.origin_x);
        setOriginY(opts.origin_y);
        setMaxHeight(opts.max_height);
        const first = list.printers.find((entry) => entry.root) ?? list.printers[0];
        if (first) setSourcePrinter(first.name);
      })
      .catch((cause: unknown) => setError((cause as Error).message));
  }, []);

  function input(): PrinterCreateInput {
    return {
      create_nozzle: createNozzle,
      vendor: customModel ? customVendorName : vendor,
      model: customModel ? customModelName : model,
      source_printer: sourcePrinter,
      nozzle: customNozzle ? customNozzleValue : nozzle,
      bed_x: bedX,
      bed_y: bedY,
      origin_x: originX,
      origin_y: originY,
      max_height: maxHeight,
    };
  }

  function ask(message: string, noLabel = "No") {
    return new Promise<boolean>((resolve) =>
      setQuestion({
        message,
        noLabel,
        resolve: (yes) => {
          setQuestion(undefined);
          resolve(yes);
        },
      }),
    );
  }

  async function next() {
    setError(undefined);
    setBusy(true);
    try {
      const catalog = await presetCatalog();
      const result = await catalog.printerCreatePlan(input());
      if (result.system_preset) {
        if (await ask(result.system_preset.message)) {
          await selectPrinter(result.system_preset.preset, undefined, true);
          dialog.current?.close();
          onClose();
          return;
        }
        setError(undefined);
        return;
      }
      setPlan(result);
      const base = choices?.printers.find((entry) => entry.name === sourcePrinter) ?? choices?.printers[0];
      setPage("second");
      if (base) {
        setBasePrinter((current) => current || base.name);
        const current = choices?.printers.find((entry) => entry.name === (sourcePrinter || base.name));
        setTemplate(current?.default_template ?? base.default_template);
      }
    } catch (cause) {
      setError((cause as Error).message);
    } finally {
      setBusy(false);
    }
  }

  useEffect(() => {
    if (page !== "second") return;
    let stale = false;
    void presetCatalog()
      .then((catalog) => catalog.printerPage2Choices(page2Vendor || null, basePrinter || null, Number(nozzle)))
      .then((result) => {
        if (stale) return;
        setPage2Choices(result);
        if (!page2Vendor && result.vendors.length > 0) setPage2Vendor(result.vendors[0]);
      });
    return () => {
      stale = true;
    };
  }, [page, basePrinter, page2Vendor, nozzle]);

  useEffect(() => {
    if (page !== "second" || !basePrinter) return;
    let stale = false;
    void presetCatalog()
      .then((catalog) => catalog.printerPage2Presets(basePrinter, template))
      .then((result) => {
        if (stale) return;
        setCompatible({
          processes: result.processes,
          filaments: result.filaments,
          diagnostics: [],
          missing_parents: [],
        });
      });
    return () => {
      stale = true;
    };
  }, [page, basePrinter, template]);

  const baseInfo = choices?.printers.find((entry) => entry.name === basePrinter);
  const templateDisabled = Boolean(baseInfo && !baseInfo.template_allowed);
  const availableFilaments = template ? (choices?.template_filaments ?? []) : (compatible?.filaments ?? []);
  const availableProcesses = template ? (choices?.template_processes ?? []) : (compatible?.processes ?? []);

  async function create() {
    if (!plan) return;
    setError(undefined);
    setBusy(true);
    try {
      const catalog = await presetCatalog();
      const printerName = plan.printer_name;
      if (!rewritten.current && (await catalog.printerCreateNameExists(printerName))) {
        if (!(await ask(await catalog.printerCreateMessage("name_exists"), "Cancel"))) return;
        rewritten.current = true;
      }
      if (filaments.length === 0) {
        const filamentExists = (
          await Promise.all(
            availableFilaments.map(async (source) => {
              const prefix = source.split(" @")[0];
              return catalog.presetNameTaken("filament", `${prefix} @ ${printerName}`);
            }),
          )
        ).some(Boolean);
        if (!filamentExists) {
          setError(await catalog.printerCreateMessage("missing_filament"));
          return;
        }
      }
      if (processes.length === 0) {
        const processExists = (
          await Promise.all(
            availableProcesses.map(async (source) => {
              const prefix = source.split(" @")[0];
              return catalog.processNameTaken(`${prefix} @${printerName}`);
            }),
          )
        ).some(Boolean);
        if (!processExists) {
          setError(await catalog.printerCreateMessage("missing_process"));
          return;
        }
      }
      let forceFilament = false;
      let forceProcess = false;
      for (;;) {
        const result = await catalog.createPrinterPresets({
          input: { ...input(), source_printer: basePrinter || sourcePrinter },
          filament_sources: filaments,
          process_sources: processes,
          process_template: template,
          force_rewritten: rewritten.current,
          force_filament: forceFilament,
          force_process: forceProcess,
          timestamp: localTimestamp(),
        });
        if (result.printer_failures.length > 0 && !rewritten.current) {
          if (!(await ask(await catalog.printerCreateMessage("name_exists"), "Cancel"))) return;
          rewritten.current = true;
          continue;
        }
        if (result.filament_failures.length > 0 && !forceFilament && !rewritten.current) {
          if (!(await ask(await catalog.printerCreateMessage("filament_failed", result.filament_failures)))) return;
          forceFilament = true;
          continue;
        }
        if (result.process_failures.length > 0 && !forceProcess && !rewritten.current) {
          if (!(await ask(await catalog.printerCreateMessage("process_failed", result.process_failures)))) return;
          forceProcess = true;
          continue;
        }
        if (result.presets.length === 0) throw new Error("No presets were created.");
        await commitCreatedPresets(
          result.presets.map((preset) => ({ kind: preset.kind, name: preset.name, document: preset.document })),
          true,
        );
        const current = useApp.getState().presetSelection;
        const stored = current
          ? {
              process: current.process,
              filaments: current.filaments,
              bedType: current.bedType,
              filamentColours: current.filamentProject?.filament_colour,
              filamentMultiColours: current.filamentProject?.filament_multi_colour,
              filamentColourTypes: current.filamentProject?.filament_colour_type,
              flushVolumesMatrix: current.filamentProject?.flush_volumes_matrix,
              flushVolumesVector: current.filamentProject?.flush_volumes_vector,
              flushMultiplier: current.filamentProject?.flush_multiplier,
            }
          : undefined;
        await selectCreatedPrinter(printerName, stored);
        await updateCompatible();
        setPage("success");
        break;
      }
    } catch (cause) {
      setError((cause as Error).message);
    } finally {
      setBusy(false);
    }
  }

  function toggle(list: string[], setList: (next: string[]) => void, value: string, on: boolean) {
    setList(on ? [...new Set([...list, value])] : list.filter((item) => item !== value));
  }

  if (page === "success") return <Success onClose={onClose} onPrinterSetting={onPrinterSetting} />;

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
      <DialogHeader
        id="create-printer-title"
        title="Create Printer/Nozzle"
        close={busy ? undefined : () => dialog.current!.close()}
      />
      <div className="dialog-body">
        {page === "first" ? (
          <>
            <div className="field" role="radiogroup" aria-label="Create type">
              <label className="check">
                <input type="radio" checked={!createNozzle} onChange={() => setCreateNozzle(false)} />
                <span>Create Printer</span>
              </label>
              <label className="check">
                <input type="radio" checked={createNozzle} onChange={() => setCreateNozzle(true)} />
                <span>Create Nozzle for Existing Printer</span>
              </label>
            </div>
            {!createNozzle && (
              <label className="check">
                <input
                  type="checkbox"
                  aria-label="Can't find my printer model"
                  checked={customModel}
                  onChange={(event) => setCustomModel(event.target.checked)}
                />
                <span>Can't find my printer model</span>
              </label>
            )}
            {createNozzle ? (
              <label className="field">
                <span>Printer</span>
                <select
                  aria-label="Printer"
                  value={sourcePrinter}
                  onChange={(event) => setSourcePrinter(event.target.value)}
                >
                  <option value="">Select Printer</option>
                  {(choices?.nozzle_models ?? []).map((modelName) => {
                    const entry = choices?.printers.find(
                      (candidate) => candidate.model === modelName && candidate.root,
                    );
                    return (
                      <option key={modelName} value={entry?.name ?? modelName}>
                        {modelName}
                      </option>
                    );
                  })}
                </select>
              </label>
            ) : customModel ? (
              <>
                <label className="field">
                  <span>Input Custom Vendor</span>
                  <input
                    aria-label="Input Custom Vendor"
                    value={customVendorName}
                    onKeyDown={(event) => {
                      const code = event.key === "Enter" ? 13 : event.key.length === 1 ? event.key.charCodeAt(0) : 0;
                      if (code && blockedKeys.includes(code)) event.preventDefault();
                    }}
                    onChange={(event) => setCustomVendorName(event.target.value)}
                  />
                </label>
                <label className="field">
                  <span>Input Custom Model</span>
                  <input
                    aria-label="Input Custom Model"
                    value={customModelName}
                    onKeyDown={(event) => {
                      const code = event.key === "Enter" ? 13 : event.key.length === 1 ? event.key.charCodeAt(0) : 0;
                      if (code && blockedKeys.includes(code)) event.preventDefault();
                    }}
                    onChange={(event) => setCustomModelName(event.target.value)}
                  />
                </label>
              </>
            ) : (
              <>
                <label className="field">
                  <span>Vendor</span>
                  <select
                    aria-label="Printer Vendor"
                    value={vendor}
                    onChange={(event) => setVendor(event.target.value)}
                  >
                    <option value="">Select Vendor</option>
                    {(options?.vendors ?? []).map((name) => (
                      <option key={name} value={name}>
                        {name}
                      </option>
                    ))}
                  </select>
                </label>
                <label className="field">
                  <span>Model</span>
                  <select aria-label="Printer Model" value={model} onChange={(event) => setModel(event.target.value)}>
                    <option value="">Select Model</option>
                    {(options?.models.find(([name]) => name === vendor)?.[1] ?? []).map((name) => (
                      <option key={name} value={name}>
                        {name}
                      </option>
                    ))}
                  </select>
                </label>
              </>
            )}
            <label className="field">
              <span>Nozzle Diameter</span>
              {customNozzle ? (
                <input
                  aria-label="Input Custom Nozzle Diameter"
                  value={customNozzleValue}
                  onKeyDown={(event) => {
                    const code = event.key === "Enter" ? 13 : event.key.length === 1 ? event.key.charCodeAt(0) : 0;
                    if (code && code !== 44 && code !== 46 && blockedKeys.includes(code)) event.preventDefault();
                  }}
                  onChange={(event) => setCustomNozzleValue(event.target.value)}
                />
              ) : (
                <select aria-label="Nozzle Diameter" value={nozzle} onChange={(event) => setNozzle(event.target.value)}>
                  {(options?.nozzles ?? []).map((name) => (
                    <option key={name} value={name}>
                      {name} mm
                    </option>
                  ))}
                </select>
              )}
              <label className="check">
                <input
                  type="checkbox"
                  aria-label="Can't find my nozzle diameter"
                  checked={customNozzle}
                  onChange={(event) => setCustomNozzle(event.target.checked)}
                />
                <span>Can't find my nozzle diameter</span>
              </label>
            </label>
            {!createNozzle && (
              <>
                <label className="field">
                  <span>Bed Size X</span>
                  <input aria-label="Bed Size X" value={bedX} onChange={(event) => setBedX(event.target.value)} />
                </label>
                <label className="field">
                  <span>Bed Size Y</span>
                  <input aria-label="Bed Size Y" value={bedY} onChange={(event) => setBedY(event.target.value)} />
                </label>
                <label className="field">
                  <span>Origin X</span>
                  <input aria-label="Origin X" value={originX} onChange={(event) => setOriginX(event.target.value)} />
                </label>
                <label className="field">
                  <span>Origin Y</span>
                  <input aria-label="Origin Y" value={originY} onChange={(event) => setOriginY(event.target.value)} />
                </label>
                <label className="field">
                  <span>Max Print Height</span>
                  <input
                    aria-label="Max Print Height"
                    value={maxHeight}
                    onChange={(event) => setMaxHeight(event.target.value)}
                  />
                </label>
              </>
            )}
          </>
        ) : (
          <>
            <div className="field">
              <span>Printer Preset</span>
              <label className="field">
                <span>Select Vendor</span>
                <select
                  aria-label="Printer Preset Vendor"
                  value={page2Vendor}
                  onChange={(event) => {
                    setPage2Vendor(event.target.value);
                    rewritten.current = false;
                  }}
                >
                  <option value="">Select Vendor</option>
                  {(page2Choices?.vendors ?? []).map((name) => (
                    <option key={name} value={name}>
                      {name}
                    </option>
                  ))}
                </select>
              </label>
              <label className="field">
                <span>Select Model</span>
                <select
                  aria-label="Printer Preset Model"
                  value={page2Model}
                  onChange={(event) => {
                    setPage2Model(event.target.value);
                    const chosen = page2Choices?.models.find((entry) => entry.label === event.target.value);
                    setCompatible(undefined);
                    setFilaments([]);
                    setProcesses([]);
                    if (chosen) {
                      setBasePrinter(chosen.preset);
                      rewritten.current = false;
                      const selected = choices?.printers.find((entry) => entry.name === chosen.preset);
                      setTemplate(Boolean(selected?.default_template));
                    }
                  }}
                >
                  <option value="">Select Model</option>
                  {(page2Choices?.models ?? []).map((entry) => (
                    <option key={entry.label} value={entry.label}>
                      {entry.label}
                    </option>
                  ))}
                </select>
              </label>
            </div>
            <div className="field" role="radiogroup" aria-label="Presets">
              <span>Presets</span>
              <label className="check">
                <input
                  type="radio"
                  checked={template}
                  disabled={templateDisabled}
                  onClick={() => {
                    if (!templateDisabled) {
                      setTemplate(true);
                      setFilaments([]);
                      setProcesses([]);
                    }
                  }}
                  readOnly
                />
                <span>Create from Template</span>
              </label>
              <label className="check">
                <input
                  type="radio"
                  checked={!template}
                  onClick={() => {
                    setTemplate(false);
                    setFilaments([]);
                    setProcesses([]);
                  }}
                  readOnly
                />
                <span>Create Based on Current Printer</span>
              </label>
            </div>
            {plan && <p>Printer name: {plan.printer_name}</p>}
            <fieldset className="field">
              <legend>Filament Preset Template</legend>
              <button type="button" className="button" onClick={() => setFilaments(availableFilaments)}>
                Select All
              </button>
              <button type="button" className="button" onClick={() => setFilaments([])}>
                Deselect All
              </button>
              {availableFilaments.map((name) => (
                <label key={name} className="check">
                  <input
                    type="checkbox"
                    checked={filaments.includes(name)}
                    onChange={(event) => toggle(filaments, setFilaments, name, event.target.checked)}
                  />
                  <span>{name}</span>
                </label>
              ))}
            </fieldset>
            <fieldset className="field">
              <legend>Process Preset Template</legend>
              <button type="button" className="button" onClick={() => setProcesses(availableProcesses)}>
                Select All
              </button>
              <button type="button" className="button" onClick={() => setProcesses([])}>
                Deselect All
              </button>
              {availableProcesses.map((name) => (
                <label key={name} className="check">
                  <input
                    type="checkbox"
                    checked={processes.includes(name)}
                    onChange={(event) => toggle(processes, setProcesses, name, event.target.checked)}
                  />
                  <span>{name}</span>
                </label>
              ))}
            </fieldset>
            {question && (
              <QuestionBox
                message={question.message}
                busy={false}
                noLabel={question.noLabel}
                onNo={() => question.resolve(false)}
                onYes={() => question.resolve(true)}
              />
            )}
          </>
        )}
        {error && <p role="alert">{error}</p>}
        {page === "first" && question && (
          <QuestionBox
            message={question.message}
            busy={false}
            noLabel={question.noLabel}
            onNo={() => question.resolve(false)}
            onYes={() => question.resolve(true)}
          />
        )}
      </div>
      <footer className="dialog-footer">
        <button type="button" className="button" disabled={busy} onClick={() => dialog.current!.close()}>
          Cancel
        </button>
        {page === "second" && (
          <button type="button" className="button" disabled={busy} onClick={() => setPage("first")}>
            Return
          </button>
        )}
        {page === "first" ? (
          <button type="button" className="button primary" disabled={busy} onClick={() => void next()}>
            OK
          </button>
        ) : (
          <button type="button" className="button primary" disabled={busy} onClick={() => void create()}>
            Create
          </button>
        )}
      </footer>
    </dialog>
  );
}
