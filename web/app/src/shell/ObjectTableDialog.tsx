import type { ObjectTableEditResult, ObjectTableRowRef, OptionValue } from "@ares-slicer/wasm";
import type { RuleChangeWriter } from "../sidebar/configRuleFacts";
import { ConfigRulesDialog } from "../sidebar/fieldRules";
import { applyLayout } from "../state/plates";
import { applyRefreshed } from "../state/platerOps";
import { closeObjectTable } from "../state/objectTable";
import { useApp } from "../state/store";
import { discardSnapshot, takeSnapshot } from "../state/undoRedo";
import { DialogHeader } from "./DialogHeader";
import { SidePanel } from "./objectTable/SidePanel";
import { TableGrid, selectionBlock } from "./objectTable/TableGrid";
import { loadRuleContext } from "./objectTable/rules";
import "./objectTable.css";

import {
  MULTI_EXTRUDER_REFUSAL,
  PASTE_SAME_COLUMN_WARNING,
  REFUSAL_TITLE,
  TITLE,
  rememberedSize,
  setRememberedSize,
} from "./objectTable/constants";
import { useTableState } from "./objectTable/useTableState";

export function ObjectTableDialog() {
  const {
    openState,
    plater,
    defs,
    dialogRef,
    runnerRef,
    snapshotRef,
    selectionRef,
    sortRef,
    clipboard,
    snapshot,
    selection,
    setSelection,
    side,
    fields,
    dialog,
    ruleError,
    error,
    setError,
    warning,
    setWarning,
    busy,
    setBusy,
    refusal,
    loadSnapshot,
    sort,
    copy,
  } = useTableState();
  const applyResult = async (result: ObjectTableEditResult, refreshScene: boolean) => {
    const state = useApp.getState();
    if (state.plater !== plater) return;
    if (refreshScene) await applyRefreshed(plater!, result.layout, state.currentPlate);
    else applyLayout(result.layout, state.currentPlate);
    if (result.outcome.warning) setWarning(result.outcome.warning);
  };

  const directEdit = async (request: object, key: string, refreshScene = false) => {
    if (!plater) return false;
    takeSnapshot(`Change Option ${key}`);
    setBusy(true);
    try {
      const result = await plater.objectTableEdit(request);
      await applyResult(result, refreshScene);
      if (result.outcome.changed === 0) {
        await discardSnapshot();
        return false;
      }
      await loadSnapshot(sortRef.current, true);
      setError(null);
      return true;
    } catch (cause) {
      if (useApp.getState().plater === plater) await discardSnapshot();
      setError(cause instanceof Error ? cause.message : String(cause));
      return false;
    } finally {
      setBusy(false);
    }
  };

  const ruleEdit = async (
    row: ObjectTableRowRef,
    category: string,
    key: string,
    value: OptionValue | undefined,
    original: unknown,
    snapshotKey = key,
  ) => {
    if (!plater) return false;
    let applied = false;
    let changed = 0;
    try {
      const context = await loadRuleContext(plater, defs, row, category);
      takeSnapshot(`Change Option ${snapshotKey}`);
      setBusy(true);
      const writer: RuleChangeWriter = async (edits) => {
        const result = await plater.objectTableEdit({
          op: "apply",
          object: row.object,
          volume: row.volume,
          category,
          edits: edits.map(({ key: editKey, value: editValue }) => ({ key: editKey, value: editValue })),
        });
        applied = true;
        changed += result.outcome.changed;
        await applyResult(result, false);
      };
      const runner = runnerRef.current;
      if (!runner) throw new Error("rule runner missing");
      runner.setLatest({
        sourceKey: `edit:${Date.now()}:${row.object}:${row.volume ?? -1}:${key}`,
        kind: context.kind,
        values: context.values,
        overrides: context.overrides,
      });
      await runner.editOption(key, value, original, writer);
      if (!applied || changed === 0) {
        await discardSnapshot();
        return false;
      }
      await loadSnapshot(sortRef.current, true);
      setError(null);
      return true;
    } catch (cause) {
      if (!applied && useApp.getState().plater === plater) await discardSnapshot();
      setError(cause instanceof Error ? cause.message : String(cause));
      return false;
    } finally {
      setBusy(false);
    }
  };

  const commit = async (rowIndex: number, colIndex: number, value: unknown): Promise<boolean> => {
    const snap = snapshotRef.current;
    const row = snap?.rows[rowIndex];
    const column = snap?.columns[colIndex];
    const cell = row?.cells[colIndex];
    if (!row || !column || !cell || busy) return false;
    const target = { object: row.object, volume: row.volume };
    if (column.key === "printable") {
      return directEdit({ op: "cell", ...target, column: "printable", value: value === true }, "printable");
    }
    if (column.key === "name") {
      return directEdit({ op: "cell", ...target, column: "name", value: String(value) }, "name", true);
    }
    if (column.key === "extruder") {
      return directEdit({ op: "cell", ...target, column: "extruder", value: Number(value) }, "extruder");
    }
    const key = column.targetKey ?? column.key;
    let parsed: OptionValue;
    if (column.kind === "bool") parsed = value === true;
    else if (column.kind === "int") {
      const number = Number(String(value).trim());
      if (!Number.isInteger(number)) return false;
      parsed = number;
    } else if (column.kind === "float" || column.kind === "percent") {
      const text = String(value).trim();
      const number = Number(text);
      if (text === "" || !Number.isFinite(number)) return false;
      const def = defs.get(key);
      if (def?.min != null && number < def.min) return false;
      if (def?.max != null && number > def.max) return false;
      if (key === "sparse_infill_density" && (number < 0 || number > 100)) return false;
      parsed = number;
    } else parsed = String(value);
    return ruleEdit(target, column.category, key, parsed, cell.original);
  };

  const reset = async (rowIndex: number, colIndex: number) => {
    const snap = snapshotRef.current;
    const row = snap?.rows[rowIndex];
    const column = snap?.columns[colIndex];
    if (!snap || !row || !column || busy) return;
    const targetIndex = snap.columns.findIndex((item) => item.key === column.targetKey);
    const cell = targetIndex >= 0 ? row.cells[targetIndex] : undefined;
    if (!cell?.modified) return;
    const key = column.targetKey ?? column.key;
    await ruleEdit({ object: row.object, volume: row.volume }, column.category, key, undefined, cell.original, key);
  };

  const paste = async () => {
    const snap = snapshotRef.current;
    const current = selectionRef.current;
    if (!plater || !snap || !current || busy) return;
    const block = selectionBlock(current);
    let source = clipboard.current;
    if (!source) {
      let text = "";
      try {
        text = (await navigator.clipboard?.readText()) ?? "";
      } catch {
        return;
      }
      if (!text) return;
      source = { text, rows: 1, cols: 1, column: "" };
    }
    const column = snap.columns[block.left];
    if (!column) return;
    if (block.cols !== 1) {
      setWarning(PASTE_SAME_COLUMN_WARNING);
      return;
    }
    const rows = snap.rows
      .slice(block.top, block.bottom + 1)
      .map((row) => ({ object: row.object, volume: row.volume }));
    let plan;
    try {
      plan = await plater.objectTablePastePlan({
        op: "paste",
        rows,
        column: column.key,
        text: source.text,
        sourceRows: source.rows,
        sourceCols: source.cols,
        sourceColumn: source.column || undefined,
      });
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
      return;
    }
    if (plan.warning) {
      setWarning(plan.warning);
      return;
    }
    if (!plan.cells.length) return;
    const snapshotKey = column.targetKey ?? column.key;
    takeSnapshot(`Change Option ${snapshotKey}`);
    setBusy(true);
    let applied = false;
    let changed = 0;
    try {
      for (const item of plan.cells) {
        const row = snap.rows.find(
          (candidate) => candidate.object === item.row.object && candidate.volume === item.row.volume,
        );
        const cell = row?.cells[block.left];
        if (!row || !cell) continue;
        const target = { object: item.row.object, volume: item.row.volume };
        if (column.fromConfig && column.key !== "extruder") {
          const key = column.targetKey ?? column.key;
          const context = await loadRuleContext(plater, defs, target, column.category);
          const writer: RuleChangeWriter = async (edits) => {
            const result = await plater.objectTableEdit({
              op: "apply",
              object: target.object,
              volume: target.volume,
              category: column.category,
              edits: edits.map(({ key: editKey, value: editValue }) => ({ key: editKey, value: editValue })),
            });
            applied = true;
            changed += result.outcome.changed;
            await applyResult(result, false);
          };
          const runner = runnerRef.current;
          if (!runner) throw new Error("rule runner missing");
          runner.setLatest({
            sourceKey: `paste:${Date.now()}:${target.object}:${target.volume ?? -1}`,
            kind: context.kind,
            values: context.values,
            overrides: context.overrides,
          });
          await runner.editOption(key, item.value as OptionValue, cell.original, writer);
        } else {
          const result = await plater.objectTableEdit({
            op: "cell",
            object: target.object,
            volume: target.volume,
            column: column.key,
            value: item.value,
          });
          applied = true;
          changed += result.outcome.changed;
          await applyResult(result, column.key === "name");
        }
      }
      if (changed === 0) await discardSnapshot();
      else await loadSnapshot(sortRef.current, true);
    } catch (cause) {
      if (!applied || changed === 0) await discardSnapshot();
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setBusy(false);
    }
  };

  const sideEdit = (category: string, key: string, value: OptionValue | undefined, original: unknown) => {
    const row = snapshotRef.current?.rows[selectionRef.current?.focus.row ?? -1];
    if (!row) return;
    void ruleEdit({ object: row.object, volume: row.volume }, category, key, value, original);
  };

  const close = () => {
    const element = dialogRef.current;
    if (element)
      setRememberedSize(element.offsetWidth || rememberedSize.width, element.offsetHeight || rememberedSize.height);
    closeObjectTable();
  };

  if (!openState) return null;
  return (
    <dialog
      ref={dialogRef}
      className="dialog object-table-dialog"
      aria-labelledby="object-table-title"
      style={{ width: rememberedSize.width, height: rememberedSize.height }}
      onCancel={(event) => {
        event.preventDefault();
        close();
      }}
      onClose={() => {
        closeObjectTable();
      }}
    >
      {refusal ? (
        <>
          <DialogHeader id="object-table-title" title={REFUSAL_TITLE} close={close} />
          <div className="dialog-body">
            <p>{MULTI_EXTRUDER_REFUSAL}</p>
          </div>
          <footer className="dialog-footer">
            <button className="button primary" type="button" onClick={close}>
              OK
            </button>
          </footer>
        </>
      ) : (
        <>
          <DialogHeader id="object-table-title" title={TITLE} close={close} />
          <div className="dialog-body object-table-body">
            {warning && (
              <div className="object-table-warning" role="alert">
                <span>{warning}</span>
                <button type="button" className="button" onClick={() => setWarning(null)}>
                  OK
                </button>
              </div>
            )}
            {(error || ruleError) && (
              <p className="preset-error" role="alert">
                {error ?? ruleError}
              </p>
            )}
            {snapshot && (
              <div className="object-table-layout">
                <TableGrid
                  snapshot={snapshot}
                  selection={selection}
                  busy={busy}
                  onSelect={(position, extend) => {
                    const anchor = extend && selectionRef.current ? selectionRef.current.anchor : position;
                    setSelection({ anchor, focus: position });
                  }}
                  onCommit={commit}
                  onReset={(row, col) => void reset(row, col)}
                  onSort={(column) => void sort(column)}
                  onCopy={copy}
                  onPaste={() => void paste()}
                />
                {side && (
                  <SidePanel data={side} fields={fields} defs={defs} busy={busy} error={null} onEdit={sideEdit} />
                )}
              </div>
            )}
          </div>
        </>
      )}
      <ConfigRulesDialog dialog={dialog} />
    </dialog>
  );
}
