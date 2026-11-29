import type { OptionMap } from "@ares-slicer/wasm";
import { useEffect, useState } from "react";
import { resetOverrides } from "../state/actions";
import { presetCatalog } from "../state/presetCatalog";
import { type CompatibleState, useApp } from "../state/store";
import { decodeOptions } from "../state/typedSettings";
import { SaveProcessDialog } from "./SaveProcessDialog";
import { SettingsPages } from "./SettingsPages";
import { PROCESS_PAGES } from "./processLayout";

/** Tab::reload_config reads the selected preset's edited copy, not the plate config. */
export function SelectedProcessSettings({ name }: { name: string }) {
  const vendors = useApp((state) => state.vendors);
  const compatibilitySettled = useApp(({ compatible }: { compatible: CompatibleState | null }) => {
    switch (compatible?.status) {
      case "filtering":
        return false;
      case "done":
      case "error":
      case undefined:
        // An existing selection remains editable when filtering did not start or failed.
        return true;
    }
  });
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
    if (!defs || !compatibilitySettled) return;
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
  }, [compatibilitySettled, defs, name, vendors, imports]);
  const current =
    compatibilitySettled && fetched?.name === name && fetched.vendors === vendors && fetched.imports === imports
      ? fetched
      : null;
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
  const editedCount = Object.keys(overrides).length;
  const [saving, setSaving] = useState(false);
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
      <SettingsPages pages={PROCESS_PAGES} empty={empty} context={values && { values, overrides }} />
    </div>
  );
}
