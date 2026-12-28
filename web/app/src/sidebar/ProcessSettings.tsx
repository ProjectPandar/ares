import type { OptionMap } from "@ares-slicer/wasm";
import { useEffect, useState } from "react";
import { resetOverrides } from "../state/actions";
import { normalizeFilamentSelectors } from "../state/filamentAssignment";
import { presetCatalog } from "../state/presetCatalog";
import { presetValues } from "../state/presetSlice";
import { presetSliceBlocker } from "../state/presets";
import { type ModelFile, type PresetSelection, useApp } from "../state/store";
import { decodeOptions, tabValues } from "../state/typedSettings";
import { ExtruderSwitch, useExtruderSwitch } from "./ExtruderSwitch";
import { useFilamentSlotDescriptors } from "./filamentOptions";
import { SaveProcessDialog } from "./SaveProcessDialog";
import { SettingsPages } from "./SettingsPages";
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
  const optionJump = useApp((state) => state.optionJump);
  const globalJump = optionJump?.scope === "process" && optionJump.objectId === undefined ? optionJump : undefined;
  const focusKey = globalJump?.optionKey;
  const focusToken = globalJump?.token;
  const editedCount = Object.keys(overrides).length;
  const [saving, setSaving] = useState(false);
  const { tags, tag, slot, select } = useExtruderSwitch(values);
  const scene = useApp((state) => state.scene);
  const typed = useApp((state) => state.typedSettings);
  const filamentSlots = useFilamentSlotDescriptors();
  useEffect(() => {
    if (!values) return;
    const projectValues = scene?.settings && typed ? tabValues(scene.settings, typed, "process") : null;
    normalizeFilamentSelectors(values, projectValues, filamentSlots);
  }, [values, scene?.settings, typed, filamentSlots]);
  return (
    <div className="process" data-testid="process-settings">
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
      {process && saving && <SaveProcessDialog source={process} onClose={() => setSaving(false)} />}
      <SettingsPages
        pages={PROCESS_PAGES}
        empty={empty}
        context={values && { values, overrides, variantSlot: slot }}
        switcher={tags.length > 0 && <ExtruderSwitch tags={tags} tag={tag} select={select} />}
        focusKey={focusKey}
        focusToken={focusToken}
      />
    </div>
  );
}
