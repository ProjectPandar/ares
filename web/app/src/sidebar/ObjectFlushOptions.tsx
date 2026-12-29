import type { OptionMap, OptionValue } from "@ares-slicer/wasm";
import { useState } from "react";
import { applyLayout } from "../state/plates";
import { type PresetSelection, useApp } from "../state/store";
import { tabValues } from "../state/typedSettings";
import { usePresetValues } from "./ProcessSettings";

import "./filamentAssignment.css";

/** `FREQ_SETTINGS_BUNDLE_FFF["Flush options"]` (GUI_Factories.cpp:95) and their items' labels (:1226-1275). */
const ITEMS = [
  ["flush_into_infill", "Flush into objects' infill"],
  ["flush_into_objects", "Flush into this object"],
  ["flush_into_support", "Flush into objects' support"],
] as const;

const on = (value: OptionValue | undefined) => value === true || value === "1";

type Props = { object: number; onClose: () => void };

/**
 * The object menu's Flush Options (MenuFactory::append_menu_items_flush_options, GUI_Factories.cpp:1218-1276) for the
 * object at `object`. An item reads the object's key, else the process tab's value (`prints.get_edited_preset()`).
 */
export function ObjectFlushOptions(props: Props) {
  const selection = useApp((state) => state.presetSelection);
  const overrides = useApp((state) => (selection ? state.processDraft : state.overrides));
  const settings = useApp((state) => state.scene?.settings ?? null);
  const typed = useApp((state) => state.typedSettings);
  if (selection) return <PresetFlushOptions selection={selection} overrides={overrides} {...props} />;
  const values = settings && typed ? tabValues(settings, typed, "process") : null;
  return <FlushOptions values={values} overrides={overrides} {...props} />;
}

function PresetFlushOptions({
  selection,
  ...rest
}: Props & { selection: PresetSelection; overrides: Record<string, OptionValue> }) {
  const { values } = usePresetValues(selection);
  return <FlushOptions values={values} {...rest} />;
}

function FlushOptions({
  values,
  overrides,
  object,
  onClose,
}: Props & { values: OptionMap | null; overrides: Record<string, OptionValue> }) {
  const [open, setOpen] = useState(false);
  const options = useApp((state) => state.scene?.objects[object]?.options);
  const slicing = useApp((state) => state.slice.status === "slicing");
  const global = (key: string) => (overrides[key] ?? values?.[key]) as OptionValue | undefined;
  // can_flush (GUI_Factories.cpp:1222-1225).
  const disabled = slicing || !on(global("enable_prime_tower"));
  // set_key_value of the negation, without a snapshot (GUI_Factories.cpp:1226-1233).
  const toggle = async (key: string, checked: boolean) => {
    onClose();
    const { plater, currentPlate } = useApp.getState();
    if (!plater) return;
    const layout = await plater.setObjectOption(object, key, checked ? "0" : "1");
    if (useApp.getState().plater === plater) applyLayout(layout, currentPlate);
  };
  return (
    <div className="assign-filament" role="presentation">
      <button
        type="button"
        role="menuitem"
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
        onKeyDown={(event) => {
          if (event.key === "ArrowRight") {
            event.preventDefault();
            setOpen(true);
          }
        }}
      >
        Flush Options
        <span aria-hidden="true">›</span>
      </button>
      {open && (
        <div className="assign-filament-choices" role="menu" aria-label="Flush Options">
          {ITEMS.map(([key, label]) => {
            const checked = on(options?.[key] ?? global(key));
            return (
              <button
                key={key}
                type="button"
                role="menuitemcheckbox"
                aria-checked={checked}
                disabled={disabled}
                onClick={() => void toggle(key, checked)}
              >
                <span aria-hidden="true">{checked ? "✓" : ""}</span>
                {label}
              </button>
            );
          })}
        </div>
      )}
    </div>
  );
}
