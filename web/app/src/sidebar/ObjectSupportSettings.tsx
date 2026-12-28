import type { OptionMap, OptionValue, PlaterLayout, ProjectSettings } from "@ares-slicer/wasm";
import { useEffect, useRef, useState } from "react";
import { applyLayout } from "../state/plates";
import { type PresetSelection, useApp } from "../state/store";
import { tabValues } from "../state/typedSettings";
import { discardSnapshot, takeSnapshot } from "../state/undoRedo";
import { filamentOptionEditable, filamentOptionVisible, isFilamentSelectorKey } from "./dynamicFilamentList";
import { OptionField } from "./OptionField";
import { usePresetValues } from "./ProcessSettings";

/** The object tab's Frequent page fields before Enable support (Tab.cpp:3778-3780). */
const FREQUENT = ["layer_height", "sparse_infill_density", "wall_loops"];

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
  if (selection) return <PresetObjectSupport selection={selection} overrides={overrides} />;
  const values = settings && typed ? tabValues(settings, typed, "process") : null;
  return <SupportControl values={values} overrides={overrides} />;
}

function PresetObjectSupport({
  selection,
  overrides,
}: {
  selection: PresetSelection;
  overrides: Record<string, OptionValue>;
}) {
  const { values } = usePresetValues(selection);
  return <SupportControl values={values} overrides={overrides} />;
}

function SupportControl({ values, overrides }: { values: OptionMap | null; overrides: Record<string, OptionValue> }) {
  const object = useProcessObject();
  const defs = useApp((state) => state.configDefs);
  const optionJump = useApp((state) => state.optionJump);
  const busy = useApp(({ arranging, slice }) => arranging || slice.status === "slicing");
  const [pending, setPending] = useState(false);
  const jumpKey =
    optionJump?.scope === "process" && optionJump.objectId === object?.id ? optionJump.optionKey : undefined;
  const jumpToken =
    optionJump?.scope === "process" && optionJump.objectId === object?.id ? optionJump.token : undefined;
  const appliedJump = useRef<number | undefined>(undefined);
  useEffect(() => {
    if (!jumpKey || jumpToken === undefined || appliedJump.current === jumpToken) return;
    let frame = 0;
    let quiet = 0;
    let observer: MutationObserver | null = null;
    const field = () =>
      document.querySelector(
        `[data-testid="object-process-settings"] [data-option="${CSS.escape(jumpKey)}"]`,
      ) as HTMLElement | null;
    const stop = () => {
      cancelAnimationFrame(frame);
      observer?.disconnect();
    };
    const tick = () => {
      const target = field();
      if (!target) {
        frame = requestAnimationFrame(tick);
        return;
      }
      if (appliedJump.current !== jumpToken) {
        appliedJump.current = jumpToken;
        target.scrollIntoView({ block: "center" });
        target.focus();
        quiet = 0;
      } else if (document.activeElement === target) {
        target.scrollIntoView({ block: "center" });
      } else {
        stop();
        return;
      }
      if (++quiet > 4) {
        stop();
        return;
      }
      frame = requestAnimationFrame(tick);
    };
    frame = requestAnimationFrame(tick);
    const sidebar = document.querySelector('[data-testid="sidebar"]');
    if (sidebar) {
      observer = new MutationObserver(() => {
        quiet = 0;
      });
      observer.observe(sidebar, { childList: true, subtree: true, attributes: true });
    }
    return stop;
  }, [jumpKey, jumpToken]);
  if (!object) return null;
  const global = (key: string) => overrides[key] ?? values?.[key];
  const options = object.options ?? {};
  const effective: Record<string, unknown> = { ...(values ?? {}), ...overrides, ...options };
  const locked = (key: string) => isFilamentSelectorKey(key) && !filamentOptionEditable(key, effective);
  const edit = async (snapshot: string, change: (index: number) => Promise<PlaterLayout>) => {
    const { plater, currentPlate, scene } = useApp.getState();
    const index = scene!.objects.findIndex(({ id }) => id === object.id);
    if (!plater || index === -1) return;
    setPending(true);
    takeSnapshot(snapshot);
    try {
      const layout = await change(index);
      if (useApp.getState().plater === plater) applyLayout(layout, currentPlate);
    } catch {
      if (useApp.getState().plater === plater) await discardSnapshot();
    } finally {
      setPending(false);
    }
  };
  // TabPrintModel::on_value_change (Tab.cpp:3977-4055): a field sets its key on the object, its revert erases it.
  const setOption = (key: string, value: OptionValue | undefined) =>
    void edit(`Change Option ${key}`, (index) =>
      useApp.getState().plater!.setObjectOption(index, key, value === undefined ? undefined : String(value)),
    );
  const setSupport = (enabled: boolean | undefined) => {
    if ((object.enableSupport ?? undefined) === enabled) return;
    void edit("Change Option enable_support", (index) => useApp.getState().plater!.setObjectSupport(index, enabled));
  };
  const supportGlobal = global("enable_support");
  const supportInherited = object.enableSupport == null;
  const inherited = Object.keys(options).length === 0;
  return (
    <div className="process" data-testid="object-process-settings">
      <div className="process-edited">
        <span>{object.name}</span>
        <span>{inherited ? "Inherited" : "Overridden"}</span>
        {/* The ObjectList editing column's reset (GUI_ObjectList.cpp:6829-6836, Tab.cpp:3927-3940). */}
        <button
          className="link-button"
          disabled={busy || pending || inherited}
          onClick={() => void edit("Reset Options", (index) => useApp.getState().plater!.resetObjectOptions(index))}
        >
          Reset Options
        </button>
      </div>
      {FREQUENT.filter((key) => defs.has(key) && global(key) !== undefined).map((key) => {
        const def = defs.get(key)!;
        return (
          <OptionField
            key={key}
            def={def}
            label={def.label ?? key}
            original={global(key)}
            edited={options[key]}
            readOnly={busy || pending}
            disabled={locked(key)}
            onWrite={(value) => setOption(key, value)}
          />
        );
      })}
      {jumpKey && !FREQUENT.includes(jumpKey) && defs.has(jumpKey) && filamentOptionVisible(jumpKey, effective) && (
        <OptionField
          key={jumpKey}
          def={defs.get(jumpKey)!}
          label={defs.get(jumpKey)!.label ?? jumpKey}
          original={global(jumpKey)}
          edited={options[jumpKey]}
          readOnly={busy || pending}
          disabled={locked(jumpKey)}
          onWrite={(value) => setOption(jumpKey, value)}
        />
      )}
      <div className="process-edited">
        <label>
          <input
            type="checkbox"
            checked={object.enableSupport ?? (supportGlobal === true || supportGlobal === "1")}
            disabled={busy || pending || (supportInherited && supportGlobal === undefined)}
            onChange={(event) => setSupport(event.currentTarget.checked)}
          />{" "}
          Enable support
        </label>
        <button
          className="link-button"
          aria-label="Reset Enable support"
          disabled={busy || pending || supportInherited}
          onClick={() => setSupport(undefined)}
        >
          Reset
        </button>
      </div>
    </div>
  );
}
