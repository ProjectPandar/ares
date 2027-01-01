import { useEffect, useRef, useState } from "react";
import type { ConfigOptionDef, SyncColumns } from "@ares-slicer/wasm";
import { DialogHeader } from "../shell/DialogHeader";
import { OrcaIcon } from "../shell/icons";
import { presetRowPlacement } from "./presetChangeLayout";
import { presetValueText } from "./presetValueText";
import { SelectBox } from "../shell/unsavedTree";
import { presetCatalog } from "../state/presetCatalog";
import { overrideTokens } from "../state/presetSlice";
import { overridesFromConfig, showNotice } from "../state/unsavedChanges";
import { invalidatedSlices, useApp } from "../state/store";
import type { LayoutPage } from "./layoutTypes";

interface Row {
  option: string;
  page: string;
  group: string;
  order: number;
  label: string;
  values: (string | null)[];
}

export function SyncExtruder({
  process,
  page,
  sync,
}: {
  process: string | undefined;
  page: LayoutPage | null;
  sync: SyncColumns | null;
}) {
  const defs = useApp((state) => state.configDefs);
  const [open, setOpen] = useState<{ columns: SyncColumns; rows: Row[] } | null>(null);
  const enabled = !!process && !!page && !!sync && sync.columns.length >= 2;
  const start = async () => {
    if (!process || !page || !sync || sync.columns.length < 2) return;
    const catalog = await presetCatalog();
    const tokens = await overrideTokens(useApp.getState().processDraft);
    const options: string[] = [];
    for (const group of page.groups)
      for (const row of group.rows) {
        const keys =
          row.kind === "line" ? row.options.map((option) => option.key) : row.kind === "option" ? [row.key] : [];
        for (const key of keys) if (!options.includes(key)) options.push(key);
      }
    const rows = await catalog.presetSyncVariantRows("process", process, tokens, options, sync);
    if (rows.length === 0) {
      await showNotice("Copy parameters", "No modifications need to be copied.");
      return;
    }
    setOpen({
      columns: sync,
      rows: rows
        .map((row) => {
          const placement = presetRowPlacement("process", row.option, defs.get(row.option));
          return {
            ...row,
            page: placement.page,
            group: placement.group,
            order: placement.order,
            label: placement.label,
          };
        })
        .sort((left, right) => left.order - right.order),
    });
  };
  const apply = async (columns: SyncColumns, ticked: [string, number][]) => {
    if (!process) return;
    const catalog = await presetCatalog();
    const tokens = await overrideTokens(useApp.getState().processDraft);
    const config = await catalog.presetSyncVariantApply("process", process, tokens, columns, ticked);
    const synced = await overridesFromConfig("process", process, config);
    useApp.setState(({ slice }) => ({ processDraft: synced, ...invalidatedSlices(slice) }));
    setOpen(null);
  };
  return (
    <>
      <button
        type="button"
        className="preset-edit sync-extruder-button"
        aria-label="Synchronize parameters"
        title={
          enabled
            ? "Synchronize the modification of parameters to the corresponding parameters of another extruder."
            : "Synchronization of different extruder drives or nozzle volume types is not supported."
        }
        disabled={!enabled}
        onClick={() => void start()}
      >
        <OrcaIcon name="extruder_sync" size={14} />
      </button>
      {open && (
        <SyncWindow
          {...open}
          defs={defs}
          onYes={(ticked) => void apply(open.columns, ticked)}
          onNo={() => setOpen(null)}
        />
      )}
    </>
  );
}

