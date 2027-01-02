import type { ObjectTableCell, ObjectTableColumnDef, ObjectTableRow, ObjectTableSnapshot } from "@ares-slicer/wasm";
import { useRef, useState } from "react";

export interface TablePosition {
  row: number;
  col: number;
}

export interface TableSelection {
  anchor: TablePosition;
  focus: TablePosition;
}

export function selectionBlock(selection: TableSelection) {
  const top = Math.min(selection.anchor.row, selection.focus.row);
  const bottom = Math.max(selection.anchor.row, selection.focus.row);
  const left = Math.min(selection.anchor.col, selection.focus.col);
  const right = Math.max(selection.anchor.col, selection.focus.col);
  return { top, bottom, left, right, rows: bottom - top + 1, cols: right - left + 1 };
}

export function cellText(cell: ObjectTableCell, column: ObjectTableColumnDef): string {
  if (column.decimals != null && typeof cell.value === "number") return cell.value.toFixed(column.decimals);
  return cell.text;
}

export function copyText(cell: ObjectTableCell, column: ObjectTableColumnDef): string {
  if (column.key === "printable" || column.key === "enable_support") return cell.value === true ? "1" : "0";
  if (column.decimals != null && typeof cell.value === "number") return cell.value.toFixed(2);
  return cell.text;
}

function rowLabel(row: ObjectTableRow, nameIndex: number): string {
  const cell = row.cells[nameIndex];
  return cell && typeof cell.value === "string"
    ? cell.value.trim()
    : row.rowType === "object"
      ? `Object ${row.objectId}`
      : `Part ${row.volumeId}`;
}

function EditableInput({
  value,
  label,
  disabled,
  onCommit,
}: {
  value: string;
  label: string;
  disabled: boolean;
  onCommit: (text: string) => Promise<boolean>;
}) {
  const [draft, setDraft] = useState(value);
  const cancelled = useRef(false);
  const commit = async () => {
    if (cancelled.current) {
      cancelled.current = false;
      setDraft(value);
      return;
    }
    if (draft === value) return;
    const ok = await onCommit(draft);
    if (!ok) setDraft(value);
  };
  return (
    <input
      className="object-table-input"
      aria-label={label}
      value={draft}
      data-stored={value}
      disabled={disabled}
      onChange={(event) => setDraft(event.target.value)}
      onBlur={() => void commit()}
      onKeyDown={(event) => {
        if (event.key === "Enter") {
          event.preventDefault();
          event.currentTarget.blur();
        } else if (event.key === "Escape") {
          event.preventDefault();
          cancelled.current = true;
          event.currentTarget.blur();
        }
      }}
    />
  );
}

