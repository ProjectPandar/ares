import type { OptionMap, OptionValue, ProjectSettings } from "@ares-slicer/wasm";
import { useMemo, useState } from "react";
import { type PresetSelection, useApp } from "../state/store";
import { tabValues } from "../state/typedSettings";
import {
  type ModelTarget,
  modelPages,
  resetModelTarget,
  targetEditWriter,
  targetRuleWriter,
  useModelTarget,
  useTargetObject,
} from "./modelTarget";
import { ExtruderSwitch, useExtruderSwitch } from "./ExtruderSwitch";
import { SettingsPages } from "./SettingsPages";
import { usePresetValues } from "./ProcessSettings";

export const useProcessObject = useTargetObject;

export function ObjectSupportSettings({
  settings,
  selection,
}: {
  settings: ProjectSettings | null;
  selection: PresetSelection | null;
}) {
  const typed = useApp((state) => state.typedSettings);
  const overrides = useApp((state) => (selection ? state.processDraft : state.overrides));
  if (selection) return <PresetModelSettings selection={selection} overrides={overrides} />;
  const values = settings && typed ? tabValues(settings, typed, "process") : null;
  return <ModelSettings values={values} overrides={overrides} />;
}

function PresetModelSettings({
  selection,
  overrides,
}: {
  selection: PresetSelection;
  overrides: Record<string, OptionValue>;
}) {
  const { values } = usePresetValues(selection);
  return <ModelSettings values={values} overrides={overrides} />;
}

function targetTitle(target: ModelTarget, objectName: string): string {
  if (target.kind === "part") {
    const scene = useApp.getState().scene;
    const volume = scene?.objects
      .find((object) => object.id === target.objectId)
      ?.volumes.find((item) => item.id === target.volumeId);
    return volume?.name || "Part";
  }
  if (target.kind === "heightRange") return `Range ${target.min.toFixed(2)}-${target.max.toFixed(2)} (mm)`;
  return objectName;
}

function ModelSettings({
  values,
  overrides,
}: {
  values: OptionMap | null;
  overrides: Record<string, OptionValue> | undefined;
}) {
  const global = useMemo(() => ({ ...(values ?? {}), ...(overrides ?? {}) }), [values, overrides]);
  const target = useModelTarget(global);
  const scene = useApp((state) => state.scene);
  const optionJump = useApp((state) => state.optionJump);
  const busy = useApp(({ arranging, slice }) => arranging || slice.status === "slicing");
  const [pending, setPending] = useState(false);
  const pages = useMemo(() => (target ? modelPages(target.kind, target.keys) : []), [target]);
  const writer = useMemo(() => (target ? targetRuleWriter(target) : undefined), [target]);
  const { tags, tag, slot, select } = useExtruderSwitch(global);
  if (!target) return null;
  const object = scene?.objects.find((item) => item.id === target.objectId);
  const jumpKey =
    optionJump?.scope === "process" && optionJump.objectId === target.objectId ? optionJump.optionKey : undefined;
  const jumpToken =
    optionJump?.scope === "process" && optionJump.objectId === target.objectId ? optionJump.token : undefined;
  const edited = Object.values(target.options).some((value) =>
    Array.isArray(value)
      ? value.some((entry) => entry !== null && entry !== undefined)
      : value !== null && value !== undefined,
  );
  const reset = async () => {
    setPending(true);
    try {
      await resetModelTarget(target);
    } finally {
      setPending(false);
    }
  };
  return (
    <div className="process" data-testid="object-process-settings" aria-busy={busy || pending}>
      <div className="process-edited">
        <span>{targetTitle(target, object?.name ?? "")}</span>
        <span>{edited ? "Overridden" : "Inherited"}</span>
        <button className="link-button" disabled={busy || pending || !edited} onClick={() => void reset()}>
          Reset Options
        </button>
      </div>
      <SettingsPages
        key={target.kind}
        rememberAs={`object-${target.kind}`}
        pages={pages}
        empty=""
        context={{
          values: target.inherited,
          overrides: target.options,
          keys: target.keys,
          variantSlot: slot,
          ruleEditWriter: (key) => targetEditWriter(target, key),
          supportReset: target.kind === "object",
        }}
        switcher={tags.length > 0 && <ExtruderSwitch tags={tags} tag={tag} select={select} />}
        focusKey={jumpKey}
        focusToken={jumpToken}
        ruleKind={target.kind}
        ruleWriter={writer}
      />
    </div>
  );
}
