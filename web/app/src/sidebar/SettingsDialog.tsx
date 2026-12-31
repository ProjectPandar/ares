import type { OptionMap, OptionValue, ProjectSettings } from "@ares-slicer/wasm";
import { useEffect, useRef, useState } from "react";
import { deleteFilamentPreset, importedNames, presetCatalog } from "../state/presets";
import { resetFilamentDraft, setFilamentOverride } from "../state/filamentDraft";
import { resetPrinterDraft, setPrinterOverride } from "../state/printerDraft";
import { deletePrinterPreset } from "../state/printerPresetActions";
import type { LayoutGroup, LayoutPage } from "./layoutTypes";
import { useApp } from "../state/store";
import { decodeOptions, tabValues } from "../state/typedSettings";
import { slotElement } from "./optionFieldShared";
import { ModeSwitch } from "./ModeSwitch";
import { SettingsPages } from "./SettingsPages";
import { FILAMENT_PAGES, PRINTER_PAGES } from "./presetLayout";
import { SaveFilamentDialog } from "./SaveFilamentDialog";
import { SaveProcessDialog } from "./SaveProcessDialog";
import { DialogHeader } from "../shell/DialogHeader";

export type SettingsTab = { kind: "printer" } | { kind: "filament"; slot: number };

// Tab.cpp:4930-4931 `is_marlin_flavor`, by `GCodeFlavor` serialization (PrintConfig.cpp:164-168).
const MARLIN_FLAVORS = new Set(["marlin", "marlin2", "klipper", "reprapfirmware", "repetier"]);

const atExtruder = (groups: LayoutGroup[], index: number): LayoutGroup[] =>
  groups.map((group) => ({
    ...group,
    rows: group.rows.map((row) => (row.kind === "option" ? { ...row, index } : row)),
  }));

/**
 * TabPrinter page order after build_unregular_pages (Tab.cpp:4927-5080): "Motion ability"
 * only for Marlin-like flavours, "Multimaterial" in front of one page per extruder.
 */
function printerPages(values: OptionMap): LayoutPage[] {
  const [basic, gcode, multimaterial, extruder, motion, notes] = PRINTER_PAGES;
  const nozzles = values.nozzle_diameter;
  const count = Array.isArray(nozzles) ? nozzles.length : 1;
  const extruders = Array.from({ length: count }, (_, index) => ({
    title: count > 1 ? `Extruder ${index + 1}` : extruder.title,
    groups: atExtruder(extruder.groups, index),
  }));
  return MARLIN_FLAVORS.has(String(values.gcode_flavor))
    ? [basic, gcode, multimaterial, ...extruders, motion, notes]
    : [basic, multimaterial, ...extruders, gcode, notes];
}

/** Plater.cpp:3752-3758 opens the toolchanger's selected filament tab directly;
 * Tab.cpp:7233-7267 loads its edited preset, independently of a project file. */
