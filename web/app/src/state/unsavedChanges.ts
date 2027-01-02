import type {
  ConfigOverrides,
  OptionMap,
  PresetChangeRow,
  PresetKind,
  PresetTransferResult,
  PresetUnsavedAction,
  OptionValue,
} from "@ares-slicer/wasm";
import { saveConfig, storedConfig } from "./persistence";
import { presetCatalog } from "./presetCatalog";
import { overrideTokens } from "./presetSlice";
import { useApp } from "./store";

export const NO_TRANSFER_VARIANT_MESSAGE =
  "Switching to a printer with different extruder types or numbers will discard or reset changes to extruder or multi-nozzle-related parameters.";

export interface UnsavedSection {
  id: string;
  kind: PresetKind;
  source: string;
  edits: Record<string, string | string[]>;
  rows: PresetChangeRow[];
  transferable: boolean;
  noTransferVariant: boolean;
  destination: string | null;
  transfer: PresetTransferResult | null;
}

export type UnsavedDialogAction = "transfer" | "discard" | "save" | "cancel";

export interface UnsavedDialogResult {
  action: UnsavedDialogAction;
  selected: Record<string, string[]>;
  names?: Record<string, string>;
}

export interface UnsavedDialogRequest {
  id?: number;
  title: string;
  header: string;
  sections: UnsavedSection[];
  actions: PresetUnsavedAction[];
  remember?: boolean;
  /** Constructor 2 (preset switch): button tooltips and the wiki link are shown. */
  dependentPresets?: boolean;
  onSave?: (
    selected: Record<string, string[]>,
    names: Record<string, string>,
    options?: Record<string, import("../shell/PresetSaveNamesDialog").SaveNameOptions>,
  ) => Promise<void>;
}

export interface UnsavedDialogState {
  request: UnsavedDialogRequest;
  resolve: (result: UnsavedDialogResult) => void;
}

export interface NoticeDialogState {
  title: string;
  text: string;
  resolve: () => void;
  confirmLabel?: string;
  cancelLabel?: string;
  onConfirm?: () => void;
  secondaryLabel?: string;
  onSecondary?: () => void;
}

export function allRowKeys(section: UnsavedSection): string[] {
  return section.rows.map((row) => row.key);
}

export function allSelected(sections: readonly UnsavedSection[]): Record<string, string[]> {
  return Object.fromEntries(sections.map((section) => [section.id, allRowKeys(section)]));
}

/** MessageDialog with an OK button, used by the no-transfer-variant notice. */
export function showNotice(title: string, text: string): Promise<void> {
  return new Promise((resolve) => {
    useApp.setState({
      noticeDialog: {
        title,
        text,
        resolve: () => {
          useApp.setState({ noticeDialog: null });
          resolve();
        },
      },
    });
  });
}

const rememberedPresetValue = () => storedConfig.savePresetChoice ?? null;
let nextUnsavedId = 0;

export async function askUnsavedPresetDialog(request: UnsavedDialogRequest): Promise<UnsavedDialogResult> {
  if (useApp.getState().unsavedDialog || useApp.getState().noticeDialog) {
    return { action: "cancel", selected: allSelected(request.sections) };
  }
  const catalog = await presetCatalog();
  if (request.remember) {
    const remembered = await catalog.rememberedPresetAction(rememberedPresetValue(), request.actions);
    if (remembered === "save" && request.onSave) {
      const selected = allSelected(request.sections);
      const names = Object.fromEntries(request.sections.map((section) => [section.id, section.source]));
      let needsName = false;
      for (const section of request.sections) {
        const info = await catalog.presetInfo(section.kind, section.source);
        if (await catalog.saveNeedsNameDialog(info)) {
          needsName = true;
          break;
        }
      }
      if (!needsName) {
        try {
          await request.onSave(selected, names, undefined);
          return { action: "save", selected, names };
        } catch {
          // Show the dialog so its Save action can report the error and let the user retry.
        }
      }
    } else if (remembered) {
      return { action: remembered, selected: allSelected(request.sections) };
    }
  }
  return new Promise((resolve) => {
    useApp.setState({
      unsavedDialog: {
        request: { ...request, id: ++nextUnsavedId },
        resolve: (result) => {
          useApp.setState({ unsavedDialog: null });
          resolve(result);
        },
      },
    });
  });
}

