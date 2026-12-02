import type { OptionValue, ProjectSettings } from "@ares-slicer/wasm";
import { useState } from "react";
import { applyLayout } from "../state/plates";
import { type PresetSelection, useApp } from "../state/store";
import { tabValues } from "../state/typedSettings";
import { takeSnapshot } from "../state/undoRedo";
import { usePresetValues } from "./ProcessSettings";

export function useProcessObject() {
  const scene = useApp((state) => state.scene);
  const selected = useApp((state) => state.filamentSelection);
  const target = selected[0];
  if (selected.length !== 1 || target.volume !== undefined || target.instance !== undefined) return undefined;
  return scene?.objects.find(({ id }) => id === target.object);
}

export function ObjectSupportSettings({
  settings,
  selection,
}: {
  settings: ProjectSettings | null;
  selection: PresetSelection | null;
}) {
  const typed = useApp((state) => state.typedSettings);
  const overrides = useApp((state) => (selection ? state.processDraft : state.overrides));
  if (selection) return <PresetObjectSupport selection={selection} override={overrides.enable_support} />;
  const values = settings && typed ? tabValues(settings, typed, "process") : null;
  return <SupportControl global={overrides.enable_support ?? values?.enable_support} />;
}

function PresetObjectSupport({ selection, override }: { selection: PresetSelection; override?: OptionValue }) {
  const { values } = usePresetValues(selection);
  return <SupportControl global={override ?? values?.enable_support} />;
}

function SupportControl({ global }: { global?: OptionValue }) {
  const object = useProcessObject();
  const busy = useApp(({ arranging, slice }) => arranging || slice.status === "slicing");
  const [pending, setPending] = useState(false);
  if (!object) return null;
  const inherited = object.enableSupport == null;
  const edit = async (enabled: boolean | undefined) => {
    const { plater, currentPlate, scene } = useApp.getState();
    const index = scene!.objects.findIndex(({ id }) => id === object.id);
    if (!plater || index === -1 || (object.enableSupport ?? undefined) === enabled) return;
    setPending(true);
    try {
      takeSnapshot("Change Option enable_support");
      const layout = await plater.setObjectSupport(index, enabled);
      if (useApp.getState().plater === plater) applyLayout(layout, currentPlate);
    } finally {
      setPending(false);
    }
  };
  return (
    <div className="process" data-testid="object-process-settings">
      <div className="process-edited">
        <span>{object.name}</span>
        <span>{inherited ? "Inherited" : "Overridden"}</span>
      </div>
      <div className="process-edited">
        <label>
          <input
            type="checkbox"
            checked={object.enableSupport ?? (global === true || global === "1")}
            disabled={busy || pending || (inherited && global === undefined)}
            onChange={(event) => void edit(event.currentTarget.checked)}
          />{" "}
          Enable support
        </label>
        <button
          className="link-button"
          aria-label="Reset Enable support"
          disabled={busy || pending || inherited}
          onClick={() => void edit(undefined)}
        >
          Reset
        </button>
      </div>
    </div>
  );
}
