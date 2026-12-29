import type { ConfigOptionDef, PresetUnsavedAction } from "@ares-slicer/wasm";
import { useEffect, useMemo, useRef, useState } from "react";
import { presetCatalog } from "../state/presetCatalog";
import { PRESET_TYPE_ORDER, PRESET_TYPE_TITLE, presetRowPlacement } from "../sidebar/presetChangeLayout";
import { presetValueText } from "../sidebar/presetValueText";
import { rememberPresetAction, type UnsavedDialogResult, type UnsavedSection } from "../state/unsavedChanges";
import { useApp } from "../state/store";
import { DialogHeader } from "./DialogHeader";
import { PresetSaveNamesDialog } from "./PresetSaveNamesDialog";

interface RowNode {
  kind: "row";
  id: string;
  key: string;
  label: string;
  oldText: string;
  newText: string;
}
interface GroupNode {
  kind: "group";
  id: string;
  label: string;
  rows: RowNode[];
}
interface PageNode {
  kind: "page";
  id: string;
  label: string;
  groups: GroupNode[];
}
interface TypeNode {
  kind: "type";
  id: string;
  label: string;
  pages: PageNode[];
}

function sectionTree(section: UnsavedSection, defs: ReadonlyMap<string, ConfigOptionDef>): TypeNode {
  const rows = section.rows.map((row) => {
    const placement = presetRowPlacement(section.kind, row.key, defs.get(row.key.split("#")[0]));
    return {
      placement,
      node: {
        kind: "row" as const,
        id: `${section.id}:${row.key}`,
        key: row.key,
        label: placement.label,
        oldText: presetValueText(row.key, row.old, defs),
        newText: presetValueText(row.key, row.new, defs),
      },
    };
  });
  rows.sort(
    (left, right) => left.placement.order - right.placement.order || left.node.key.localeCompare(right.node.key),
  );
  const pages = new Map<string, Map<string, RowNode[]>>();
  for (const { placement, node } of rows) {
    const page = pages.get(placement.page) ?? new Map<string, RowNode[]>();
    pages.set(placement.page, page);
    const group = page.get(placement.group) ?? [];
    page.set(placement.group, group);
    group.push(node);
  }
  return {
    kind: "type",
    id: `type:${section.id}`,
    label: PRESET_TYPE_TITLE[section.kind],
    pages: [...pages.entries()].map(([pageLabel, groups]) => ({
      kind: "page",
      id: `page:${section.id}:${pageLabel}`,
      label: pageLabel,
      groups: [...groups.entries()].map(([groupLabel, groupRows]) => ({
        kind: "group",
        id: `group:${section.id}:${pageLabel}:${groupLabel}`,
        label: groupLabel,
        rows: groupRows,
      })),
    })),
  };
}

function buildTrees(sections: readonly UnsavedSection[], defs: ReadonlyMap<string, ConfigOptionDef>): TypeNode[] {
  const trees: TypeNode[] = [];
  const types = new Set(sections.map((section) => section.kind));
  for (const kind of PRESET_TYPE_ORDER.filter((entry) => types.has(entry))) {
    const matching = sections.filter((section) => section.kind === kind);
    for (const section of matching) trees.push(sectionTree(section, defs));
  }
  return trees;
}

function SelectBox({
  label,
  checked,
  indeterminate,
  onChange,
}: {
  label: string;
  checked: boolean;
  indeterminate: boolean;
  onChange: (checked: boolean) => void;
}) {
  const ref = useRef<HTMLInputElement>(null);
  useEffect(() => {
    if (ref.current) ref.current.indeterminate = indeterminate;
  }, [indeterminate]);
  return (
    <input
      ref={ref}
      type="checkbox"
      aria-label={label}
      checked={checked}
      onChange={(event) => onChange(event.target.checked)}
    />
  );
}

const EMPTY_DEFS = new Map<string, ConfigOptionDef>();

export function UnsavedChangesDialog() {
  const state = useApp((store) => store.unsavedDialog);
  const defs = useApp((store) => store.configDefs) ?? EMPTY_DEFS;
  if (!state) return null;
  return <UnsavedChangesDialogBody key={state.request.id ?? 0} state={state} defs={defs} />;
}

