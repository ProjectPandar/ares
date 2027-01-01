import type { OptionMap } from "@ares-slicer/wasm";
import type { LayoutPage } from "./layoutTypes";
import { OrcaIcon } from "../shell/icons";
import { slicer } from "../state/slicer";
import { useEffect, useMemo, useRef, useState } from "react";
import { resetOverrides } from "../state/actions";
import { normalizeFilamentSelectors } from "../state/filamentAssignment";
import { processEdits } from "../state/overrideEdits";
import { importedNames, presetCatalog } from "../state/presetCatalog";
import { presetValues } from "../state/presetSlice";
import { deleteProcessPreset, presetSliceBlocker } from "../state/presets";
import { type ModelFile, type PresetSelection, useApp } from "../state/store";
import { decodeOptions } from "../state/typedSettings";
import { ExtruderSwitch, useExtruderSwitch } from "./ExtruderSwitch";
import { useFilamentSlotDescriptors } from "./filamentOptions";
import { SaveProcessDialog } from "./SaveProcessDialog";
import { SettingsPages } from "./SettingsPages";
import { DialogHeader } from "../shell/DialogHeader";
import { SyncExtruderDialog, type SyncRow } from "./SyncExtruderDialog";
import { overrideTokens } from "../state/presetSlice";
import { overridesFromConfig, showNotice } from "../state/unsavedChanges";
import { invalidatedSlices } from "../state/store";
import { useApp as useSyncApp } from "../state/store";
import { PROCESS_PAGES } from "./processLayout";

type Fetched = {
  file: ModelFile;
  selection: PresetSelection;
  vendors: readonly string[];
  presetImports: readonly unknown[];
} & ({ values: OptionMap } | { error: string });

/**
 * The process tab's values with presets selected: the config the preset slice composes,
 * refetched when the selection, the model or the catalog changes.
 */
export function usePresetValues(selection: PresetSelection): { values: OptionMap | null; error?: string } {
  const file = useApp((state) => state.file);
  const scene = useApp((state) => state.scene);
  const vendors = useApp((state) => state.vendors);
  const presetImports = useApp((state) => state.presetImports);
  // Tab::select_preset updates compatibility before reloading fields (Tab.cpp:7703–7744).
  const filtering = useApp(({ compatible }): boolean => {
    switch (compatible?.status) {
      case "filtering":
        return true;
      case "done":
      case "error":
      case undefined:
        // If filtering did not start or failed, the current selection can still be usable.
        return false;
    }
  });
  const [fetched, setFetched] = useState<Fetched | null>(null);
  const blocked = filtering || !scene || presetSliceBlocker(selection, scene) !== null;
  useEffect(() => {
    if (!file || !scene || blocked) return;
    let stale = false;
    presetValues(file, scene, selection).then(
      (values) => !stale && setFetched({ file, selection, vendors, presetImports, values }),
      (error: Error) => !stale && setFetched({ file, selection, vendors, presetImports, error: error.message }),
    );
    return () => {
      stale = true;
    };
  }, [file, scene, blocked, selection, vendors, presetImports]);
  if (
    blocked ||
    fetched?.file !== file ||
    fetched.selection !== selection ||
    fetched.vendors !== vendors ||
    fetched.presetImports !== presetImports
  ) {
    return { values: null };
  }
  return "values" in fetched ? { values: fetched.values } : { values: null, error: fetched.error };
}

/** Tab::reload_config reads the selected preset's edited copy, not the plate config. */
export function SelectedProcessSettings({ name }: { name: string }) {
  const vendors = useApp((state) => state.vendors);
  const imports = useApp((state) => state.presetImports);
  const defs = useApp((state) => state.configDefs);
  const [fetched, setFetched] = useState<{
    name: string;
    vendors: typeof vendors;
    imports: typeof imports;
    values?: OptionMap;
    error?: string;
  }>();
  useEffect(() => {
    if (!defs) return;
    let stale = false;
    void (async () => {
      try {
        const config = await (await presetCatalog()).processConfig(name);
        const values = { ...config, ...(await decodeOptions(defs, config)) };
        if (!stale) setFetched({ name, vendors, imports, values });
      } catch (error) {
        if (!stale) setFetched({ name, vendors, imports, error: (error as Error).message });
      }
    })();
    return () => {
      stale = true;
    };
  }, [defs, name, vendors, imports]);
  const current = fetched?.name === name && fetched.vendors === vendors && fetched.imports === imports ? fetched : null;
  return (
    <ProcessSettings
      values={current?.values ?? null}
      empty={current?.error ?? "Loading process settings…"}
      process={name}
    />
  );
}

