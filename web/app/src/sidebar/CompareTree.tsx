import type { PresetKind } from "@ares-slicer/wasm";
import { useEffect, useState } from "react";
import { FullCompareDialog } from "../shell/FullCompareDialog";
import { OrcaIcon } from "../shell/icons";
import type { ComparePage, CompareRow } from "./compareLayout";
import { PRESET_TYPE_ORDER } from "./presetChangeLayout";

export interface CompareTreeItem {
  kind: PresetKind;
  left: string;
  right: string;
  pages: ComparePage[];
}

interface CheckState {
  label: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
}

const ROOT_ICON: Record<PresetKind, string> = { machine: "printer", filament: "spool", process: "cog" };
const optionId = (kind: PresetKind, page: string, group: string, key: string) =>
  `${kind}\u0000${page}\u0000${group}\u0000${key}`;

function optionIds(items: readonly CompareTreeItem[]): string[] {
  return items.flatMap((item) =>
    item.pages.flatMap((page) =>
      page.groups.flatMap((group) => group.rows.map((row) => optionId(item.kind, page.title, group.title, row.key))),
    ),
  );
}

function Check({ label, checked, onChange }: CheckState) {
  return (
    <input
      type="checkbox"
      aria-label={`Select ${label}`}
      checked={checked}
      onChange={(event) => onChange(event.target.checked)}
    />
  );
}

function ContainerRow({
  className,
  label,
  icon,
  open,
  onToggle,
  check,
}: {
  className: string;
  label: string;
  icon?: string;
  open: boolean;
  onToggle: () => void;
  check?: CheckState;
}) {
  const button = (
    <button type="button" className="compare-toggle" aria-expanded={open} onClick={onToggle}>
      <span className="compare-caret">{open ? "\u25be" : "\u25b8"}</span>
      {icon && <OrcaIcon name={icon} size={14} />}
      <span>{label}</span>
    </button>
  );
  return (
    <tr className={`${className}${check && !check.checked ? " unticked" : ""}`}>
      {check ? (
        <>
          <td className="compare-check">
            <Check {...check} />
          </td>
          <td colSpan={3}>{button}</td>
        </>
      ) : (
        <th colSpan={3}>{button}</th>
      )}
    </tr>
  );
}

function ValueCell({ row, side }: { row: CompareRow; side: "old" | "new" }) {
  const color = side === "old" ? row.oldColor : row.newColor;
  const text = side === "old" ? row.oldText : row.newText;
  if (color)
    return (
      <td className={`compare-${side}`}>
        <span className="unsaved-swatch" style={{ backgroundColor: color }} title={color} />
      </td>
    );
  return <td className={`compare-${side}`}>{text}</td>;
}

function OptionRow({
  row,
  checked,
  transferMode,
  onToggle,
  onOpen,
}: {
  row: CompareRow;
  checked: boolean;
  transferMode: boolean;
  onToggle: (checked: boolean) => void;
  onOpen: (row: CompareRow) => void;
}) {
  return (
    <tr
      className={`compare-option${checked ? "" : " unticked"}`}
      data-option={row.key}
      onDoubleClick={() => {
        if (row.long) onOpen(row);
      }}
      onContextMenu={(event) => {
        if (!row.long) return;
        event.preventDefault();
        onOpen(row);
      }}
    >
      {transferMode && (
        <td className="compare-check">
          <Check label={row.label} checked={checked} onChange={onToggle} />
        </td>
      )}
      <td className="compare-label">{row.label}</td>
      <ValueCell row={row} side="old" />
      <ValueCell row={row} side="new" />
    </tr>
  );
}