export function rememberPresetAction(action: PresetUnsavedAction) {
  const value = action === "transfer" ? 1 : action === "discard" ? 2 : 3;
  saveConfig({ savePresetChoice: value });
}

function rawToOptionValue(value: unknown): OptionValue {
  if (Array.isArray(value)) return value.map(rawToOptionValue) as OptionValue;
  if (value === null || value === undefined) return null as unknown as OptionValue;
  if (typeof value === "string" || typeof value === "number" || typeof value === "boolean") return value;
  if (typeof value === "object" && "value" in value) return value as OptionValue;
  return String(value);
}

/** Override tokens for every value that differs from the saved preset config. */
export async function overridesFromConfig(
  kind: PresetKind,
  source: string,
  config: OptionMap,
): Promise<ConfigOverrides> {
  const catalog = await presetCatalog();
  const original = await catalog.presetConfig(kind, source);
  const keys = new Set([...Object.keys(original), ...Object.keys(config)]);
  const result: ConfigOverrides = {};
  for (const key of keys) {
    if (JSON.stringify(original[key]) === JSON.stringify(config[key])) continue;
    if (key in config) result[key] = rawToOptionValue(config[key]);
  }
  return result;
}

export async function buildPresetSection(options: {
  kind: PresetKind;
  source: string;
  edits: ConfigOverrides;
  destination: string | null;
  switchKind?: "own" | "process" | "printer";
  oldPrinter?: string | null;
  newPrinter?: string | null;
}): Promise<UnsavedSection | null> {
  const catalog = await presetCatalog();
  const tokens = await overrideTokens(options.edits);
  if (Object.keys(tokens).length === 0) return null;
  const rows = await catalog.presetChangeRows(options.kind, options.source, tokens);
  if (rows.length === 0) return null;
  let transfer: PresetTransferResult | null = null;
  if (options.destination && (await catalog.presetNameTaken(options.kind, options.destination))) {
    transfer = await catalog.presetTransfer(options.kind, options.source, tokens, {
      name: options.destination,
      selected: null,
      switch: options.switchKind ?? "own",
      oldPrinter: options.oldPrinter ?? null,
      newPrinter: options.newPrinter ?? null,
    });
  }
  return {
    id: `${options.kind}:${options.source}`,
    kind: options.kind,
    source: options.source,
    edits: tokens,
    rows,
    transferable: transfer?.transferable ?? false,
    noTransferVariant: transfer?.no_transfer_variant ?? false,
    destination: options.destination,
    transfer,
  };
}

export async function transferSelected(
  kind: PresetKind,
  source: string,
  edits: Record<string, string | string[]>,
  destination: string,
  selected: string[],
  switchKind?: "own" | "process" | "printer",
  oldPrinter?: string | null,
  newPrinter?: string | null,
): Promise<{ overrides: ConfigOverrides; dropped: string[]; noTransferVariant: boolean }> {
  const catalog = await presetCatalog();
  const transfer = await catalog.presetTransfer(kind, source, edits, {
    name: destination,
    selected,
    switch: switchKind ?? "own",
    oldPrinter: oldPrinter ?? null,
    newPrinter: newPrinter ?? null,
  });
  if (transfer.no_transfer_variant && transfer.dropped_variant_options.length > 0) {
    await showNotice("Use Modified Value", NO_TRANSFER_VARIANT_MESSAGE);
  }
  const overrides = await overridesFromConfig(kind, destination, transfer.config);
  return { overrides, dropped: transfer.dropped_variant_options, noTransferVariant: transfer.no_transfer_variant };
}

export function currentFilamentDraft(state: ReturnType<typeof useApp.getState>): [string, ConfigOverrides] | null {
  for (const [name, draft] of Object.entries(state.filamentDrafts)) {
    if (Object.keys(draft).length > 0) return [name, draft];
  }
  return null;
}

export function withoutFilamentDraft(
  drafts: Record<string, ConfigOverrides>,
  ...names: string[]
): Record<string, ConfigOverrides> {
  const next = { ...drafts };
  for (const name of names) delete next[name];
  return next;
}
