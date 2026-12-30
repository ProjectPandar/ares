import { useEffect, useRef, useState } from "react";
import type {
  CompatiblePresets,
  PrinterCreateChoices,
  PrinterCreateInput,
  PrinterCreateOptions,
  PrinterCreatePlan,
} from "@ares-slicer/wasm";
import { DialogHeader } from "../shell/DialogHeader";
import { commitCreatedPresets } from "../state/presetBatch";
import { presetCatalog } from "../state/presetCatalog";
import { updateCompatible } from "../state/presets";
import { localTimestamp } from "./createFilamentFlow";
import { QuestionBox } from "./createFilamentPrompts";

type Page = "first" | "second" | "success";

function Success({ onClose }: { onClose: () => void }) {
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
        <button type="button" className="button primary" onClick={finish}>
          OK
        </button>
      </footer>
    </dialog>
  );
}

export function CreatePrinterDialog({ initialNozzle, onClose }: { initialNozzle: boolean; onClose: () => void }) {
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
  const [template, setTemplate] = useState(false);
  const [compatible, setCompatible] = useState<CompatiblePresets>();
  const [filaments, setFilaments] = useState<string[]>([]);
  const [processes, setProcesses] = useState<string[]>([]);
  const [error, setError] = useState<string>();
  const [busy, setBusy] = useState(false);
  const [question, setQuestion] = useState<{ message: string; resolve: (yes: boolean) => void }>();

  useEffect(() => {
    dialog.current!.showModal();
    void presetCatalog()
      .then((catalog) => Promise.all([catalog.printerCreateOptions(), catalog.printerCreateChoices()]))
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
      vendor,
      model,
      source_printer: sourcePrinter,
      nozzle,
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
      if (base) {
        setBasePrinter((current) => current || base.name);
        const current = choices?.printers.find((entry) => entry.name === (sourcePrinter || base.name));
        setTemplate(current?.default_template ?? base.default_template);
      }
      setPage("second");
    } catch (cause) {
      setError((cause as Error).message);
    } finally {
      setBusy(false);
    }
  }

  useEffect(() => {
    if (page !== "second" || !basePrinter) return;
    let stale = false;
    void presetCatalog()
      .then(async (catalog) => ({
        current: await catalog.filterCompatible(basePrinter),
        templates: choices,
      }))
      .then(({ current }) => {
        if (!stale) setCompatible(current);
      });
    return () => {
      stale = true;
    };
  }, [page, basePrinter, choices]);

  const baseInfo = choices?.printers.find((entry) => entry.name === basePrinter);
  const templateDisabled = Boolean(baseInfo && !baseInfo.template_allowed);
  const availableFilaments = template ? (choices?.template_filaments ?? []) : (compatible?.filaments ?? []);
  const availableProcesses = template ? (choices?.template_processes ?? []) : (compatible?.processes ?? []);

  async function create(force = false) {
    if (!plan) return;
    setError(undefined);
    setBusy(true);
    try {
      const catalog = await presetCatalog();
      const result = await catalog.createPrinterPresets({
        input: { ...input(), source_printer: basePrinter || sourcePrinter },
        filament_sources: filaments,
        process_sources: processes,
        process_template: template,
        force_rewritten: force,
        timestamp: localTimestamp(),
      });
      if (result.presets.length === 0 && result.failures.length > 0 && !force) {
        const proceed = await new Promise<boolean>((resolve) =>
          setQuestion({
            message: `Some existing presets have failed to be created, as follows:\n${result.failures.join("\n")}\nDo you want to rewrite it?`,
            resolve: (yes) => {
              setQuestion(undefined);
              resolve(yes);
            },
          }),
        );
        setBusy(false);
        if (proceed) await create(true);
        return;
      }
      await commitCreatedPresets(
        result.presets.map((preset) => ({ kind: preset.kind, name: preset.name, document: preset.document })),
        true,
      );
      await updateCompatible();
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

  if (page === "success") return <Success onClose={onClose} />;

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
                    {(options?.models[vendor] ?? []).map((name) => (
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
              <select aria-label="Nozzle Diameter" value={nozzle} onChange={(event) => setNozzle(event.target.value)}>
                {(options?.nozzles ?? []).map((name) => (
                  <option key={name} value={name}>
                    {name} mm
                  </option>
                ))}
              </select>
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
            <label className="field">
              <span>Printer Preset</span>
              <select
                aria-label="Printer Preset"
                value={basePrinter}
                onChange={(event) => {
                  setBasePrinter(event.target.value);
                  const selected = choices?.printers.find((entry) => entry.name === event.target.value);
                  setTemplate(Boolean(selected?.default_template));
                }}
              >
                {(choices?.printers ?? []).map((entry) => (
                  <option key={entry.name} value={entry.name}>
                    {entry.name}
                  </option>
                ))}
              </select>
            </label>
            <div className="field" role="radiogroup" aria-label="Base preset mode">
              <label className="check">
                <input
                  type="radio"
                  checked={template}
                  disabled={templateDisabled}
                  onChange={() => template && setTemplate(true)}
                  onClick={() => !templateDisabled && setTemplate(true)}
                />
                <span>Create from Template</span>
              </label>
              <label className="check">
                <input type="radio" checked={!template} onChange={() => setTemplate(false)} />
                <span>Create Based on Current Printer</span>
              </label>
            </div>
            {plan && <p>Printer name: {plan.printer_name}</p>}
            <fieldset className="field">
              <legend>Filament Presets</legend>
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
              <legend>Process Presets</legend>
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
      </div>
      <footer className="dialog-footer">
        <button type="button" className="button" disabled={busy} onClick={() => dialog.current!.close()}>
          Cancel
        </button>
        {page === "first" ? (
          <button type="button" className="button primary" disabled={busy} onClick={() => void next()}>
            Next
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
