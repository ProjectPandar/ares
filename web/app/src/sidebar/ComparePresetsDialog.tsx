import type { CompatiblePresets, PresetCompare, PresetKind } from "@ares-slicer/wasm";
import { useEffect, useMemo, useRef, useState } from "react";
import { DialogHeader } from "../shell/DialogHeader";
import { OrcaIcon } from "../shell/icons";
import { importedNames, presetCatalog } from "../state/presets";
import { transferCompareValues } from "../state/compareTransfer";
import { overrideTokens } from "../state/presetSlice";
import { useApp } from "../state/store";
import { comparePages } from "./compareLayout";
import { CompareTree, type CompareTreeItem } from "./CompareTree";
import { PRESET_TYPE_ORDER } from "./presetChangeLayout";
import { type PresetGroup, PresetCombo } from "./PresetCombo";

type Side = Record<PresetKind, string>;
type Status = "equal" | "not_equal" | "question";
type Imports = ReturnType<typeof useApp.getState>["presetImports"];

const KIND_NAME: Record<PresetKind, string> = { machine: "printer", filament: "filament", process: "process" };
const STATUS_ICON: Record<Status, string> = { equal: "equal", not_equal: "not_equal", question: "question" };
const TRANSFER_CHECK_TIP =
  "If enabled, this dialog can be used for transfer selected values from left to right preset.";
const TRANSFER_TIP =
  "Transfer the selected options from left preset to the right.\nNote: New modified presets will be selected in settings tabs after close this dialog.";
const DIRTY_TRANSFER_MESSAGE = "You can only transfer to current active profile because it has been modified.";

const userFilaments = (imports: Imports) => {
  const names = importedNames(imports, "filament");
  for (const bundle of imports)
    for (const profile of bundle.profiles)
      if (profile.type === "filament" && profile.from === "project") names.add(profile.name as string);
  return names;
};

function groupsFor(kind: PresetKind, names: string[], selected: string, imports: Imports): PresetGroup[] {
  const user = kind === "filament" ? userFilaments(imports) : importedNames(imports, kind);
  const all = names.includes(selected) || !selected ? names : [...names, selected];
  return [
    { title: "User presets", presets: all.filter((name) => user.has(name)).map((name) => ({ name })) },
    { title: "System presets", presets: all.filter((name) => !user.has(name)).map((name) => ({ name })) },
  ];
}

/** `DiffPresetDialog::update_compatibility` (`UnsavedChangesDialog.cpp:2551-2612`): OnlyIfWasCompatible. */
async function updateCompatibility(kind: PresetKind, previous: Side, next: Side, installed: string[]): Promise<Side> {
  const catalog = await presetCatalog();
  let { machine, process, filament } = next;
  if (kind === "machine" && previous.machine) {
    const [oldProcess, newProcess] = await Promise.all([
      catalog.compatiblePrint(previous.machine, previous.process).catch(() => null),
      machine ? catalog.compatiblePrint(machine, previous.process).catch(() => null) : Promise.resolve(null),
    ]);
    if (oldProcess === previous.process && newProcess !== null && newProcess !== previous.process) process = newProcess;
    const [oldFilament, newFilament] = await Promise.all([
      catalog
        .selectCompatibleFilaments(previous.machine, previous.process, [previous.filament], installed)
        .catch(() => [previous.filament]),
      machine && process
        ? catalog
            .selectCompatibleFilaments(machine, process, [previous.filament], installed)
            .catch(() => [previous.filament])
        : Promise.resolve([previous.filament]),
    ]);
    if (oldFilament[0] === previous.filament && newFilament[0] !== previous.filament) filament = newFilament[0] ?? "";
  } else if (kind === "process" && machine) {
    const [oldFilament, newFilament] = await Promise.all([
      catalog
        .selectCompatibleFilaments(machine, previous.process, [previous.filament], installed)
        .catch(() => [previous.filament]),
      catalog
        .selectCompatibleFilaments(machine, process, [previous.filament], installed)
        .catch(() => [previous.filament]),
    ]);
    if (oldFilament[0] === previous.filament && newFilament[0] !== previous.filament) filament = newFilament[0] ?? "";
  }
  return { machine, process, filament };
}

