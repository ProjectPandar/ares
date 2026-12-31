import { useEffect, useRef, useState, type RefObject } from "react";
import type {
  CompatiblePresets,
  PrinterCreateChoices,
  PrinterCreateInput,
  PrinterCreateOptions,
  PrinterCreatePlan,
  PrinterPage2Choices,
} from "@ares-slicer/wasm";
import { commitCreatedPresets } from "../../state/presetBatch";
import { presetCatalog } from "../../state/presetCatalog";
import { exportedProject, projectFilamentState } from "../../state/presetPersistence";
import { selectCreatedPrinter, selectPrinter } from "../../state/presets";
import { useApp } from "../../state/store";
import { localTimestamp } from "../createFilamentFlow";

type Page = "first" | "second" | "success";

export function useCreatePrinter(
  initialNozzle: boolean,
  onClose: () => void,
  dialog: RefObject<HTMLDialogElement | null>,
) {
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
  }, [dialog]);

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
      })
      .catch((cause: unknown) => {
        if (!stale) setError((cause as Error).message);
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
      })
      .catch((cause: unknown) => {
        if (!stale) setError((cause as Error).message);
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
        const scene = useApp.getState().scene;
        const project = current?.filamentProject ?? projectFilamentState(scene?.settings ?? null);
        const stored = current
          ? {
              process: current.process,
              filaments: current.filaments,
              bedType: current.bedType,
              ...exportedProject(project),
            }
          : undefined;
        await selectCreatedPrinter(printerName, stored);
        setPage("success");
        break;
      }
    } catch (cause) {
      setError((cause as Error).message);
    } finally {
      setBusy(false);
    }
  }

  const resetRewritten = () => {
    rewritten.current = false;
  };

  function toggle(list: string[], setList: (next: string[]) => void, value: string, on: boolean) {
    setList(on ? [...new Set([...list, value])] : list.filter((item) => item !== value));
  }
  return {
    page,
    setPage,
    options,
    choices,
    createNozzle,
    setCreateNozzle,
    vendor,
    setVendor,
    model,
    setModel,
    sourcePrinter,
    setSourcePrinter,
    nozzle,
    setNozzle,
    bedX,
    setBedX,
    bedY,
    setBedY,
    originX,
    setOriginX,
    originY,
    setOriginY,
    maxHeight,
    setMaxHeight,
    plan,
    basePrinter,
    setBasePrinter,
    page2Vendor,
    setPage2Vendor,
    page2Model,
    setPage2Model,
    page2Choices,
    template,
    setTemplate,
    compatible,
    setCompatible,
    filaments,
    setFilaments,
    processes,
    setProcesses,
    error,
    busy,
    question,
    rewritten,
    customModel,
    setCustomModel,
    customVendorName,
    setCustomVendorName,
    customModelName,
    setCustomModelName,
    customNozzle,
    setCustomNozzle,
    customNozzleValue,
    setCustomNozzleValue,
    blockedKeys,
    availableFilaments,
    availableProcesses,
    templateDisabled,
    next,
    create,
    toggle,
    resetRewritten,
  };
}

export type CreatePrinterState = ReturnType<typeof useCreatePrinter>;
