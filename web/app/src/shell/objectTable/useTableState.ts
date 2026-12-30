import type { ConfigRulesResult, ObjectTableColumnDef, ObjectTableSnapshot, ObjectTableSort } from "@ares-slicer/wasm";
import { useCallback, useEffect, useRef, useState } from "react";
import { RuleRunner, type PendingDialog } from "../../sidebar/configRuleRunner";
import { useApp } from "../../state/store";
import { loadRuleContext } from "./rules";
import type { SidePanelData } from "./SidePanel";
import { copyText, selectionBlock, type TableSelection } from "./TableGrid";
import { DEFAULT_SORT, type SortName } from "./constants";

export function useTableState() {
  const openState = useApp((state) => state.objectTable);
  const plater = useApp((state) => state.plater);
  const scene = useApp((state) => state.scene);
  const defs = useApp((state) => state.configDefs);
  const dialogRef = useRef<HTMLDialogElement>(null);
  const runnerRef = useRef<RuleRunner | null>(null);
  const snapshotRef = useRef<ObjectTableSnapshot | null>(null);
  const selectionRef = useRef<TableSelection | null>(null);
  const sortRef = useRef<ObjectTableSort>(DEFAULT_SORT);
  const sortToggle = useRef<SortName | null>(null);
  const clipboard = useRef<{ text: string; rows: number; cols: number; column: string } | null>(null);
  const loadSeq = useRef(0);
  const sideSeq = useRef(0);
  const [snapshot, setSnapshot] = useState<ObjectTableSnapshot | null>(null);
  const [selection, setSelectionState] = useState<TableSelection | null>(null);
  const [side, setSide] = useState<SidePanelData | null>(null);
  const [fields, setFields] = useState<ConfigRulesResult["fields"]>({});
  const [dialog, setDialog] = useState<PendingDialog | null>(null);
  const [ruleError, setRuleError] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [warning, setWarning] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [refusal, setRefusal] = useState(false);

  const setSelection = useCallback((next: TableSelection | null) => {
    selectionRef.current = next;
    setSelectionState(next);
  }, []);

  useEffect(() => {
    const runner = new RuleRunner({
      setFields,
      setDialog,
      setError: setRuleError,
    });
    runnerRef.current = runner;
    return () => {
      runner.cancelAll();
      runnerRef.current = null;
    };
  }, []);

  const loadSnapshot = async (sort: ObjectTableSort, keepSelection: boolean) => {
    if (!plater) return null;
    const seq = ++loadSeq.current;
    const next = await plater.objectTable(sort);
    if (seq !== loadSeq.current) return null;
    const previous = snapshotRef.current;
    const current = selectionRef.current;
    snapshotRef.current = next;
    setSnapshot(next);
    if (keepSelection && current && previous) {
      const oldRow = previous.rows[current.anchor.row];
      const row = next.rows.findIndex(
        (item) => item.objectId === oldRow?.objectId && item.volumeId === oldRow?.volumeId,
      );
      if (row >= 0) {
        const col = Math.min(current.anchor.col, next.columns.length - 1);
        setSelection({ anchor: { row, col }, focus: { row, col } });
      } else setSelection(null);
    } else if (!keepSelection) setSelection(null);
    return next;
  };

  useEffect(() => {
    if (!openState || !plater) return;
    sortRef.current = DEFAULT_SORT;
    sortToggle.current = null;
    let stale = false;
    const load = async () => {
      try {
        const next = await plater.objectTable(DEFAULT_SORT);
        if (stale) return;
        snapshotRef.current = next;
        setSnapshot(next);
        setWarning(null);
        setError(null);
        setBusy(false);
        if (next.extruderCount > 1) {
          setRefusal(true);
          return;
        }
        setRefusal(false);
        if (openState.object !== undefined) {
          const row = next.rows.findIndex(
            (item) => item.objectId === openState.object && item.volumeId === openState.volume,
          );
          if (row >= 0) setSelection({ anchor: { row, col: 0 }, focus: { row, col: 0 } });
          else setSelection(null);
        } else setSelection(null);
      } catch (cause) {
        if (!stale) setError(cause instanceof Error ? cause.message : String(cause));
      }
    };
    void load();
    return () => {
      stale = true;
    };
  }, [openState, plater, setSelection]);

  useEffect(() => {
    if (!openState || !plater || !snapshotRef.current) return;
    void loadSnapshot(sortRef.current, true);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [scene, openState, plater]);

  useEffect(() => {
    if (!openState) return;
    const element = dialogRef.current;
    if (element && !element.open) element.showModal();
  }, [openState]);

  useEffect(() => {
    if (!plater || !snapshot || !selection || !defs.size) {
      queueMicrotask(() => setSide(null));
      return;
    }
    const row = snapshot.rows[selection.focus.row];
    const column = snapshot.columns[selection.focus.col];
    if (!row || !column || column.key === "extruder") {
      queueMicrotask(() => setSide(null));
      return;
    }
    let stale = false;
    const seq = ++sideSeq.current;
    const load = async () => {
      try {
        const context = await loadRuleContext(
          plater,
          defs,
          { object: row.object, volume: row.volume },
          column.category,
        );
        if (stale || seq !== sideSeq.current) return;
        setSide(context.side);
        const runner = runnerRef.current;
        if (!runner) return;
        const sourceKey = `${row.objectId}:${row.volumeId ?? "object"}:${column.category}:${JSON.stringify(context.side.overrides)}`;
        runner.setLatest({
          sourceKey,
          kind: context.kind,
          values: context.values,
          overrides: context.overrides,
        });
        runner.openFields(sourceKey);
      } catch (cause) {
        if (!stale) setError(cause instanceof Error ? cause.message : String(cause));
      }
    };
    void load();
    return () => {
      stale = true;
    };
  }, [plater, snapshot, selection, defs]);

  const sort = async (column: ObjectTableColumnDef) => {
    const name =
      column.key === "name"
        ? "name"
        : column.key === "extruder"
          ? "filament"
          : column.key === "plate_index"
            ? "plate"
            : null;
    if (!name) return;
    const next: ObjectTableSort =
      sortToggle.current === name ? { column: name, descending: true } : { column: name, descending: false };
    sortToggle.current = sortToggle.current === name ? null : name;
    sortRef.current = next;
    await loadSnapshot(next, true);
  };

  const copy = () => {
    const snap = snapshotRef.current;
    const current = selectionRef.current;
    if (!snap || !current) return;
    const block = selectionBlock(current);
    const row = snap.rows[current.focus.row];
    const column = snap.columns[current.focus.col];
    const cell = row?.cells[current.focus.col];
    if (!row || !column || !cell) return;
    const text = copyText(cell, column);
    clipboard.current = { text, rows: block.rows, cols: block.cols, column: column.key };
    try {
      void navigator.clipboard?.writeText(text).catch(() => undefined);
    } catch {
      // The table's own copy still works without system clipboard permission.
    }
  };

  return {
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
  };
}