export function SettingsDialog({
  tab,
  settings,
  focusKey,
  focusToken,
  focusPage,
  onClose,
}: {
  tab: SettingsTab;
  settings: ProjectSettings | null;
  focusKey?: string;
  focusToken?: number;
  focusPage?: string;
  onClose: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => dialog.current!.showModal(), []);
  const printer = tab.kind === "printer";
  const typed = useApp((state) => state.typedSettings);
  const project = useApp((state) => (printer ? undefined : state.scene?.filamentSettings));
  const slots = useApp((state) => state.scene?.filamentSlots);
  const selection = useApp((state) => state.presetSelection);
  const defs = useApp((state) => state.configDefs)!;
  const overrides = useApp((state) => state.overrides);
  const [ruleEdits, setRuleEdits] = useState<Record<string, OptionValue>>({});
  const [fetched, setFetched] = useState<{
    name: string;
    vendors: readonly string[];
    imports: typeof imports;
    values: OptionMap;
  } | null>(null);
  const [edited, setEdited] = useState<{
    source: OptionMap;
    values: OptionMap;
  } | null>(null);
  const filamentDrafts = useApp((state) => state.filamentDrafts);
  const printerDraft = useApp((state) => state.printerDraft);
  const imports = useApp((state) => state.presetImports);
  const vendors = useApp((state) => state.vendors);
  const [saving, setSaving] = useState<string | null>(null);
  const [deletePrompt, setDeletePrompt] = useState<{
    kind: "machine" | "filament";
    name: string;
    allowed: boolean;
    message: string;
    title: string;
    mode: "plain" | "special" | "error";
    childMessage?: string;
    attached?: { kind: "process" | "filament"; name: string }[];
  } | null>(null);
  const slot = tab.kind === "filament" ? tab.slot : 0;
  const selectedName = selection ? (printer ? selection.printer : selection.filaments[slot]) : undefined;
  const confirmDelete = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    if (deletePrompt && confirmDelete.current && !confirmDelete.current.open) confirmDelete.current.showModal();
  }, [deletePrompt]);
  const selectedFilament = selection?.filaments[slot];
  const projectNames =
    project?.filament_settings_id ?? settings?.project?.filament_settings_id ?? typed?.project?.filament_settings_id;
  const projectSlotName =
    project || (!selection && settings)
      ? String(Array.isArray(projectNames) ? (projectNames[slot] ?? "") : (projectNames ?? ""))
      : "";
  const fetchName = selectedName ?? (projectSlotName || undefined);
  useEffect(() => {
    if (!project) return;
    let stale = false;
    void decodeOptions(defs, project).then((decoded) => {
      if (!stale) setEdited({ source: project, values: { ...project, ...decoded } });
    });
    return () => {
      stale = true;
    };
  }, [project, defs]);
  useEffect(() => {
    if (!fetchName) return;
    let stale = false;
    void presetCatalog().then(async (catalog) => {
      const config = await catalog.presetConfig(printer ? "machine" : "filament", fetchName);
      const decoded = await decodeOptions(defs, config);
      if (!stale) setFetched({ name: fetchName, vendors, imports, values: { ...config, ...decoded } });
    });
    return () => {
      stale = true;
    };
  }, [fetchName, defs, printer, vendors, imports]);
  const values = selectedName
    ? fetched?.name === selectedName && fetched.vendors === vendors && fetched.imports === imports
      ? fetched.values
      : null
    : project
      ? edited?.source === project
        ? { ...settings?.project, ...typed?.project, ...edited.values, ...overrides }
        : null
      : settings && typed
        ? { ...tabValues(settings, typed, printer ? "printer" : "filament"), ...(printer ? {} : overrides) }
        : null;
  const title = printer ? "Printer settings" : "Filament settings";
  const presetKey = printer ? "printer_settings_id" : "filament_settings_id";
  const preset = selection ? (printer ? selection.printer : selection.filaments) : values?.[presetKey];
  const fallbackName = Array.isArray(values?.filament_settings_id)
    ? String(values.filament_settings_id[slot] ?? "")
    : String(values?.filament_settings_id ?? "");
  const name =
    project && !printer && !selection
      ? fallbackName || slots?.slots[tab.slot]?.preset
      : Array.isArray(preset)
        ? preset[printer ? 0 : tab.slot]
        : preset;
  const editable = !!values && (selection !== null || (!printer && project !== null));
  // An opened project keeps its preset edits in the project until a printer is chosen.
  const canSave = editable && selection !== null && typeof name === "string" && name.length > 0;
  const filamentDraft = !printer && typeof name === "string" ? (filamentDrafts[name] ?? {}) : {};
  const draft = printer ? printerDraft : filamentDraft;
  const modified = Object.keys(draft).length;
  const user = typeof name === "string" && importedNames(imports, printer ? "machine" : "filament").has(name);
  return (
    <dialog
      ref={dialog}
      className="dialog settings sheet"
      aria-labelledby="settings-title"
      onCancel={(event) => {
        event.preventDefault();
        dialog.current?.close();
        onClose();
      }}
    >
      <header className="dialog-header">
        <div className="dialog-heading">
          <h1 id="settings-title">{title}</h1>
          {name && <p>{String(name)}</p>}
        </div>
        <ModeSwitch />
        <button
          className="button close"
          type="button"
          aria-label="Close"
          onClick={() => {
            dialog.current?.close();
            onClose();
          }}
        >
          {"×"}
        </button>
      </header>
      <div className="dialog-body">
        {editable && (
          <div className="process-edited" data-testid={printer ? "printer-edited" : "filament-edited"}>
            <span>
              {modified} modified {modified === 1 ? "option" : "options"}
            </span>
            <button
              className="link-button"
              type="button"
              onClick={() =>
                printer ? resetPrinterDraft() : resetFilamentDraft(typeof name === "string" ? name : undefined)
              }
            >
              Reset all
            </button>
            {canSave && (
              <button
                className="link-button"
                type="button"
                onClick={() => setSaving(typeof name === "string" ? name : "")}
              >
                Save As
              </button>
            )}
            {canSave && user && typeof name === "string" && (
              <button
                className="link-button"
                type="button"
                onClick={() => {
                  const kind = printer ? "machine" : "filament";
                  void (async () => {
                    try {
                      const catalog = await presetCatalog();
                      const prompt = await catalog.presetDeletePrompt(kind, name);
                      if (kind === "filament") {
                        setDeletePrompt({
                          kind,
                          name,
                          allowed: prompt.allowed,
                          message: prompt.message,
                          title: "Delete Preset",
                          mode: prompt.allowed ? "plain" : "error",
                        });
                        return;
                      }
                      const info = await catalog.presetInfo("machine", name);
                      const root = !info.system && info.base === name;
                      const attached = root ? await catalog.presetUserPresetsForPrinter(name) : [];
                      if (root && attached.length > 0) {
                        const plural = (count: number, unit: string) =>
                          count === 1 ? `1 ${unit} preset` : `${count} ${unit} presets`;
                        const filaments = attached.filter((entry) => entry.kind === "filament").length;
                        const processes = attached.filter((entry) => entry.kind === "process").length;
                        setDeletePrompt({
                          kind,
                          name,
                          allowed: prompt.allowed,
                          message: `${plural(filaments, "filament")} and ${plural(processes, "process")} are attached to this printer. Those presets would be deleted if the printer is deleted.`,
                          title: "Ares - Delete",
                          mode: "special",
                          childMessage: prompt.message,
                          attached,
                        });
                      } else {
                        setDeletePrompt({
                          kind,
                          name,
                          allowed: prompt.allowed,
                          message: prompt.message,
                          title: "Delete Preset",
                          mode: prompt.allowed ? "plain" : "error",
                          attached,
                        });
                      }
                    } catch (error) {
                      setDeletePrompt({
                        kind,
                        name,
                        allowed: false,
                        message: (error as Error).message,
                        title: "Delete Preset",
                        mode: "error",
                      });
                    }
                  })();
                }}
              >
                Delete
              </button>
            )}
          </div>
        )}
        <div className="stack process">
          <SettingsPages
            pages={printer && values ? printerPages(values) : printer ? PRINTER_PAGES : FILAMENT_PAGES}
            context={
              values && {
                values: printer ? values : { ...values, ...ruleEdits },
                slot: printer ? undefined : slot,
                ...(editable
                  ? {
                      overrides: printer ? draft : { ...(project ? overrides : {}), ...draft },
                      onWrite: (key: string, value: OptionValue | undefined) => {
                        const presetName =
                          typeof name === "string" && name
                            ? name
                            : (selectedFilament ??
                              (Array.isArray(values.filament_settings_id)
                                ? String(values.filament_settings_id[slot] ?? "")
                                : String(values.filament_settings_id ?? "")));
                        const original = fetched?.name === presetName ? fetched.values[key] : values[key];
                        const stored =
                          value === undefined || !Array.isArray(original) || Array.isArray(value)
                            ? value
                            : (original.map((item, index) =>
                                index === 0 ? slotElement(value, original[0]) : item,
                              ) as OptionValue);
                        if (printer) {
                          setPrinterOverride(key, stored, original);
                          return;
                        }
                        setFilamentOverride(presetName, key, stored, original);
                      },
                    }
                  : printer
                    ? {}
                    : {
                        onWrite: (key: string, value: OptionValue | undefined) =>
                          setRuleEdits((previous) => {
                            const next = { ...previous };
                            if (value === undefined) delete next[key];
                            else next[key] = value;
                            return next;
                          }),
                      }),
              }
            }
            ruleKind={printer ? undefined : "filament"}
            focusKey={focusKey}
            focusToken={focusToken}
            focusPage={focusPage}
          />
        </div>
        {saving &&
          saving === name &&
          canSave &&
          typeof name === "string" &&
          (printer ? (
            <SaveProcessDialog source={name} kind="machine" onClose={() => setSaving(null)} />
          ) : (
            <SaveFilamentDialog source={name} slot={slot} onClose={() => setSaving(null)} />
          ))}
        {deletePrompt && deletePrompt.name === selectedName && (
          <dialog
            ref={confirmDelete}
            className="dialog"
            aria-labelledby="delete-preset-title"
            onClose={(event) => {
              event.stopPropagation();
              setDeletePrompt(null);
            }}
            onCancel={(event) => {
              event.stopPropagation();
              setDeletePrompt(null);
            }}
          >
            <DialogHeader
              id="delete-preset-title"
              title={deletePrompt.title}
              close={() => confirmDelete.current?.close()}
            />
            <div className="dialog-body">
              <p style={{ whiteSpace: "pre-line" }}>{deletePrompt.message}</p>
            </div>
            <footer className="dialog-footer">
              {deletePrompt.mode === "error" ? (
                <button
                  type="button"
                  className="button primary"
                  autoFocus
                  onClick={() => confirmDelete.current?.close()}
                >
                  OK
                </button>
              ) : deletePrompt.mode === "special" ? (
                <>
                  <button type="button" className="button" autoFocus onClick={() => confirmDelete.current?.close()}>
                    Cancel
                  </button>
                  <button
                    type="button"
                    className="button primary"
                    onClick={() => {
                      if (!deletePrompt.allowed) {
                        setDeletePrompt({
                          ...deletePrompt,
                          title: "Delete Preset",
                          mode: "error",
                          message: deletePrompt.childMessage ?? deletePrompt.message,
                        });
                        return;
                      }
                      const { name: nameToDelete, attached } = deletePrompt;
                      confirmDelete.current?.close();
                      void deletePrinterPreset(nameToDelete, attached ?? []);
                    }}
                  >
                    Delete
                  </button>
                </>
              ) : (
                <>
                  <button
                    type="button"
                    className="button primary"
                    autoFocus
                    onClick={() => confirmDelete.current?.close()}
                  >
                    No
                  </button>
                  <button
                    type="button"
                    className="button"
                    onClick={() => {
                      const { kind, name: nameToDelete, attached } = deletePrompt;
                      confirmDelete.current?.close();
                      if (kind === "machine") void deletePrinterPreset(nameToDelete, attached ?? []);
                      else void deleteFilamentPreset(nameToDelete);
                    }}
                  >
                    Yes
                  </button>
                </>
              )}
            </footer>
          </dialog>
        )}
      </div>
    </dialog>
  );
}
