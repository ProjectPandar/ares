import type {
  ImexModeRole,
  ImexModeTable,
  ImexModeTableAction,
  ImexModeTableInput,
  ImexModeTableRow,
  ImexModeTool,
  OptionMap,
  OptionValue,
} from "@ares-slicer/wasm";
import { type CSSProperties, useEffect, useRef, useState } from "react";
import { slicer } from "../state/slicer";

const ROLE_LABELS: Record<ImexModeRole, string> = {
  primary: "Primary",
  copy: "Copy",
  mirror: "Mirror",
  span: "Span",
};
const ROLE_HINTS: Record<ImexModeRole, string> = {
  primary:
    "Drives every sliced path. Always tool 1 — use Tool 1 Position above to choose which corner of the bed it occupies. It cannot be moved from the grid.",
  copy: "Follows the Primary at the firmware level, printing the same paths offset into its own zone.",
  mirror:
    "Follows the Primary at the firmware level, printing the same paths reflected across the boundary between the two zones.",
  span: "Marks a tool on the Primary's gantry as its multicolor partner. Required to allow multi-color printing in paired-gantry modes.",
};
const OVERVIEW =
  "Each mode names the tool heads that take part and the role each one plays. Click a tool button to cycle its role — hover a color below for what each role does.";

const asStrings = (value: unknown): string[] => (Array.isArray(value) ? value.map((item) => String(item)) : []);

const truthy = (value: unknown) => value === true || value === 1 || value === "1" || value === "true";