function UnsavedChangesDialogBody({
  state,
  defs,
}: {
  state: NonNullable<ReturnType<typeof useApp.getState>["unsavedDialog"]>;
  defs: ReadonlyMap<string, ConfigOptionDef>;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const req = state.request;
  const [selected, setSelected] = useState<Record<string, Set<string>>>(() =>
    Object.fromEntries(req.sections.map((section) => [section.id, new Set(section.rows.map((row) => row.key))])),
  );
  const [remember, setRemember] = useState(false);
  const [error, setError] = useState<string>();
  const [saveNeeds, setSaveNeeds] = useState<
    { section: UnsavedSection; info: import("@ares-slicer/wasm").PresetInfo }[] | null
  >(null);
  const [busy, setBusy] = useState(false);
  const trees = useMemo(() => buildTrees(req.sections, defs), [req, defs]);
  useEffect(() => {
    if (dialog.current && !dialog.current.open) dialog.current.showModal();
  }, []);

  const finish = (result: UnsavedDialogResult) => {
    if (remember && result.action !== "cancel") {
      rememberPresetAction(result.action as PresetUnsavedAction);
    }
    state.resolve(result);
  };
  const selectedMap = () =>
    Object.fromEntries(req.sections.map((section) => [section.id, [...(selected[section.id] ?? [])]]));
  const toggleRows = (sectionId: string, keys: string[], checked: boolean) => {
    setSelected((current) => {
      const next = new Set(current[sectionId] ?? []);
      for (const key of keys) {
        if (checked) next.add(key);
        else next.delete(key);
      }
      return { ...current, [sectionId]: next };
    });
  };
  const states = (sectionId: string, keys: string[]) => {
    const set = selected[sectionId] ?? new Set<string>();
    const count = keys.filter((key) => set.has(key)).length;
    return { checked: count > 0 && count === keys.length, indeterminate: count > 0 && count < keys.length };
  };
  const allChecked = req.sections.every((section) => section.rows.every((row) => selected[section.id]?.has(row.key)));
  const noneChecked = req.sections.every((section) => section.rows.every((row) => !selected[section.id]?.has(row.key)));
  const toggleAll = (checked: boolean) => {
    setSelected(
      Object.fromEntries(
        req.sections.map((section) => [section.id, new Set(checked ? section.rows.map((row) => row.key) : [])]),
      ),
    );
  };
  const act = (action: "transfer" | "discard" | "save" | "cancel") => {
    finish({ action, selected: selectedMap() });
  };
  async function save() {
    const chosen = selectedMap();
    if (!req.onSave) {
      finish({ action: "save", selected: chosen });
      return;
    }
    setBusy(true);
    setError(undefined);
    try {
      const catalog = await presetCatalog();
      const needs: { section: UnsavedSection; info: import("@ares-slicer/wasm").PresetInfo }[] = [];
      for (const section of req.sections) {
        const info = await catalog.presetInfo(section.kind, section.source);
        if (await catalog.saveNeedsNameDialog(info)) needs.push({ section, info });
      }
      if (needs.length > 0) {
        setSaveNeeds(needs);
        setBusy(false);
        return;
      }
      const names = Object.fromEntries(req.sections.map((section) => [section.id, section.source]));
      await req.onSave(chosen, names);
      finish({ action: "save", selected: chosen, names });
    } catch (cause) {
      setError((cause as Error).message);
      setBusy(false);
    }
  }
  async function confirmSaveNames(names: Record<string, string>) {
    if (!req.onSave) return;
    const chosen = selectedMap();
    const allNames: Record<string, string> = {};
    for (const section of req.sections) allNames[section.id] = names[section.id] ?? section.source;
    await req.onSave(chosen, allNames);
    finish({ action: "save", selected: chosen, names: allNames });
  }
  return (
    <>
      <dialog
        ref={dialog}
        className="dialog unsaved-changes"
        aria-labelledby="unsaved-dialog-title"
        onCancel={(event) => {
          event.preventDefault();
          if (!busy && !saveNeeds) act("cancel");
        }}
      >
        <DialogHeader id="unsaved-dialog-title" title={req.title} close={busy ? undefined : () => act("cancel")} />
        <div className="dialog-body">
          <p className="unsaved-header" style={{ whiteSpace: "pre-wrap" }}>
            {req.header}
          </p>
          <table className="unsaved-table">
            <thead>
              <tr>
                <th>
                  <SelectBox
                    label="Select all changes"
                    checked={allChecked}
                    indeterminate={!allChecked && !noneChecked}
                    onChange={toggleAll}
                  />
                  Settings
                </th>
                <th>Old Value</th>
                <th>New Value</th>
              </tr>
            </thead>
            <tbody>
              {trees.map((tree) => {
                const section = req.sections.find((entry) => tree.id === `type:${entry.id}`)!;
                const typeKeys = section.rows.map((row) => row.key);
                const typeState = states(section.id, typeKeys);
                return [
                  <tr key={tree.id} className="unsaved-type">
                    <th colSpan={3}>
                      <SelectBox
                        label={`Select all ${tree.label}`}
                        checked={typeState.checked}
                        indeterminate={typeState.indeterminate}
                        onChange={(checked) => toggleRows(section.id, typeKeys, checked)}
                      />
                      {tree.label}
                    </th>
                  </tr>,
                  ...tree.pages.flatMap((page) => {
                    const pageKeys = page.groups.flatMap((group) => group.rows.map((row) => row.key));
                    const pageState = states(section.id, pageKeys);
                    return [
                      <tr key={page.id} className="unsaved-page">
                        <th colSpan={3}>
                          <SelectBox
                            label={`Select all ${page.label}`}
                            checked={pageState.checked}
                            indeterminate={pageState.indeterminate}
                            onChange={(checked) => toggleRows(section.id, pageKeys, checked)}
                          />
                          {page.label}
                        </th>
                      </tr>,
                      ...page.groups.flatMap((group) => {
                        const groupKeys = group.rows.map((row) => row.key);
                        const groupState = states(section.id, groupKeys);
                        return [
                          <tr key={group.id} className="unsaved-group">
                            <th colSpan={3}>
                              <SelectBox
                                label={`Select all ${group.label}`}
                                checked={groupState.checked}
                                indeterminate={groupState.indeterminate}
                                onChange={(checked) => toggleRows(section.id, groupKeys, checked)}
                              />
                              {group.label}
                            </th>
                          </tr>,
                          ...group.rows.map((row) => (
                            <tr key={row.id} className="unsaved-row" data-option={row.key}>
                              <td>
                                <SelectBox
                                  label={row.label}
                                  checked={selected[section.id]?.has(row.key) ?? false}
                                  indeterminate={false}
                                  onChange={(checked) => toggleRows(section.id, [row.key], checked)}
                                />
                                <span>{row.label}</span>
                              </td>
                              <td>{row.oldText}</td>
                              <td>{row.newText}</td>
                            </tr>
                          )),
                        ];
                      }),
                    ];
                  }),
                ];
              })}
            </tbody>
          </table>
          {error && <p role="alert">{error}</p>}
        </div>
        <footer className="dialog-footer">
          {req.remember && (
            <label className="option-check-target">
              <input type="checkbox" checked={remember} onChange={(event) => setRemember(event.target.checked)} />
              <span>Remember my choice.</span>
            </label>
          )}
          {req.actions.includes("transfer") && (
            <button type="button" className="button primary" disabled={busy} onClick={() => act("transfer")}>
              Transfer
            </button>
          )}
          {req.actions.includes("discard") && (
            <button type="button" className="button" disabled={busy} onClick={() => act("discard")}>
              Discard
            </button>
          )}
          {req.actions.includes("save") && (
            <button type="button" className="button" disabled={busy} onClick={() => void save()}>
              Save
            </button>
          )}
          <button type="button" className="button" disabled={busy} onClick={() => act("cancel")}>
            Cancel
          </button>
        </footer>
      </dialog>
      {saveNeeds && (
        <PresetSaveNamesDialog sections={saveNeeds} onCancel={() => setSaveNeeds(null)} onConfirm={confirmSaveNames} />
      )}
    </>
  );
}