/** The process tab's values with its own edits on top. */
export function ProcessSettings({
  values,
  empty,
  process,
}: {
  values: OptionMap | null;
  empty: string;
  process?: string;
}) {
  const overrides = useApp((state) => (process ? state.processDraft : state.overrides));
  const defs = useApp((state) => state.configDefs)!;
  const optionJump = useApp((state) => state.optionJump);
  const globalJump = optionJump?.scope === "process" && optionJump.objectId === undefined ? optionJump : undefined;
  const focusKey = globalJump?.optionKey;
  const focusToken = globalJump?.token;
  const focusPage = globalJump?.page;
  const editedCount = processEdits(overrides).length;
  const [saving, setSaving] = useState(false);
  const imports = useApp((state) => state.presetImports);
  const [deletePrompt, setDeletePrompt] = useState<{ allowed: boolean; message: string } | null>(null);
  const confirmDelete = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    if (deletePrompt && confirmDelete.current && !confirmDelete.current.open) confirmDelete.current.showModal();
  }, [deletePrompt]);
  const { tags, tag, slot, select, input } = useExtruderSwitch(values);
  const [page, setPage] = useState<LayoutPage | null>(null);
  const [syncColumns, setSyncColumns] = useState<{
    columns: { title: string; name: string; slot: number }[];
    source: number;
  } | null>(null);
  const [syncRows, setSyncRows] = useState<{
    columns: { title: string; name: string; slot: number }[];
    source: number;
    rows: SyncRow[];
  } | null>(null);
  const syncKey = JSON.stringify(input);
  const syncInput = useMemo(() => (syncKey === "null" ? null : JSON.parse(syncKey)), [syncKey]);
  useEffect(() => {
    let stale = false;
    if (!syncInput || tags.length === 0) {
      queueMicrotask(() => {
        if (!stale) setSyncColumns(null);
      });
      return () => {
        stale = true;
      };
    }
    void slicer.processExtruderSyncColumns(syncInput, tag).then((columns) => !stale && setSyncColumns(columns));
    return () => {
      stale = true;
    };
  }, [syncInput, tag, tags.length]);
  const openSync = async () => {
    if (!process || !page || !syncColumns || syncColumns.columns.length < 2) return;
    const catalog = await presetCatalog();
    const state = useSyncApp.getState();
    const tokens = await overrideTokens(state.processDraft);
    const options: string[] = [];
    const labels = new Map<string, string>();
    for (const group of page.groups)
      for (const row of group.rows) {
        const opts =
          row.kind === "line" ? row.options.map((option) => option.key) : row.kind === "option" ? [row.key] : [];
        for (const key of opts) {
          options.push(key);
          labels.set(
            key,
            `${page.title} > ${group.title} > ${row.kind === "line" ? row.label : (defs.get(key)?.label ?? key)}`,
          );
        }
      }
    const rows = await catalog.presetSyncVariantRows("process", process, tokens, options, syncColumns);
    if (rows.length === 0) {
      await showNotice(
        "Copy parameters",
        `No modifications need to be copied. ${JSON.stringify({ tokens, columns: syncColumns, options })}`,
      );
      return;
    }
    setSyncRows({
      ...syncColumns,
      rows: rows.map((row) => ({
        option: row.option,
        label: labels.get(row.option) ?? row.option,
        values: row.values,
      })),
    });
  };
  const applySync = async (ticked: [string, number][]) => {
    if (!process || !syncRows) return;
    const catalog = await presetCatalog();
    const state = useSyncApp.getState();
    const tokens = await overrideTokens(state.processDraft);
    const config = await catalog.presetSyncVariantApply("process", process, tokens, syncRows, ticked);
    const synced = await overridesFromConfig("process", process, config);
    useSyncApp.setState(({ slice }) => ({ processDraft: synced, ...invalidatedSlices(slice) }));
    setSyncRows(null);
  };
  const filamentSlots = useFilamentSlotDescriptors();
  useEffect(() => {
    if (!process || !values) return;
    useApp.setState({ processBaseValues: { process, values } });
  }, [process, values]);
  useEffect(() => {
    if (!values) return;
    normalizeFilamentSelectors(values, filamentSlots);
  }, [values, filamentSlots]);
  return (
    <div className="process" data-testid="process-settings">
      {syncRows && (
        <SyncExtruderDialog
          columns={syncRows.columns}
          source={syncRows.source}
          rows={syncRows.rows}
          onYes={(ticked) => void applySync(ticked)}
          onNo={() => setSyncRows(null)}
        />
      )}
      {editedCount > 0 && (
        <div className="process-edited" data-testid="process-edited">
          <span>
            {editedCount} modified {editedCount === 1 ? "option" : "options"}
          </span>
          <button className="link-button" onClick={resetOverrides}>
            Reset all
          </button>
        </div>
      )}
      {process && values && (
        <button className="link-button" onClick={() => setSaving(true)}>
          Save As
        </button>
      )}
      {process && importedNames(imports, "process").has(process) && (
        <button
          className="link-button"
          type="button"
          onClick={() => {
            void presetCatalog()
              .then((catalog) => catalog.presetDeletePrompt("process", process))
              .then((prompt) => setDeletePrompt(prompt));
          }}
        >
          Delete
        </button>
      )}
      {process && saving && <SaveProcessDialog source={process} onClose={() => setSaving(false)} />}
      {deletePrompt && process && (
        <dialog
          ref={confirmDelete}
          className="dialog"
          aria-labelledby="delete-process-title"
          onClose={() => setDeletePrompt(null)}
          onCancel={(event) => {
            event.preventDefault();
            setDeletePrompt(null);
          }}
        >
          <DialogHeader id="delete-process-title" title="Delete Preset" close={() => confirmDelete.current?.close()} />
          <div className="dialog-body">
            <p style={{ whiteSpace: "pre-line" }}>{deletePrompt.message}</p>
          </div>
          <footer className="dialog-footer">
            {deletePrompt.allowed ? (
              <>
                <button
                  type="button"
                  className="button primary"
                  autoFocus
                  onClick={() => confirmDelete.current?.close()}
                >
                  No
                </button>
                <button
                  type="button"
                  className="button"
                  onClick={() => {
                    confirmDelete.current?.close();
                    void deleteProcessPreset(process);
                  }}
                >
                  Yes
                </button>
              </>
            ) : (
              <button type="button" className="button primary" onClick={() => confirmDelete.current?.close()}>
                OK
              </button>
            )}
          </footer>
        </dialog>
      )}
      <SettingsPages
        pages={PROCESS_PAGES}
        empty={empty}
        context={values && { values, overrides, variantSlot: slot }}
        onPage={setPage}
        switcher={
          tags.length > 0 && (
            <>
              <ExtruderSwitch tags={tags} tag={tag} select={select} />
              <button
                type="button"
                className="preset-edit sync-extruder-button"
                aria-label="Synchronize parameters"
                title="Synchronize the modification of parameters to the corresponding parameters of another extruder."
                disabled={!syncColumns || syncColumns.columns.length < 2}
                onClick={() => void openSync().catch((error: unknown) => showNotice("Error", String(error)))}
              >
                <OrcaIcon name="compare" size={14} />
              </button>
            </>
          )
        }
        focusKey={focusKey}
        focusToken={focusToken}
        ruleKind="process"
        focusPage={focusPage}
      />
    </div>
  );
}
