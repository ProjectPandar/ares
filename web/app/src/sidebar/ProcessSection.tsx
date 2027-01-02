import type { ProjectSettings } from "@ares-slicer/wasm";
import { useEffect, useState } from "react";
import { OrcaIcon } from "../shell/icons";
import { importedNames, presetSliceBlocker, selectProcess } from "../state/presets";
import { type CompatibleState, useApp } from "../state/store";
import { clearOptionJump } from "../state/warningLinks";
import { tabValues } from "../state/typedSettings";
import { ModeSwitch } from "./ModeSwitch";
import { ObjectSupportSettings, useProcessObject } from "./ObjectSupportSettings";
import { type PresetGroup, PresetCombo } from "./PresetCombo";
import { ProcessSettings, useSelectedProcess } from "./ProcessSettings";
import { openObjectTable } from "../state/objectTable";
import { project, Section } from "./Section";
import { firstString } from "./options";

/** Compatible names of one kind, imported ones under "User presets" and the rest under "System presets". */
function compatibleGroups(
  compatible: CompatibleState | null,
  names: "processes" | "filaments",
  user: Set<string>,
): PresetGroup[] {
  if (compatible?.status !== "done") return [];
  const all = compatible.presets[names];
  return [
    { title: "User presets", presets: all.filter((name) => user.has(name)).map((name) => ({ name })) },
    { title: "System presets", presets: all.filter((name) => !user.has(name)).map((name) => ({ name })) },
  ];
}

export function ProcessSection({ settings, onCompare }: { settings: ProjectSettings | null; onCompare?: () => void }) {
  const scene = useApp((state) => state.scene);
  const imports = useApp((state) => state.presetImports);
  const selection = useApp((state) => state.presetSelection);
  const selected = useSelectedProcess(selection?.process || undefined);
  const compatible = useApp((state) => state.compatible);
  const typed = useApp((state) => state.typedSettings);
  const object = useProcessObject();
  const optionJump = useApp((state) => state.optionJump);
  const file = useApp((state) => state.file);
  const [objectScope, setObjectScope] = useState<{ file: typeof file; editing: boolean }>({
    file,
    editing: false,
  });
  useEffect(() => {
    if (!optionJump || optionJump.scope !== "process") return;
    queueMicrotask(() => setObjectScope({ file, editing: optionJump.objectId !== undefined }));
  }, [file, optionJump]);
  const editingObject = objectScope.file === file && objectScope.editing && !!object;
  const process =
    firstString(settings?.process, "print_settings_id") ?? firstString(settings?.project, "print_settings_id");
  return (
    // ParamsPanel top panel: the process tab's ModeSwitchButton (ParamsPanel.cpp:281).
    <Section
      icon={<OrcaIcon name="process" />}
      title="Process"
      extra={
        <>
          <button
            type="button"
            className="preset-edit compare-trigger"
            aria-label="Compare presets"
            title="Compare presets"
            disabled={!selection}
            onClick={onCompare}
          >
            <OrcaIcon name="compare" size={16} />
          </button>
          <button
            className="link-button"
            aria-label="View all object's settings"
            title="View all object's settings"
            disabled={!scene}
            onClick={() => openObjectTable()}
          >
            Table
          </button>
          {object && (
            <button
              className="link-button"
              aria-label="Object process settings"
              aria-pressed={editingObject}
              onClick={() => {
                clearOptionJump();
                setObjectScope({ file, editing: !editingObject });
              }}
            >
              Objects
            </button>
          )}
        </>
      }
      action={<ModeSwitch />}
    >
      {editingObject ? (
        <ObjectSupportSettings settings={settings} selection={selection} />
      ) : selection ? (
        <>
          <PresetCombo
            label="Process preset"
            value={selection.process}
            placeholder="Select a process preset"
            groups={compatibleGroups(compatible, "processes", importedNames(imports, "process"))}
            onSelect={(name) => void selectProcess(name)}
          />
          {scene && presetSliceBlocker(selection, scene) && (
            <div className="side-empty" data-testid="preset-slice-blocker">
              {presetSliceBlocker(selection, scene)}.
            </div>
          )}
          {selection.process ? (
            <ProcessSettings
              key={selection.process}
              values={selected?.values ?? null}
              empty={selected?.error ?? "Loading process settings…"}
              process={selection.process}
            />
          ) : (
            <ProcessSettings values={null} empty="Select a process preset to edit its settings" />
          )}
        </>
      ) : (
        <>
          <PresetCombo
            label="Process preset"
            value={process}
            groups={[project(process)]}
            placeholder="No process preset"
          />
          <ProcessSettings
            values={settings && typed && tabValues(settings, typed, "process")}
            empty="Settings appear after importing a 3MF project"
          />
        </>
      )}
    </Section>
  );
}