function NameCombo({ row, onRename }: { row: ImexModeTableRow; onRename: (row: number, name: string) => void }) {
  const [draft, setDraft] = useState(row.name);
  const [open, setOpen] = useState(false);
  const commit = (name: string) => {
    setOpen(false);
    if (name !== row.name) onRename(row.index, name);
  };
  return (
    <div className="imex-name-combo">
      <input
        aria-label="Mode name"
        className="option-field imex-name-input"
        value={draft}
        placeholder="Mode name (required)"
        onChange={(event) => setDraft(event.currentTarget.value)}
        onBlur={(event) => commit(event.currentTarget.value)}
        onKeyDown={(event) => {
          if (event.key === "Enter") event.currentTarget.blur();
          if (event.key === "Escape") {
            setDraft(row.name);
            setOpen(false);
            event.currentTarget.blur();
          }
        }}
      />
      <button
        type="button"
        className="imex-combo-arrow"
        aria-label="Mode name suggestions"
        aria-expanded={open}
        disabled={row.suggestions.length === 0}
        onMouseDown={(event) => event.preventDefault()}
        onClick={() => setOpen(!open)}
      >
        ▾
      </button>
      {open && row.suggestions.length > 0 && (
        <div className="imex-suggestions" role="listbox" aria-label="Mode name suggestions">
          {row.suggestions.map((suggestion) => (
            <button
              key={suggestion}
              type="button"
              role="option"
              aria-selected={suggestion === draft}
              onMouseDown={(event) => event.preventDefault()}
              onClick={() => {
                setDraft(suggestion);
                commit(suggestion);
              }}
            >
              {suggestion}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}

function GCodeEditor({
  row,
  onSave,
  onClose,
}: {
  row: ImexModeTableRow;
  onSave: (gcode: string) => void;
  onClose: () => void;
}) {
  const [value, setValue] = useState(row.gcode);
  return (
    <dialog open className="dialog imex-gcode-dialog" aria-label="Edit G-code">
      <div className="dialog-body">
        <p className="imex-gcode-hint">
          G-code emitted once at the start of a print that uses this mode, before the machine start G-code. Placeholders
          are supported; leave empty if the mode needs no firmware setup.
        </p>
        <textarea
          aria-label="Edit G-code"
          className="option-code imex-gcode-editor"
          value={value}
          onChange={(event) => setValue(event.currentTarget.value)}
          autoFocus
        />
      </div>
      <footer className="dialog-footer">
        <button type="button" className="button" onClick={onClose}>
          Cancel
        </button>
        <button
          type="button"
          className="button primary"
          onClick={() => {
            onSave(value);
            onClose();
          }}
        >
          OK
        </button>
      </footer>
    </dialog>
  );
}

function Tile({ tool, onCycle }: { tool: ImexModeTool; onCycle: () => void }) {
  const role = tool.role ?? "inactive";
  return (
    <button
      type="button"
      className={`imex-tile role-${role}`}
      aria-label={tool.label}
      aria-disabled={!tool.enabled}
      title={tool.role ? ROLE_LABELS[tool.role] : "Inactive"}
      data-tool={tool.tool}
      data-role={role}
      disabled={!tool.enabled}
      onClick={onCycle}
    >
      {tool.label}
    </button>
  );
}

/** Printer settings IMEX mode table (`IMEXModesCtrl.cpp`); every rule comes from the core table. */
export function ImexModesTable({
  values,
  savedValues,
  onWrite,
  onModesRemoved,
}: {
  values: OptionMap;
  savedValues: OptionMap;
  onWrite?: (key: string, value: OptionValue | undefined) => void;
  onModesRemoved?: (modes: string[]) => void;
}) {
  const [table, setTable] = useState<ImexModeTable | null>(null);
  const [gcodeRow, setGcodeRow] = useState<ImexModeTableRow | null>(null);
  const [gcodeDrafts, setGcodeDrafts] = useState<Record<number, string>>({});
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const builtNames = useRef<string[] | null>(null);
  const editable = onWrite !== undefined;
  const isImex = truthy(values.is_imex);
  const names = asStrings(values.imex_mode_names);
  const activeTools = asStrings(values.imex_mode_active_tools);
  const gcodes = asStrings(values.imex_mode_gcodes);
  const savedNames = asStrings(savedValues.imex_mode_names);
  const savedActiveTools = asStrings(savedValues.imex_mode_active_tools);
  const savedGcodes = asStrings(savedValues.imex_mode_gcodes);
  const gantryCount = Math.max(1, Number(values.imex_gantry_count ?? 1));
  const toolsPerGantry = Math.max(1, Number(values.imex_tools_per_gantry ?? 2));
  const toolLayout = String(values.imex_tool_layout ?? "front-left");
  const inputKey = JSON.stringify({
    names,
    activeTools,
    gcodes,
    savedNames,
    savedActiveTools,
    savedGcodes,
    gantryCount,
    toolsPerGantry,
    toolLayout,
  });
  useEffect(() => {
    if (!isImex) return;
    let cancelled = false;
    const load = async () => {
      const input = JSON.parse(inputKey) as ImexModeTableInput;
      input.builtNames = builtNames.current?.length === input.names.length ? builtNames.current : undefined;
      try {
        const next = await slicer.imexModeTable(input);
        if (cancelled) return;
        builtNames.current = next.builtNames;
        setTable(next);
        setError(null);
      } catch (reason) {
        if (!cancelled) setError(reason instanceof Error ? reason.message : String(reason));
      }
    };
    void load();
    return () => {
      cancelled = true;
    };
  }, [inputKey, isImex]);

  if (!isImex) return null;

  const run = async (action: ImexModeTableAction) => {
    if (!table || busy || !editable) return;
    setBusy(true);
    try {
      const update = await slicer.imexModeTableAction(table, action);
      builtNames.current = update.table.builtNames;
      setTable(update.table);
      setError(null);
      onWrite!("imex_mode_names", update.table.names);
      onWrite!("imex_mode_active_tools", update.table.activeTools);
      onWrite!("imex_mode_gcodes", update.table.gcodes);
      if (update.removedModes.length > 0) onModesRemoved?.(update.removedModes);
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setBusy(false);
    }
  };

  const commitGcode = (row: ImexModeTableRow, gcode: string) => {
    setGcodeDrafts((current) => {
      const next = { ...current };
      delete next[row.index];
      return next;
    });
    if (gcode !== row.gcode) void run({ kind: "setGcode", row: row.index, gcode });
  };

  return (
    <div className="imex-modes" data-testid="imex-modes">
      <div className="imex-modes-actions">
        <button
          type="button"
          className="button primary imex-add"
          disabled={!editable || busy}
          onClick={() => void run({ kind: "add" })}
        >
          Add Mode
        </button>
        <button type="button" className="imex-help" title={OVERVIEW} aria-label="IDEX/IQEX modes help">
          ?
        </button>
      </div>
      {table ? (
        <>
          <div className="imex-legend" aria-label="Role legend">
            {table.legend.map((role) => (
              <span key={role} className="imex-legend-item" title={ROLE_HINTS[role]}>
                <span className={`imex-legend-swatch role-${role}`} aria-hidden="true" />
                {ROLE_LABELS[role]}
              </span>
            ))}
          </div>
          <div className="imex-table-header" aria-hidden="true">
            <span>Mode</span>
            <span>Tools</span>
            <span>G-code</span>
            <span />
          </div>
          <div className="imex-rows">
            {table.rows.map((row) => (
              <div
                key={row.index}
                className="imex-row"
                data-testid="imex-mode-row"
                data-mode-row={row.index}
                data-mode-name={row.name}
              >
                <div className="imex-name-cell">
                  {row.primary ? (
                    <span className="imex-primary-name">Primary</span>
                  ) : (
                    <NameCombo
                      key={row.name}
                      row={row}
                      onRename={(index, name) => void run({ kind: "rename", row: index, name })}
                    />
                  )}
                  {row.mayRemove && (
                    <button
                      type="button"
                      className="imex-remove"
                      aria-label="Remove mode"
                      title="Remove mode"
                      disabled={!editable || busy}
                      onClick={() => void run({ kind: "remove", row: row.index })}
                    >
                      ✕
                    </button>
                  )}
                </div>
                <div
                  className="imex-tool-grid"
                  style={
                    {
                      "--imex-cols": table.toolsPerGantry,
                      gridTemplateColumns: `repeat(${table.toolsPerGantry}, 24px)`,
                    } as CSSProperties
                  }
                >
                  {row.tools.map((tool) => (
                    <Tile
                      key={tool.tool}
                      tool={tool}
                      onCycle={() => void run({ kind: "cycleTool", row: row.index, tool: tool.tool })}
                    />
                  ))}
                </div>
                <textarea
                  aria-label="G-code"
                  className="option-code imex-gcode"
                  value={gcodeDrafts[row.index] ?? row.gcode}
                  disabled={!editable}
                  onChange={(event) =>
                    setGcodeDrafts((current) => ({ ...current, [row.index]: event.currentTarget.value }))
                  }
                  onBlur={(event) => commitGcode(row, event.currentTarget.value)}
                />
                <div className="imex-row-actions">
                  <button
                    type="button"
                    className="imex-icon-button imex-edit-gcode"
                    aria-label="Edit G-code"
                    title="Edit G-code / browse placeholders"
                    disabled={!editable}
                    onClick={() => setGcodeRow(row)}
                  >
                    ✎
                  </button>
                  {row.hasReset && (
                    <button
                      type="button"
                      className={`imex-icon-button imex-reset${row.resetDirty ? " dirty" : ""}`}
                      aria-label="Reset mode"
                      title="Discard in-session edits to this mode (snap back to saved value)"
                      disabled={!editable || busy}
                      onClick={() => void run({ kind: "resetRow", row: row.index })}
                    >
                      {row.resetDirty ? "↺" : "•"}
                    </button>
                  )}
                </div>
              </div>
            ))}
          </div>
        </>
      ) : (
        <span className="imex-loading">Loading modes…</span>
      )}
      {error && (
        <p className="imex-error" role="alert">
          {error}
        </p>
      )}
      {gcodeRow && (
        <GCodeEditor
          row={gcodeRow}
          onSave={(gcode) => commitGcode(gcodeRow, gcode)}
          onClose={() => setGcodeRow(null)}
        />
      )}
    </div>
  );
}
