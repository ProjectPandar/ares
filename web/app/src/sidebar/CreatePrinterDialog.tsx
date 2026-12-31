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
import { selectPrinter, updateCompatible } from "../state/presets";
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
  const [question, setQuestion] = useState<{ message: string; resolve: (yes: boolean) => void }>();
  const [rewritten, setRewritten] = useState(false);
  const [forceFilament, setForceFilament] = useState(false);
  const [forceProcess, setForceProcess] = useState(false);
  const [customModel, setCustomModel] = useState(false);
  const [customVendorName] = useState("");
  const [customModelName] = useState("");
  const [customNozzle, setCustomNozzle] = useState(false);
  const [customNozzleValue, setCustomNozzleValue] = useState("");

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
      .then(([opts, list]) => {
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

  async function next() {
    setError(undefined);
    setBusy(true);
    try {
      const catalog = await presetCatalog();
      const result = await catalog.printerCreatePlan(input());
      setPlan(result);
      const base = choices?.printers.find((entry) => entry.name === sourcePrinter) ?? choices?.printers[0];
      setPage("second");
      if (base) {
        setBasePrinter((current) => current || base.name);
        const current = choices?.printers.find((entry) => entry.name === (sourcePrinter || base.name));
        setTemplate(current?.default_template ?? base.default_template);
      }
    } catch (cause) {
      const message = (cause as Error).message;
      if (message.startsWith("The system preset does not allow creation.")) {
        const proceed = await new Promise<boolean>((resolve) =>
          setQuestion({
            message,
            resolve: (yes) => {
              setQuestion(undefined);
              resolve(yes);
            },
          }),
        );
        if (proceed) {
          const existing = message.split("\n").at(-1) ?? "";
          if (existing) await selectPrinter(existing, undefined, true);
          dialog.current?.close();
          onClose();
          return;
        }
        setError(undefined);
        return;
      }
      setError(message);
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
      if (!rewritten && (await catalog.printerCreateNameExists(printerName))) {
        const message = await catalog.printerCreateMessage("name_exists");
        const proceed = await new Promise<boolean>((resolve) =>
          setQuestion({
            message,
            resolve: (yes) => {
              setQuestion(undefined);
              resolve(yes);
            },
          }),
        );
        if (!proceed) return;
        setRewritten(true);
      }
      const filamentExists = (
        await Promise.all(
          availableFilaments.map(async (source) => {
            const prefix = source.split(" @")[0];
            return catalog.presetNameTaken("filament", `${prefix} @ ${printerName}`);
          }),
        )
      ).some(Boolean);
      if (filaments.length === 0 && !filamentExists) {
        setError(await catalog.printerCreateMessage("missing_filament"));
        return;
      }
      const processExists = (
        await Promise.all(
          availableProcesses.map(async (source) => {
            const prefix = source.split(" @")[0];
            return catalog.processNameTaken(`${prefix} @${printerName}`);
          }),
        )
      ).some(Boolean);
      if (processes.length === 0 && !processExists) {
        setError(await catalog.printerCreateMessage("missing_process"));
        return;
      }
      const result = await catalog.createPrinterPresets({
        input: { ...input(), source_printer: basePrinter || sourcePrinter },
        filament_sources: filaments,
        process_sources: processes,
        process_template: template,
        force_rewritten: rewritten,
        force_filament: forceFilament,
        force_process: forceProcess,
        timestamp: localTimestamp(),
      });
      if (result.filament_failures.length > 0 && !forceFilament && !rewritten) {
        const message = await catalog.printerCreateMessage("filament_failed", result.filament_failures);
        const proceed = await new Promise<boolean>((resolve) =>
          setQuestion({
            message,
            resolve: (yes) => {
              setQuestion(undefined);
              resolve(yes);
            },
          }),
        );
        if (!proceed) return;
        setForceFilament(true);
        setBusy(false);
        await create();
        return;
      }
      if (result.process_failures.length > 0 && !forceProcess && !rewritten) {
        const message = await catalog.printerCreateMessage("process_failed", result.process_failures);
        const proceed = await new Promise<boolean>((resolve) =>
          setQuestion({
            message,
            resolve: (yes) => {
              setQuestion(undefined);
              resolve(yes);
            },
          }),
        );
        if (!proceed) return;
        setForceProcess(true);
        setBusy(false);
        await create();
        return;
      }
      if (result.presets.length > 0) {
        await commitCreatedPresets(
          result.presets.map((preset) => ({ kind: preset.kind, name: preset.name, document: preset.document })),
          true,
        );
        await updateCompatible();
        await selectPrinter(printerName, undefined, true);
      }
      setPage("success");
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
            <label className="check">
              <input
                type="checkbox"
                aria-label="Can't find my printer model"
                checked={customModel}
                onChange={(event) => setCustomModel(event.target.checked)}
              />
              <span>Can't find my printer model</span>
            </label>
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
                    setRewritten(false);
                    setForceFilament(false);
                    setForceProcess(false);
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
                      setRewritten(false);
                      setForceFilament(false);
                      setForceProcess(false);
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