export function CompareTree({
  items,
  transferMode = false,
  busy = false,
  onSelectionChange,
}: {
  items: CompareTreeItem[];
  transferMode?: boolean;
  busy?: boolean;
  onSelectionChange?: (selected: Record<PresetKind, string[]>) => void;
}) {
  const [collapsed, setCollapsed] = useState<Set<string>>(new Set());
  const [compare, setCompare] = useState<CompareRow | null>(null);
  const [checked, setChecked] = useState<Set<string>>(() => new Set(optionIds(items)));
  useEffect(() => {
    if (!onSelectionChange) return;
    const selected: Record<PresetKind, Set<string>> = { machine: new Set(), filament: new Set(), process: new Set() };
    const all = new Set(optionIds(items));
    for (const item of items)
      for (const page of item.pages)
        for (const group of page.groups)
          for (const row of group.rows) {
            const id = optionId(item.kind, page.title, group.title, row.key);
            if (checked.has(id) && all.has(id)) selected[item.kind].add(row.key.split("#")[0]);
          }
    onSelectionChange(
      Object.fromEntries(PRESET_TYPE_ORDER.map((kind) => [kind, [...selected[kind]]])) as Record<PresetKind, string[]>,
    );
  }, [checked, items, onSelectionChange]);
  const toggle = (key: string) =>
    setCollapsed((current) => {
      const next = new Set(current);
      if (next.has(key)) next.delete(key);
      else next.add(key);
      return next;
    });
  const open = (key: string) => !collapsed.has(key);
  const setMany = (ids: readonly string[], on: boolean) =>
    setChecked((current) => {
      const next = new Set(current);
      for (const id of ids) {
        if (on) next.add(id);
        else next.delete(id);
      }
      return next;
    });
  const idsFor = (prefix: string) => optionIds(items).filter((id) => id.startsWith(prefix));
  const someTicked = (prefix: string) => {
    const ids = idsFor(prefix);
    return ids.length === 0 || ids.some((id) => checked.has(id));
  };
  const rowCheck = (prefix: string, label: string): CheckState | undefined =>
    transferMode
      ? {
          label,
          checked: someTicked(prefix),
          onChange: (on) => setMany(idsFor(prefix), on),
        }
      : undefined;
  return (
    <>
      <div className="compare-tree-wrap" aria-busy={busy}>
        <table
          className={`compare-tree${transferMode ? " compare-transfer" : ""}`}
          aria-label="Preset comparison"
          data-testid="compare-tree"
        >
          <thead>
            <tr>
              {transferMode && (
                <th className="compare-check" aria-label="Select">
                  ✔
                </th>
              )}
              <th>
                <span className="compare-sr">Preset value</span>
              </th>
              <th>Left Preset Value</th>
              <th>Right Preset Value</th>
            </tr>
          </thead>
          <tbody>
            {items.map((item) => {
              const rootKey = `${item.kind}:root`;
              const rootPrefix = `${item.kind}\u0000`;
              return [
                <ContainerRow
                  key={rootKey}
                  className="compare-root"
                  label={`"${item.left}" vs "${item.right}"`}
                  icon={ROOT_ICON[item.kind]}
                  open={open(rootKey)}
                  onToggle={() => toggle(rootKey)}
                  check={rowCheck(rootPrefix, `"${item.left}" vs "${item.right}"`)}
                />,
                ...(open(rootKey)
                  ? item.pages.flatMap((page) => {
                      const pageKey = `${item.kind}:page:${page.title}`;
                      const pagePrefix = `${item.kind}\u0000${page.title}\u0000`;
                      return [
                        <ContainerRow
                          key={pageKey}
                          className="compare-page"
                          label={page.title}
                          icon={page.icon}
                          open={open(pageKey)}
                          onToggle={() => toggle(pageKey)}
                          check={rowCheck(pagePrefix, page.title)}
                        />,
                        ...(open(pageKey)
                          ? page.groups.flatMap((group) => {
                              const groupKey = `${pageKey}:group:${group.title}`;
                              const groupPrefix = `${pagePrefix}${group.title}\u0000`;
                              return [
                                <ContainerRow
                                  key={groupKey}
                                  className="compare-group"
                                  label={group.title}
                                  icon={group.icon}
                                  open={open(groupKey)}
                                  onToggle={() => toggle(groupKey)}
                                  check={rowCheck(groupPrefix, group.title)}
                                />,
                                ...(open(groupKey)
                                  ? group.rows.map((row) => {
                                      const id = optionId(item.kind, page.title, group.title, row.key);
                                      return (
                                        <OptionRow
                                          key={id}
                                          row={row}
                                          checked={checked.has(id)}
                                          transferMode={transferMode}
                                          onToggle={(on) => setMany([id], on)}
                                          onOpen={setCompare}
                                        />
                                      );
                                    })
                                  : []),
                              ];
                            })
                          : []),
                      ];
                    })
                  : []),
              ];
            })}
          </tbody>
        </table>
      </div>
      {compare && (
        <FullCompareDialog
          label={compare.label}
          oldText={compare.oldFull}
          newText={compare.newFull}
          oldHeader="Left Preset Value"
          newHeader="Right Preset Value"
          onClose={() => setCompare(null)}
        />
      )}
    </>
  );
}
