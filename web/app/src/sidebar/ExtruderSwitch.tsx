import type { OptionMap, ProcessExtruderSwitch, ProcessExtruderSwitchInput, SyncColumns } from "@ares-slicer/wasm";
import { useEffect, useState } from "react";
import { useShallow } from "zustand/react/shallow";
import { extruderState } from "../state/extruders";
import { slicer } from "../state/slicer";
import { useApp } from "../state/store";
import { stringList } from "./options";

/**
 * The print tab's extruder switch (Tab::update_extruder_variants, Tab.cpp:8937–9002) for the process
 * `values`: its tags, the selected one, and the vector slot the bound rows show (Tab::switch_excluder).
 */
export function useExtruderSwitch(values: OptionMap | null) {
  const panel = useApp((state) => state.printerPanel);
  const volumeTypes = useApp(useShallow(() => extruderState().volumeTypes));
  const input: ProcessExtruderSwitchInput | null =
    panel && values
      ? {
          modelId: panel.info.model_id,
          bbl: panel.bbl,
          extruderCount: panel.nozzleDiameters.length,
          extruderType: panel.extruderTypes,
          extruderVariantList: panel.extruderVariants,
          nozzleVolumeType: volumeTypes,
          printExtruderId: stringList(values, "print_extruder_id"),
          printExtruderVariant: stringList(values, "print_extruder_variant"),
        }
      : null;
  const key = JSON.stringify(input);
  const [fetched, setFetched] = useState<{ key: string; model: ProcessExtruderSwitch }>();
  useEffect(() => {
    const request = JSON.parse(key) as ProcessExtruderSwitchInput | null;
    if (!request) return;
    let stale = false;
    void slicer.processExtruderSwitch(request).then((model) => !stale && setFetched({ key, model }));
    return () => {
      stale = true;
    };
  }, [key]);
  const model = fetched?.key === key ? fetched.model : null;
  // A tag without a slot for its variant keeps the current binding (Tab.cpp:9316–9317).
  const [selection, setSelection] = useState<{ tag: number; slot: number | null }>({ tag: 0, slot: null });
  const tags = model?.tags ?? [];
  const tag = selection.tag < tags.length ? selection.tag : 0;
  const slot = (tags.length ? tags[tag].slot : (model?.slot ?? null)) ?? selection.slot ?? undefined;
  const select = (next: number) => setSelection(({ slot: bound }) => ({ tag: next, slot: tags[next].slot ?? bound }));
  const syncKey = tags.length > 0 ? `${tag}:${key}` : null;
  const [sync, setSync] = useState<{ key: string; columns: SyncColumns }>();
  useEffect(() => {
    if (syncKey === null) return;
    let stale = false;
    void slicer
      .processExtruderSyncColumns(JSON.parse(key) as ProcessExtruderSwitchInput, tag)
      .then((columns) => !stale && setSync({ key: syncKey, columns }));
    return () => {
      stale = true;
    };
  }, [key, syncKey, tag]);
  return { tags, tag, slot, select, sync: sync !== undefined && sync.key === syncKey ? sync.columns : null };
}

/** The `MultiSwitchButton` of the print tab (Tab.cpp:560–605). */
export function ExtruderSwitch({
  tags,
  tag,
  select,
}: Pick<ReturnType<typeof useExtruderSwitch>, "tags" | "tag" | "select">) {
  return (
    <div className="process-tabs extruder-switch" role="radiogroup" aria-label="Extruder variant">
      {tags.map(({ label }, index) => (
        <button
          key={label}
          type="button"
          role="radio"
          aria-checked={index === tag}
          className={index === tag ? "process-tab active" : "process-tab"}
          onClick={() => select(index)}
        >
          {label}
        </button>
      ))}
    </div>
  );
}