export function ComparePresetsDialog({ onClose, filamentSlot = 0 }: { onClose: () => void; filamentSlot?: number }) {
  const selection = useApp((state) => state.presetSelection);
  const imports = useApp((state) => state.presetImports);
  const systemPrinters = useApp((state) => state.systemPrinters);
  const installed = useApp((state) => state.installedFilaments);
  const defs = useApp((state) => state.configDefs);
  const mode = useApp((state) => state.mode);
  const printerDraft = useApp((state) => state.printerDraft);
  const processDraft = useApp((state) => state.processDraft);
  const filamentDrafts = useApp((state) => state.filamentDrafts);
  const dialog = useRef<HTMLDialogElement>(null);
  const [allNames, setAllNames] = useState<Record<"filament" | "process", string[]> | null>(null);
  const [left, setLeft] = useState<Side>(() => ({
    machine: selection?.printer ?? "",
    filament: selection?.filaments[filamentSlot] ?? selection?.filaments[0] ?? "",
    process: selection?.process ?? "",
  }));
  const [right, setRight] = useState<Side>(() => ({
    machine: selection?.printer ?? "",
    filament: selection?.filaments[filamentSlot] ?? selection?.filaments[0] ?? "",
    process: selection?.process ?? "",
  }));
  const [showAll, setShowAll] = useState(false);
  const [filtered, setFiltered] = useState<{ left: CompatiblePresets | null; right: CompatiblePresets | null }>({
    left: null,
    right: null,
  });
  const [results, setResults] = useState<{ key: string; value: Record<PresetKind, PresetCompare> } | null>(null);
  const [useForTransfer, setUseForTransfer] = useState(false);
  const [selectedOptions, setSelectedOptions] = useState<Record<PresetKind, string[]>>({
    machine: [],
    filament: [],
    process: [],
  });
  const [hoverInfo, setHoverInfo] = useState<string | null>(null);
  const sideSeq = useRef({ left: 0, right: 0 });
  const machineNames = useMemo(() => {
    const names = [...systemPrinters.map(({ name }) => name), ...importedNames(imports, "machine")];
    return [...new Set(names)];
  }, [systemPrinters, imports]);

  useEffect(() => {
    if (dialog.current && !dialog.current.open) dialog.current.showModal();
  }, []);
  useEffect(() => {
    let stale = false;
    void (async () => {
      const catalog = await presetCatalog();
      const [filament, process] = await Promise.all([catalog.presetNames("filament"), catalog.presetNames("process")]);
      if (!stale) setAllNames({ filament, process });
    })();
    return () => {
      stale = true;
    };
  }, []);
  useEffect(() => {
    if (showAll || !left.machine || !right.machine) return;
    let stale = false;
    void (async () => {
      const catalog = await presetCatalog();
      const [leftCompatible, rightCompatible] = await Promise.all([
        catalog.filterCompatible(left.machine, left.process || undefined),
        catalog.filterCompatible(right.machine, right.process || undefined),
      ]);
      if (!stale) setFiltered({ left: leftCompatible, right: rightCompatible });
    })().catch(() => {});
    return () => {
      stale = true;
    };
  }, [showAll, left, right]);
  const compareKey = PRESET_TYPE_ORDER.map((kind) => `${left[kind]}\u0000${right[kind]}`).join("|");
  const busy = results?.key !== compareKey;
  useEffect(() => {
    let stale = false;
    const key = compareKey;
    void (async () => {
      const catalog = await presetCatalog();
      const state = useApp.getState();
      const current = state.presetSelection;
      const entries = await Promise.all(
        PRESET_TYPE_ORDER.map(async (kind) => {
          const selected =
            kind === "machine"
              ? current?.printer
              : kind === "process"
                ? current?.process
                : (current?.filaments[filamentSlot] ?? current?.filaments[0]);
          const draft =
            kind === "machine"
              ? state.printerDraft
              : kind === "process"
                ? state.processDraft
                : selected
                  ? (state.filamentDrafts[selected] ?? {})
                  : {};
          const tokens = Object.keys(draft).length > 0 ? await overrideTokens(draft) : {};
          const edited =
            selected && Object.keys(tokens).length > 0
              ? { name: selected, edits: tokens as Record<string, string | string[]> }
              : undefined;
          return [kind, await catalog.comparePresets(kind, left[kind], right[kind], edited)] as const;
        }),
      );
      if (!stale) setResults({ key, value: Object.fromEntries(entries) as Record<PresetKind, PresetCompare> });
    })();
    return () => {
      stale = true;
    };
  }, [left, right, compareKey, filamentSlot]);

  const values = results?.value;
  const status = (kind: PresetKind): Status => {
    const result = values?.[kind];
    if (!result) return "equal";
    if (result.message) return "question";
    return result.different ? "not_equal" : "equal";
  };
  const sideNames = (kind: PresetKind, side: "left" | "right", selected: string): string[] => {
    if (kind === "machine") return machineNames;
    if (!allNames) return selected ? [selected] : [];
    if (showAll) return allNames[kind];
    const compatible = filtered[side];
    if (kind === "process") return compatible?.processes ?? allNames.process;
    const user = userFilaments(imports);
    const list = compatible?.filaments ?? allNames.filament;
    return list.filter((name) => name === selected || user.has(name) || installed.has(name));
  };
  const tree: CompareTreeItem[] = useMemo(
    () =>
      values
        ? PRESET_TYPE_ORDER.map((kind) => ({
            kind,
            left: left[kind],
            right: right[kind],
            pages: comparePages(kind, values[kind], defs, mode),
          })).filter((item) => values[item.kind].different)
        : [],
    [values, left, right, defs, mode],
  );
  let bottom = "";
  for (const kind of PRESET_TYPE_ORDER) {
    const result = values?.[kind];
    if (!result) continue;
    if (result.message) bottom = result.message;
    else if (!result.different) bottom = "";
  }
  const dirtyName = (kind: PresetKind): string | null => {
    if (kind === "machine") return Object.keys(printerDraft).length > 0 ? (selection?.printer ?? null) : null;
    if (kind === "process") return Object.keys(processDraft).length > 0 ? (selection?.process ?? null) : null;
    const active = Object.entries(filamentDrafts).find(([, draft]) => Object.keys(draft).length > 0);
    return active ? active[0] : null;
  };
  const canTransferKind = (kind: PresetKind) => {
    const dirty = dirtyName(kind);
    return dirty === null || right[kind] === dirty;
  };
  const hasSelection = PRESET_TYPE_ORDER.some((kind) => (selectedOptions[kind]?.length ?? 0) > 0);
  const dirtyBlocks = hasSelection && PRESET_TYPE_ORDER.some((kind) => !canTransferKind(kind));
  const transferEnabled = hasSelection && !dirtyBlocks;
  const bottomText =
    tree.length === 0 ? bottom : (hoverInfo ?? (useForTransfer && dirtyBlocks ? DIRTY_TRANSFER_MESSAGE : ""));
  const transfer = () => {
    const requests = PRESET_TYPE_ORDER.map((kind) => ({
      kind,
      left: left[kind],
      right: right[kind],
      options: selectedOptions[kind] ?? [],
    })).filter((request) => request.options.length > 0);
    onClose();
    void transferCompareValues(requests, filamentSlot);
  };

  const choose = async (side: "left" | "right", kind: PresetKind, name: string) => {
    const sequence = ++sideSeq.current[side];
    const previous = side === "left" ? left : right;
    let next = { ...previous, [kind]: name };
    if (kind !== "filament") {
      next = await updateCompatibility(kind, previous, next, [...useApp.getState().installedFilaments]);
    }
    if (sideSeq.current[side] !== sequence) return;
    (side === "left" ? setLeft : setRight)(next);
  };
  const makeEqual = async (kind: PresetKind) => {
    const sequence = ++sideSeq.current.right;
    const previous = right;
    let next = { ...previous, [kind]: left[kind] };
    if (kind !== "filament") {
      next = await updateCompatibility(kind, previous, next, [...useApp.getState().installedFilaments]);
    }
    if (sideSeq.current.right !== sequence) return;
    setRight(next);
  };
  const sideCombo = (kind: PresetKind, side: "left" | "right") => {
    const selected = side === "left" ? left[kind] : right[kind];
    const label = `${side === "left" ? "Left" : "Right"} ${KIND_NAME[kind]} preset`;
    return (
      <PresetCombo
        label={label}
        value={selected}
        placeholder=""
        groups={groupsFor(kind, sideNames(kind, side, selected), selected, imports)}
        onSelect={(name) => void choose(side, kind, name)}
      />
    );
  };

  return (
    <dialog
      ref={dialog}
      className="dialog compare-dialog"
      aria-labelledby="compare-presets-title"
      aria-busy={busy}
      onClose={(event) => {
        if (event.target === event.currentTarget) onClose();
      }}
      onCancel={(event) => {
        event.preventDefault();
        dialog.current?.close();
      }}
    >
      <DialogHeader id="compare-presets-title" title="Compare presets" close={() => dialog.current?.close()} />
      <div className="dialog-body compare-body">
        <div className="compare-heading">Select presets to compare</div>
        {PRESET_TYPE_ORDER.map((kind) => (
          <div className="compare-preset-row" key={kind} data-kind={kind}>
            {sideCombo(kind, "left")}
            <button
              type="button"
              className="compare-equal"
              data-testid={`compare-equal-${kind}`}
              data-status={status(kind)}
              aria-label={`Make ${KIND_NAME[kind]} presets equal`}
              title={values?.[kind]?.message ?? undefined}
              onClick={() => void makeEqual(kind)}
            >
              <OrcaIcon name={STATUS_ICON[status(kind)]} size={16} />
            </button>
            {sideCombo(kind, "right")}
          </div>
        ))}
        <label className="compare-show-all">
          <input type="checkbox" checked={showAll} onChange={(event) => setShowAll(event.target.checked)} />
          Show all presets (including incompatible)
        </label>
        {tree.length > 0 && (
          <CompareTree
            key={tree.map((item) => `${item.kind}:${item.left}:${item.right}`).join("|")}
            items={tree}
            transferMode={useForTransfer}
            busy={busy}
            onSelectionChange={setSelectedOptions}
          />
        )}
        {tree.length > 0 && (
          <div className="compare-edit">
            <label className="compare-transfer-check" title={TRANSFER_CHECK_TIP}>
              <input
                type="checkbox"
                title={TRANSFER_CHECK_TIP}
                checked={useForTransfer}
                onChange={(event) => setUseForTransfer(event.target.checked)}
              />
              Transfer values from left to right
            </label>
            {useForTransfer && (
              <div className="compare-transfer-buttons">
                <button
                  type="button"
                  className="button primary"
                  disabled={!transferEnabled}
                  title={TRANSFER_TIP}
                  onMouseEnter={() => setHoverInfo(TRANSFER_TIP)}
                  onMouseLeave={() => setHoverInfo(null)}
                  onClick={transfer}
                >
                  Transfer
                </button>
                <button type="button" className="button" onClick={onClose}>
                  Cancel
                </button>
              </div>
            )}
          </div>
        )}
        {bottomText && <div className="compare-message">{bottomText}</div>}
      </div>
    </dialog>
  );
}
