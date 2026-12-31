import type { CompatiblePresets, PresetCompare, PresetKind } from "@ares-slicer/wasm";
import { useEffect, useRef, useState } from "react";
import { DialogHeader } from "../shell/DialogHeader";
import { OrcaIcon } from "../shell/icons";
import { importedNames, presetCatalog } from "../state/presets";
import { useApp } from "../state/store";
import { comparePages, type ComparePage } from "./compareLayout";
import { PRESET_TYPE_ORDER } from "./presetChangeLayout";
import { type PresetGroup, PresetCombo } from "./PresetCombo";

type Side = Record<PresetKind, string>;
type Status = "equal" | "not_equal" | "question";

const KIND_NAME: Record<PresetKind, string> = { machine: "printer", filament: "filament", process: "process" };
const STATUS_ICON: Record<Status, string> = { equal: "equal", not_equal: "not_equal", question: "question" };

function groupsFor(
  kind: PresetKind,
  names: string[],
  selected: string,
  imports: ReturnType<typeof useApp.getState>["presetImports"],
): PresetGroup[] {
  const user = importedNames(imports, kind);
  const all = names.includes(selected) || !selected ? names : [...names, selected];
  const project =
    kind === "filament"
      ? new Set(
          imports.flatMap((b) =>
            b.profiles.filter((p) => p.type === "filament" && p.from === "project").map((p) => p.name as string),
          ),
        )
      : new Set<string>();
  const isUser = (name: string) => user.has(name) || project.has(name);
  return [
    { title: "User presets", presets: all.filter(isUser).map((name) => ({ name })) },
    { title: "System presets", presets: all.filter((name) => !isUser(name)).map((name) => ({ name })) },
  ];
}

function TreeRows({
  kind,
  left,
  right,
  pages,
}: {
  kind: PresetKind;
  left: string;
  right: string;
  pages: ComparePage[];
}) {
  const [collapsed, setCollapsed] = useState<Set<string>>(new Set());
  const toggle = (key: string) =>
    setCollapsed((current) => {
      const next = new Set(current);
      if (next.has(key)) next.delete(key);
      else next.add(key);
      return next;
    });
  const open = (key: string) => !collapsed.has(key);
  const rootKey = `${kind}:root`;
  return (
    <>
      <tr className="compare-root">
        <th colSpan={3}>
          <button
            type="button"
            className="compare-toggle"
            aria-expanded={open(rootKey)}
            onClick={() => toggle(rootKey)}
          >
            <span className="compare-caret">{open(rootKey) ? "\u25be" : "\u25b8"}</span>
            <OrcaIcon name={kind === "machine" ? "printer" : kind} size={14} />
            <span>{`"${left}" vs "${right}"`}</span>
          </button>
        </th>
      </tr>
      {open(rootKey) &&
        pages.map((page) => {
          const pageKey = `${kind}:page:${page.title}`;
          return <FragmentPage key={pageKey} page={page} pageKey={pageKey} open={open} toggle={toggle} />;
        })}
    </>
  );
}

function FragmentPage({
  page,
  pageKey,
  open,
  toggle,
}: {
  page: ComparePage;
  pageKey: string;
  open: (key: string) => boolean;
  toggle: (key: string) => void;
}) {
  return (
    <>
      <tr className="compare-page">
        <th colSpan={3}>
          <button
            type="button"
            className="compare-toggle"
            aria-expanded={open(pageKey)}
            onClick={() => toggle(pageKey)}
          >
            <span className="compare-caret">{open(pageKey) ? "\u25be" : "\u25b8"}</span>
            {page.icon && <OrcaIcon name={page.icon} size={14} />}
            <span>{page.title}</span>
          </button>
        </th>
      </tr>
      {open(pageKey) &&
        page.groups.map((group) => {
          const groupKey = `${pageKey}:group:${group.title}`;
          return <FragmentGroup key={groupKey} groupKey={groupKey} group={group} open={open} toggle={toggle} />;
        })}
    </>
  );
}

function FragmentGroup({
  groupKey,
  group,
  open,
  toggle,
}: {
  groupKey: string;
  group: ComparePage["groups"][number];
  open: (key: string) => boolean;
  toggle: (key: string) => void;
}) {
  return (
    <>
      <tr className="compare-group">
        <th colSpan={3}>
          <button
            type="button"
            className="compare-toggle"
            aria-expanded={open(groupKey)}
            onClick={() => toggle(groupKey)}
          >
            <span className="compare-caret">{open(groupKey) ? "\u25be" : "\u25b8"}</span>
            {group.icon && <OrcaIcon name={group.icon} size={14} />}
            <span>{group.title}</span>
          </button>
        </th>
      </tr>
      {open(groupKey) &&
        group.rows.map((row) => (
          <tr key={row.key} className="compare-option" data-option={row.key}>
            <td>{row.label}</td>
            <td className="compare-old">{row.oldText}</td>
            <td className="compare-new">{row.newText}</td>
          </tr>
        ))}
    </>
  );
}

