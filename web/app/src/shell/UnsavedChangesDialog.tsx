import type { ConfigOptionDef, ConfigOverrides, PresetUnsavedAction } from "@ares-slicer/wasm";
import { useEffect, useMemo, useRef, useState } from "react";
import { presetCatalog } from "../state/presetCatalog";
import {
  overridesFromConfig,
  rememberPresetAction,
  type UnsavedDialogResult,
  type UnsavedSection,
} from "../state/unsavedChanges";
import { useApp } from "../state/store";
import { DialogHeader } from "./DialogHeader";
import { FullCompareDialog } from "./FullCompareDialog";
import { buildTrees, SelectBox, shortValue, tooltipText } from "./unsavedTree";
import { OrcaIcon } from "./icons";
import { PresetSaveNamesDialog, type SaveNameOptions } from "./PresetSaveNamesDialog";
import { SaveFilamentDialog } from "../sidebar/SaveFilamentDialog";
import { SaveProcessDialog } from "../sidebar/SaveProcessDialog";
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
  const presetSelection = useApp((store) => store.presetSelection);
  const printerPanel = useApp((store) => store.printerPanel);
  const [selected, setSelected] = useState<Record<string, Set<string>>>(() =>
    Object.fromEntries(req.sections.map((section) => [section.id, new Set(section.rows.map((row) => row.key))])),
  );
  const [remember, setRemember] = useState(false);
  const [error, setError] = useState<string>();
  const [saveNeeds, setSaveNeeds] = useState<
    { section: UnsavedSection; info: import("@ares-slicer/wasm").PresetInfo }[] | null
  >(null);
  const [busy, setBusy] = useState(false);
  const [compare, setCompare] = useState<{ label: string; oldText: string; newText: string } | null>(null);
  const [singleSave, setSingleSave] = useState<{
    section: UnsavedSection;
    overrides: ConfigOverrides;
    chosen: Record<string, string[]>;
  } | null>(null);
  const bbl = printerPanel?.bbl ?? false;
  const multipleExtruders = (printerPanel?.nozzleDiameters.length ?? 1) > 1;
  const trees = useMemo(
    () => buildTrees(req.sections, defs, bbl, multipleExtruders),
    [req, defs, bbl, multipleExtruders],
  );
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
        if (needs.length === 1 && req.sections.length === 1 && needs[0].section.kind !== "machine") {
          const section = needs[0].section;
          const selectedRows = chosen[section.id] ?? [];
          const saved = await catalog.presetSavedConfig(section.kind, section.source, section.edits, selectedRows);
          const overrides = await overridesFromConfig(section.kind, section.source, saved);
          setSingleSave({ section, overrides, chosen });
          setBusy(false);
          return;
        }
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
  async function confirmSaveNames(names: Record<string, string>, options: Record<string, SaveNameOptions>) {
    if (!req.onSave) return;
    const chosen = selectedMap();
    const allNames: Record<string, string> = {};
    for (const section of req.sections) allNames[section.id] = names[section.id] ?? section.source;
    await req.onSave(chosen, allNames, options);
    finish({ action: "save", selected: chosen, names: allNames });
  }
  const first = req.sections[0];
  const sourceName = first?.source ?? "";
  const targetName = first?.destination || "the new profile";
  const dependent = req.dependentPresets ?? false;
  const transferTip = dependent
    ? `All "New Value" settings modified in\n"${sourceName}"\nwill be transferred to\n"${targetName}".`
    : undefined;
  const discardTip = dependent
    ? `Switch to\n"${targetName}"\ndiscarding any changes made in\n"${sourceName}".`
    : undefined;
  const saveTip = dependent
    ? `All "New Value" settings are saved in\n"${sourceName}"\nand "${targetName}" will open without any changes.`
    : undefined;
  return (
    <>
      <dialog
        ref={dialog}
        className="dialog unsaved-changes"
        aria-labelledby="unsaved-dialog-title"
        onCancel={(event) => {
          event.preventDefault();
          if (!busy && !saveNeeds && !singleSave) act("cancel");
        }}
      >
        <DialogHeader
          id="unsaved-dialog-title"
          title={req.title}
          close={busy || saveNeeds || singleSave ? undefined : () => act("cancel")}
        />
        <div className="dialog-body">
          <p className="unsaved-header" style={{ whiteSpace: "pre-wrap" }}>
            {req.header}
          </p>
          <div className="unsaved-list">
            <table className="unsaved-table">
              <thead>
                <tr>
                  <th>
                    {req.sections.reduce((sum, section) => sum + section.rows.length, 0) > 1 && (
                      <SelectBox
                        label="Select all changes"
                        checked={allChecked}
                        indeterminate={!allChecked && !noneChecked}
                        onChange={toggleAll}
                      />
                    )}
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
                        {typeKeys.length > 1 && (
                          <SelectBox
                            label={`Select all ${tree.label}`}
                            checked={typeState.checked}
                            indeterminate={typeState.indeterminate}
                            onChange={(checked) => toggleRows(section.id, typeKeys, checked)}
                          />
                        )}
                        <span className="unsaved-label">{tree.label}</span>
                      </th>
                    </tr>,
                    ...tree.pages.flatMap((page) => {
                      const pageKeys = page.groups.flatMap((group) => group.rows.map((row) => row.key));
                      const pageState = states(section.id, pageKeys);
                      return [
                        <tr key={page.id} className="unsaved-page">
                          <th colSpan={3}>
                            {pageKeys.length > 1 && (
                              <SelectBox
                                label={`Select all ${page.label}`}
                                checked={pageState.checked}
                                indeterminate={pageState.indeterminate}
                                onChange={(checked) => toggleRows(section.id, pageKeys, checked)}
                              />
                            )}
                            <span className="unsaved-label">{page.label}</span>
                          </th>
                        </tr>,
                        ...page.groups.flatMap((group) => {
                          const groupKeys = group.rows.map((row) => row.key);
                          const groupState = states(section.id, groupKeys);
                          return [
                            <tr key={group.id} className="unsaved-group">
                              <th colSpan={3}>
                                {groupKeys.length > 1 && (
                                  <SelectBox
                                    label={`Select all ${group.label}`}
                                    checked={groupState.checked}
                                    indeterminate={groupState.indeterminate}
                                    onChange={(checked) => toggleRows(section.id, groupKeys, checked)}
                                  />
                                )}
                                <span className="unsaved-label">{group.label}</span>
                              </th>
                            </tr>,
                            ...group.rows.map((row) => {
                              const checked = selected[section.id]?.has(row.key) ?? false;
                              const openCompare = () =>
                                setCompare({ label: row.label, oldText: row.oldText, newText: row.newText });
                              return (
                                <tr
                                  key={row.id}
                                  className={`unsaved-row${checked ? "" : " unticked"}`}
                                  data-option={row.key}
                                  onContextMenu={(event) => {
                                    if (!row.clipped) return;
                                    event.preventDefault();
                                    openCompare();
                                  }}
                                  onDoubleClick={() => {
                                    if (row.clipped) openCompare();
                                  }}
                                >
                                  <td className="unsaved-option-cell">
                                    {row.key !== "extruders_count" && (
                                      <SelectBox
                                        label={row.label}
                                        checked={checked}
                                        indeterminate={false}
                                        onChange={(value) => toggleRows(section.id, [row.key], value)}
                                      />
                                    )}
                                    <span className="unsaved-label">{row.label}</span>
                                    {row.clipped && (
                                      <button
                                        type="button"
                                        className="button unsaved-compare"
                                        title="Compare the full values"
                                        aria-label="Compare the full values"
                                        onClick={openCompare}
                                      >
                                        Compare the full values
                                      </button>
                                    )}
                                  </td>
                                  <td
                                    className="unsaved-value unsaved-old"
                                    title={row.clipped ? tooltipText(row.oldText) : undefined}
                                  >
                                    {row.oldColor ? (
                                      <span
                                        className="unsaved-swatch"
                                        style={{ backgroundColor: row.oldColor }}
                                        title={row.oldColor}
                                      />
                                    ) : (
                                      shortValue(row.oldDisplay)
                                    )}
                                  </td>
                                  <td
                                    className="unsaved-value unsaved-new"
                                    title={row.clipped ? tooltipText(row.newText) : undefined}
                                  >
                                    {row.newColor ? (
                                      <span
                                        className="unsaved-swatch"
                                        style={{ backgroundColor: row.newColor }}
                                        title={row.newColor}
                                      />
                                    ) : (
                                      shortValue(row.newDisplay)
                                    )}
                                  </td>
                                </tr>
                              );
                            }),
                          ];
                        }),
                      ];
                    }),
                  ];
                })}
              </tbody>
            </table>
          </div>
          {error && <p role="alert">{error}</p>}
        </div>
        <footer className="dialog-footer">
          {dependent && (
            <a
              className="button unsaved-wiki"
              href="https://www.orcaslicer.com/wiki/transfer_discard_changes"
              target="_blank"
              rel="noreferrer"
              aria-label="Wiki Guide"
              title={"Wiki Guide\nhttps://www.orcaslicer.com/wiki/transfer_discard_changes"}
            >
              <OrcaIcon name="toolbar_wiki" size={14} />
            </a>
          )}
          {req.remember && (
            <label className="option-check-target">
              <input type="checkbox" checked={remember} onChange={(event) => setRemember(event.target.checked)} />
              <span>Remember my choice.</span>
            </label>
          )}
          {req.actions.includes("transfer") && (
            <button
              type="button"
              className="button primary"
              disabled={busy}
              title={transferTip}
              onClick={() => act("transfer")}
            >
              Transfer
            </button>
          )}
          {req.actions.includes("discard") && (
            <button type="button" className="button" disabled={busy} title={discardTip} onClick={() => act("discard")}>
              Discard
            </button>
          )}
          {req.actions.includes("save") && (
            <button type="button" className="button" disabled={busy} title={saveTip} onClick={() => void save()}>
              Save
            </button>
          )}
        </footer>
      </dialog>
      {saveNeeds && (
        <PresetSaveNamesDialog sections={saveNeeds} onCancel={() => setSaveNeeds(null)} onConfirm={confirmSaveNames} />
      )}
      {singleSave &&
        (singleSave.section.kind === "process" ? (
          <SaveProcessDialog
            source={singleSave.section.source}
            draft={singleSave.overrides}
            onClose={() => setSingleSave(null)}
            onSaved={() => finish({ action: "save", selected: singleSave.chosen })}
          />
        ) : (
          <SaveFilamentDialog
            source={singleSave.section.source}
            slot={Math.max(0, presetSelection?.filaments.indexOf(singleSave.section.source) ?? 0)}
            edits={singleSave.overrides}
            onClose={() => setSingleSave(null)}
            onSaved={() => finish({ action: "save", selected: singleSave.chosen })}
          />
        ))}
      {compare && (
        <FullCompareDialog
          label={compare.label}
          oldText={compare.oldText}
          newText={compare.newText}
          onClose={() => setCompare(null)}
        />
      )}
    </>
  );
}
