import { useEffect, useRef } from "react";
import { DialogHeader } from "../shell/DialogHeader";

export interface SyncRow {
  option: string;
  label: string;
  values: (string | null)[];
}
export interface SyncColumn {
  title: string;
  name: string;
  slot: number;
}

export function SyncExtruderDialog({
  columns,
  source,
  rows,
  onYes,
  onNo,
}: {
  columns: SyncColumn[];
  source: number;
  rows: SyncRow[];
  onYes: (ticked: [string, number][]) => void;
  onNo: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => dialog.current?.showModal(), []);
  const sourceColumn = columns[source];
  const targets = columns.filter((_, index) => index !== source).map((column) => column.name);
  const to = targets.join(", ");
  const toolheads = columns.every((column) => column.name.endsWith(" nozzle"));
  const title = `Modify parameters of ${to}`;
  const header = toolheads
    ? `Do you want to modify the following parameters of the ${to} to that of the ${sourceColumn.name}?`
    : `Do you want to copy the following parameters of ${sourceColumn.name} to ${to}?`;
  const yes = () => {
    const ticked: [string, number][] = [];
    for (const row of rows) {
      const cells = dialog.current!.querySelectorAll<HTMLInputElement>(
        `input[data-option="${CSS.escape(row.option)}"]`,
      );
      for (const cell of cells) if (cell.checked) ticked.push([row.option, Number(cell.dataset.slot)]);
    }
    onYes(ticked);
  };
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
                <th>Settings</th>
                {columns.map((column, index) => (
                  <th key={column.title} className={index === source ? "sync-source" : undefined}>
                    {column.title}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {rows.map((row) => {
                const sourceCell = row.values[source];
                return (
                  <tr key={row.option} className="unsaved-option">
                    <td>{row.label}</td>
                    {row.values.map((value, index) => {
                      if (value === null) return <td key={index} />;
                      if (index === source)
                        return (
                          <td key={index} className="sync-source">
                            {value}
                          </td>
                        );
                      if (value === sourceCell) return <td key={index}>{value}</td>;
                      return (
                        <td key={index}>
                          <label className="sync-target">
                            <input
                              type="checkbox"
                              defaultChecked
                              data-option={row.option}
                              data-slot={columns[index].slot}
                            />
                            <span>{value}</span>
                          </label>
                        </td>
                      );
                    })}
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      </div>
      <footer className="dialog-footer">
        <button type="button" className="button primary" onClick={yes}>
          Yes
        </button>
        <button type="button" className="button" onClick={onNo}>
          No
        </button>
      </footer>
    </dialog>
  );
}