export function TableGrid({
  snapshot,
  selection,
  busy,
  onSelect,
  onCommit,
  onReset,
  onSort,
  onCopy,
  onPaste,
}: {
  snapshot: ObjectTableSnapshot;
  selection: TableSelection | null;
  busy: boolean;
  onSelect: (position: TablePosition, extend: boolean) => void;
  onCommit: (row: number, col: number, value: unknown) => Promise<boolean>;
  onReset: (row: number, col: number) => void;
  onSort: (column: ObjectTableColumnDef) => void;
  onCopy: () => void;
  onPaste: () => void;
}) {
  const block = selection ? selectionBlock(selection) : null;
  const nameIndex = snapshot.columns.findIndex((column) => column.key === "name");
  return (
    <div
      className="object-table-grid"
      role="grid"
      aria-label="Object/Part Settings table"
      tabIndex={0}
      onKeyDown={(event) => {
        if (!(event.ctrlKey || event.metaKey) || event.altKey) return;
        const target = event.target;
        if (target instanceof HTMLInputElement && target.value !== target.dataset.stored) return;
        const key = event.key.toLowerCase();
        if (key === "c") {
          event.preventDefault();
          onCopy();
        } else if (key === "v") {
          event.preventDefault();
          onPaste();
        }
      }}
    >
      <table className="object-table" role="presentation">
        <thead>
          <tr>
            {snapshot.columns.map((column) => {
              const sortable = ["name", "extruder", "plate_index"].includes(column.key);
              return (
                <th key={column.key} data-column={column.key} scope="col">
                  {sortable ? (
                    <button
                      type="button"
                      className="object-table-sort"
                      onClick={() => onSort(column)}
                      aria-label={column.header}
                    >
                      {column.header}
                    </button>
                  ) : (
                    column.header
                  )}
                </th>
              );
            })}
          </tr>
        </thead>
        <tbody>
          {snapshot.rows.map((row, rowIndex) => {
            const name = rowLabel(row, nameIndex);
            return (
              <tr
                key={`${row.objectId}:${row.volumeId ?? "object"}`}
                className={row.rowType === "volume" ? "object-table-part" : "object-table-object"}
              >
                {snapshot.columns.map((column, colIndex) => {
                  const cell = row.cells[colIndex];
                  const selected =
                    block !== null &&
                    rowIndex >= block.top &&
                    rowIndex <= block.bottom &&
                    colIndex >= block.left &&
                    colIndex <= block.right;
                  const label = `${column.key} ${name}`;
                  const position = { row: rowIndex, col: colIndex };
                  const empty = row.rowType === "volume" && column.objectOnly;
                  return (
                    <td
                      key={column.key}
                      role="gridcell"
                      data-column={column.key}
                      data-object-id={row.objectId}
                      data-volume-id={row.volumeId}
                      className={`${selected ? "selected " : ""}${column.icon ? "object-table-icon" : ""}`}
                      onClick={(event) => {
                        if (empty) return;
                        onSelect(position, event.shiftKey);
                        if (event.target === event.currentTarget) {
                          event.currentTarget
                            .closest<HTMLElement>(".object-table-grid")
                            ?.focus({ preventScroll: true });
                        }
                      }}
                    >
                      {empty ? null : column.icon ? (
                        <button
                          type="button"
                          className="option-reset"
                          title="Reset"
                          aria-label={`Reset ${column.targetKey ?? column.key} ${name}`}
                          disabled={busy || !cell.modified}
                          onClick={(event) => {
                            event.stopPropagation();
                            onReset(rowIndex, colIndex);
                          }}
                        >
                          ↺
                        </button>
                      ) : column.key === "printable" || column.key === "enable_support" ? (
                        <label className="option-check-target" onClick={(event) => event.stopPropagation()}>
                          <input
                            type="checkbox"
                            className="option-check"
                            aria-label={label}
                            checked={cell.value === true}
                            disabled={busy || !cell.editable}
                            onChange={(event) => void onCommit(rowIndex, colIndex, event.target.checked)}
                          />
                        </label>
                      ) : column.key === "extruder" ? (
                        <select
                          className="option-select"
                          aria-label={label}
                          value={String(cell.value ?? 1)}
                          disabled={busy || !cell.editable}
                          onClick={(event) => event.stopPropagation()}
                          onChange={(event) => void onCommit(rowIndex, colIndex, Number(event.target.value))}
                        >
                          {(cell.choices ?? []).map((choice, index) => (
                            <option key={choice} value={index + 1}>
                              {choice}
                            </option>
                          ))}
                        </select>
                      ) : column.key === "brim_type" ? (
                        <select
                          className="option-select"
                          aria-label={label}
                          value={String(cell.value ?? "auto_brim")}
                          disabled={busy || !cell.editable}
                          onClick={(event) => event.stopPropagation()}
                          onChange={(event) => void onCommit(rowIndex, colIndex, event.target.value)}
                        >
                          {(cell.choices ?? []).map((choice, index) => (
                            <option key={choice} value={cell.choiceValues?.[index] ?? choice}>
                              {choice}
                            </option>
                          ))}
                        </select>
                      ) : cell.editable ? (
                        <EditableInput
                          key={`${rowIndex}:${colIndex}:${cellText(cell, column)}`}
                          value={cellText(cell, column)}
                          label={label}
                          disabled={busy}
                          onCommit={(text) => onCommit(rowIndex, colIndex, text)}
                        />
                      ) : (
                        <span className="object-table-readonly">{cellText(cell, column)}</span>
                      )}
                    </td>
                  );
                })}
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}