export function ComparePresetsDialog({ onClose }: { onClose: () => void }) {
  const selection = useApp((state) => state.presetSelection);
  const imports = useApp((state) => state.presetImports);
  const defs = useApp((state) => state.configDefs);
  const dialog = useRef<HTMLDialogElement>(null);
  const [names, setNames] = useState<Record<PresetKind, string[]> | null>(null);
  const [left, setLeft] = useState<Side>(() => ({
    machine: selection?.printer ?? "",
    filament: selection?.filaments[0] ?? "",
    process: selection?.process ?? "",
  }));
  const [right, setRight] = useState<Side>(() => ({
    machine: selection?.printer ?? "",
    filament: selection?.filaments[0] ?? "",
    process: selection?.process ?? "",
  }));
  const [showAll, setShowAll] = useState(false);
  const [filtered, setFiltered] = useState<{ left: CompatiblePresets | null; right: CompatiblePresets | null }>({
    left: null,
    right: null,
  });
  const [results, setResults] = useState<Record<PresetKind, PresetCompare> | null>(null);

  useEffect(() => {
    if (dialog.current && !dialog.current.open) dialog.current.showModal();
  }, []);
  useEffect(() => {
    let stale = false;
    void (async () => {
      const catalog = await presetCatalog();
      const [printers, filament, process] = await Promise.all([
        catalog.printers(),
        catalog.presetNames("filament"),
        catalog.presetNames("process"),
      ]);
      const machine = [...new Set(printers.map(({ name }) => name))].sort();
      if (!stale) setNames({ machine, filament, process });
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
  useEffect(() => {
    let stale = false;
    void (async () => {
      const catalog = await presetCatalog();
      const entries = await Promise.all(
        PRESET_TYPE_ORDER.map(
          async (kind) => [kind, await catalog.comparePresets(kind, left[kind], right[kind])] as const,
        ),
      );
      if (!stale) setResults(Object.fromEntries(entries) as Record<PresetKind, PresetCompare>);
    })();
    return () => {
      stale = true;
    };
  }, [left, right]);

  const status = (kind: PresetKind): Status => {
    const result = results?.[kind];
    if (!result) return "equal";
    if (result.message) return "question";
    return result.rows.length > 0 ? "not_equal" : "equal";
  };
  const sideNames = (kind: PresetKind, side: "left" | "right", selected: string): string[] => {
    if (!names) return selected ? [selected] : [];
    if (kind === "machine" || showAll) return names[kind];
    const compatible = filtered[side];
    const list = kind === "process" ? compatible?.processes : compatible?.filaments;
    return list ?? names[kind];
  };
  const tree = results
    ? PRESET_TYPE_ORDER.map((kind) => ({
        kind,
        left: left[kind],
        right: right[kind],
        pages: comparePages(kind, results[kind], defs),
      })).filter((item) => item.pages.length > 0)
    : [];
  let bottom = "";
  for (const kind of PRESET_TYPE_ORDER) {
    const message = results?.[kind]?.message;
    if (message) bottom = message;
  }

  const sideCombo = (kind: PresetKind, side: "left" | "right") => {
    const selected = side === "left" ? left[kind] : right[kind];
    const label = `${side === "left" ? "Left" : "Right"} ${KIND_NAME[kind]} preset`;
    return (
      <PresetCombo
        label={label}
        value={selected}
        placeholder=""
        groups={groupsFor(kind, sideNames(kind, side, selected), selected, imports)}
        onSelect={(name) => (side === "left" ? setLeft : setRight)((current) => ({ ...current, [kind]: name }))}
      />
    );
  };

  return (
    <dialog
      ref={dialog}
      className="dialog compare-dialog"
      aria-labelledby="compare-presets-title"
      onClose={onClose}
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
              title={results?.[kind]?.message ?? undefined}
              onClick={() => setRight((current) => ({ ...current, [kind]: left[kind] }))}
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
          <div className="compare-tree-wrap">
            <table className="compare-tree" aria-label="Preset comparison" data-testid="compare-tree">
              <thead>
                <tr>
                  <th>
                    <span className="compare-sr">Preset value</span>
                  </th>
                  <th>Left Preset Value</th>
                  <th>Right Preset Value</th>
                </tr>
              </thead>
              <tbody>
                {tree.map((item) => (
                  <TreeRows key={`${item.kind}:${item.left}:${item.right}`} {...item} />
                ))}
              </tbody>
            </table>
          </div>
        )}
        {tree.length === 0 && bottom && <div className="compare-message">{bottom}</div>}
      </div>
    </dialog>
  );
}