function SyncWindow({
  columns,
  rows,
  defs,
  onYes,
  onNo,
}: {
  columns: SyncColumns;
  rows: Row[];
  defs: ReadonlyMap<string, ConfigOptionDef>;
  onYes: (ticked: [string, number][]) => void;
  onNo: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [off, setOff] = useState<ReadonlySet<string>>(new Set());
  useEffect(() => dialog.current?.showModal(), []);
  const source = columns.source;
  const sourceColumn = columns.columns[source];
  const targets = columns.columns.filter((_, index) => index !== source);
  const to = targets.map((column) => column.name).join(", ");
  const title = `Modify parameters of ${to}`;
  const header = columns.toolheads
    ? `Do you want to modify the following parameters of the ${to} to that of the ${sourceColumn.name}?`
    : `Do you want to copy the following parameters of ${sourceColumn.name} to ${to}?`;
  const copies: { option: string; slot: number }[] = [];
  for (const row of rows) {
    const sourceValue = row.values[source];
    row.values.forEach((value, index) => {
      if (index !== source && value !== null && value !== sourceValue)
        copies.push({ option: row.option, slot: columns.columns[index].slot });
    });
  }
  const key = (option: string, slot: number) => `${option}#${slot}`;
  const isOn = (option: string, slot: number) => !off.has(key(option, slot));
  const toggle = (keys: string[], on: boolean) => {
    const next = new Set(off);
    for (const item of keys) {
      if (on) next.delete(item);
      else next.add(item);
    }
    setOff(next);
  };
  const boxState = (keys: string[]) => {
    const ticked = keys.filter((item) => !off.has(item)).length;
    return { checked: ticked === keys.length, indeterminate: ticked > 0 && ticked < keys.length };
  };
  const pages = [...new Set(rows.map((row) => row.page))];
  const targetCount = 1 + columns.columns.length;
  return (
    <dialog
      ref={dialog}
      className="dialog unsaved-changes sync-extruder-dialog"
      aria-label={title}
      onCancel={(event) => {
        event.preventDefault();
        onNo();
      }}
    >
      <DialogHeader id="sync-extruder-title" title={title} close={onNo} />
      <div className="dialog-body">
        <p className="unsaved-header">{header}</p>
        <div className="unsaved-list">
          <table className="unsaved-table">
            <thead>
              <tr>
                <th>
                  {copies.length > 1 && (
                    <SelectBox
                      label="Select all changes"
                      {...boxState(copies.map((c) => key(c.option, c.slot)))}
                      onChange={(on) =>
                        toggle(
                          copies.map((c) => key(c.option, c.slot)),
                          on,
                        )
                      }
                    />
                  )}
                  Settings
                </th>
                {columns.columns.map((column, index) => (
                  <th key={column.title} className={index === source ? "sync-source" : undefined}>
                    {index !== source && columns.columns.length > 2 && (
                      <SelectBox
                        label={`Select all ${column.title}`}
                        {...boxState(
                          rows.flatMap((row) =>
                            row.values[index] !== null && row.values[index] !== row.values[source]
                              ? [key(row.option, column.slot)]
                              : [],
                          ),
                        )}
                        onChange={(on) =>
                          toggle(
                            rows.flatMap((row) =>
                              row.values[index] !== null && row.values[index] !== row.values[source]
                                ? [key(row.option, column.slot)]
                                : [],
                            ),
                            on,
                          )
                        }
                      />
                    )}
                    {column.title}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {pages.map((pageTitle) => {
                const pageRows = rows.filter((row) => row.page === pageTitle);
                const pageKeys = pageRows.flatMap((row) =>
                  copies.filter((c) => c.option === row.option).map((c) => key(c.option, c.slot)),
                );
                return [
                  <tr key={`p:${pageTitle}`} className="unsaved-page">
                    <th colSpan={targetCount}>
                      {pageKeys.length > 1 && (
                        <SelectBox
                          label={`Select all ${pageTitle}`}
                          {...boxState(pageKeys)}
                          onChange={(on) => toggle(pageKeys, on)}
                        />
                      )}
                      <span className="unsaved-label">{pageTitle}</span>
                    </th>
                  </tr>,
                  ...[...new Set(pageRows.map((row) => row.group))].map((groupTitle) => {
                    const groupRows = pageRows.filter((row) => row.group === groupTitle);
                    const groupKeys = groupRows.flatMap((row) =>
                      copies.filter((c) => c.option === row.option).map((c) => key(c.option, c.slot)),
                    );
                    return [
                      <tr key={`g:${pageTitle}:${groupTitle}`} className="unsaved-group">
                        <th colSpan={targetCount}>
                          {groupKeys.length > 1 && (
                            <SelectBox
                              label={`Select all ${groupTitle}`}
                              {...boxState(groupKeys)}
                              onChange={(on) => toggle(groupKeys, on)}
                            />
                          )}
                          <span className="unsaved-label">{groupTitle}</span>
                        </th>
                      </tr>,
                      ...groupRows.map((row) => {
                        const sourceValue = row.values[source];
                        const rowCopies = copies.filter((c) => c.option === row.option);
                        return (
                          <tr key={row.option} className="unsaved-row" data-option={row.option}>
                            <td className="unsaved-option-cell">
                              {rowCopies.length > 1 && (
                                <SelectBox
                                  label={row.label}
                                  {...boxState(rowCopies.map((c) => key(c.option, c.slot)))}
                                  onChange={(on) =>
                                    toggle(
                                      rowCopies.map((c) => key(c.option, c.slot)),
                                      on,
                                    )
                                  }
                                />
                              )}
                              <span className="unsaved-label">{row.label}</span>
                            </td>
                            {row.values.map((value, index) => {
                              if (value === null) return <td key={index} />;
                              const text = presetValueText(row.option, value, defs);
                              if (index === source)
                                return (
                                  <td key={index} className="sync-source">
                                    {text}
                                  </td>
                                );
                              if (value === sourceValue) return <td key={index}>{text}</td>;
                              const slot = columns.columns[index].slot;
                              return (
                                <td key={index}>
                                  <label className="sync-target">
                                    <SelectBox
                                      label={text}
                                      checked={isOn(row.option, slot)}
                                      indeterminate={false}
                                      onChange={(on) => toggle([key(row.option, slot)], on)}
                                    />
                                    <span>{text}</span>
                                  </label>
                                </td>
                              );
                            })}
                          </tr>
                        );
                      }),
                    ];
                  }),
                ];
              })}
            </tbody>
          </table>
        </div>
      </div>
      <footer className="dialog-footer">
        <button
          type="button"
          className="button primary"
          onClick={() =>
            onYes(copies.filter((c) => isOn(c.option, c.slot)).map((c): [string, number] => [c.option, c.slot]))
          }
        >
          Yes
        </button>
        <button type="button" className="button" onClick={onNo}>
          No
        </button>
      </footer>
    </dialog>
  );
}
