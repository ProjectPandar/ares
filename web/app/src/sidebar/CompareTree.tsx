import type { PresetKind } from "@ares-slicer/wasm";
import { useState } from "react";
import { FullCompareDialog } from "../shell/FullCompareDialog";
import { OrcaIcon } from "../shell/icons";
import type { ComparePage, CompareRow } from "./compareLayout";

export interface CompareTreeItem {
  kind: PresetKind;
  left: string;
  right: string;
  pages: ComparePage[];
}

const ROOT_ICON: Record<PresetKind, string> = { machine: "printer", filament: "spool", process: "cog" };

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

function OptionRow({ row, onOpen }: { row: CompareRow; onOpen: (row: CompareRow) => void }) {
  return (
    <tr
      className="compare-option"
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
      <td>{row.label}</td>
      <ValueCell row={row} side="old" />
      <ValueCell row={row} side="new" />
    </tr>
  );
}

export function CompareTree({ items }: { items: CompareTreeItem[] }) {
  const [collapsed, setCollapsed] = useState<Set<string>>(new Set());
  const [compare, setCompare] = useState<CompareRow | null>(null);
  const toggle = (key: string) =>
    setCollapsed((current) => {
      const next = new Set(current);
      if (next.has(key)) next.delete(key);
      else next.add(key);
      return next;
    });
  const open = (key: string) => !collapsed.has(key);
  return (
    <>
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
            {items.map((item) => {
              const rootKey = `${item.kind}:root`;
              return [
                <tr key={rootKey} className="compare-root">
                  <th colSpan={3}>
                    <button
                      type="button"
                      className="compare-toggle"
                      aria-expanded={open(rootKey)}
                      onClick={() => toggle(rootKey)}
                    >
                      <span className="compare-caret">{open(rootKey) ? "\u25be" : "\u25b8"}</span>
                      <OrcaIcon name={ROOT_ICON[item.kind]} size={14} />
                      <span>{`"${item.left}" vs "${item.right}"`}</span>
                    </button>
                  </th>
                </tr>,
                ...(open(rootKey)
                  ? item.pages.flatMap((page) => {
                      const pageKey = `${item.kind}:page:${page.title}`;
                      return [
                        <tr key={pageKey} className="compare-page">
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
                        </tr>,
                        ...(open(pageKey)
                          ? page.groups.flatMap((group) => {
                              const groupKey = `${pageKey}:group:${group.title}`;
                              return [
                                <tr key={groupKey} className="compare-group">
                                  <th colSpan={3}>
                                    <button
                                      type="button"
                                      className="compare-toggle"
                                      aria-expanded={open(groupKey)}
                                      onClick={() => toggle(groupKey)}
                                    >
                                      <span className="compare-caret">{open(groupKey) ? "\u25be" : "\u25b8"}</span>
                                      <OrcaIcon name={group.icon} size={14} />
                                      <span>{group.title}</span>
                                    </button>
                                  </th>
                                </tr>,
                                ...(open(groupKey)
                                  ? group.rows.map((row) => <OptionRow key={row.key} row={row} onOpen={setCompare} />)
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
