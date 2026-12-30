import { useEffect, useRef, useState } from "react";
import { presetCatalog } from "../state/presetCatalog";
import { initialSaveName, presetNameContext } from "../sidebar/presetSaveContext";
import type { UnsavedSection } from "../state/unsavedChanges";
import { SavePresetFields } from "../sidebar/SavePresetFields";
import { DialogHeader } from "./DialogHeader";

export interface SaveNameOptions {
  overwrite?: boolean;
  detach?: boolean;
  save_to_project?: boolean;
}

interface FieldState {
  section: UnsavedSection;
  info: import("@ares-slicer/wasm").PresetInfo;
  name: string;
  project: boolean;
  detach: boolean;
  status?: "valid" | "warning" | "invalid";
  message?: string;
  overwrite?: boolean;
}

const KIND_LABEL = { process: "Process", filament: "Filament", machine: "Printer" } as const;

export function PresetSaveNamesDialog({
  sections,
  onCancel,
  onConfirm,
}: {
  sections: { section: UnsavedSection; info: import("@ares-slicer/wasm").PresetInfo }[];
  onCancel: () => void;
  onConfirm: (names: Record<string, string>, options: Record<string, SaveNameOptions>) => Promise<void>;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [fields, setFields] = useState<FieldState[]>(() =>
    sections.map(({ section, info }) => ({
      section,
      info,
      name: initialSaveName(section.source, info),
      project: info.project_embedded,
      detach: false,
    })),
  );
  const [busy, setBusy] = useState(false);
  const [saveError, setSaveError] = useState<string>();
  useEffect(() => {
    if (dialog.current && !dialog.current.open) dialog.current.showModal();
  }, []);
  const namesKey = fields.map((field) => field.name).join("\0");
  useEffect(() => {
    let stale = false;
    const names = namesKey.split("\0");
    void Promise.all(
      sections.map(async ({ section }, index) => {
        const name = names[index] ?? "";
        if (!name) return null;
        try {
          const check = await (
            await presetCatalog()
          ).presetCheckName(section.kind, name, section.source, presetNameContext());
          return {
            name,
            status: check.status,
            message: check.message,
            overwrite: check.overwrite,
            projectEmbedded: check.project_embedded,
          };
        } catch (cause) {
          return { name, status: "invalid" as const, message: (cause as Error).message };
        }
      }),
    ).then((results) => {
      if (stale) return;
      setFields((current) =>
        current.map((field, index) => {
          const checked = results[index];
          return checked && checked.name === field.name
            ? {
                ...field,
                status: checked.status,
                message: checked.message,
                overwrite: checked.overwrite,
                project: checked.overwrite ? checked.projectEmbedded : field.project,
              }
            : field;
        }),
      );
    });
    return () => {
      stale = true;
    };
  }, [namesKey, sections]);
  const invalid = fields.some((field) => !field.name || field.status === "invalid");
  async function confirm() {
    if (invalid || busy) return;
    setBusy(true);
    setSaveError(undefined);
    try {
      await onConfirm(
        Object.fromEntries(fields.map((field) => [field.section.id, field.name])),
        Object.fromEntries(
          fields.map((field) => [
            field.section.id,
            {
              overwrite: field.overwrite === true,
              detach: field.detach,
              save_to_project: field.overwrite ? field.info.project_embedded : field.project,
            },
          ]),
        ),
      );
    } catch (cause) {
      setSaveError((cause as Error).message);
      setBusy(false);
    }
  }
  return (
    <dialog
      ref={dialog}
      className="dialog"
      aria-labelledby="unsaved-save-title"
      onCancel={(event) => {
        event.preventDefault();
        if (!busy) onCancel();
      }}
    >
      <DialogHeader id="unsaved-save-title" title="Save preset" close={busy ? undefined : onCancel} />
      <form
        onSubmit={(event) => {
          event.preventDefault();
          void confirm();
        }}
      >
        <div className="dialog-body">
          {fields.map((field, index) => (
            <div className="save-preset-entry" key={field.section.id}>
              <SavePresetFields
                source={field.section.source}
                info={field.info}
                nameLabel={fields.length === 1 ? "Preset name" : `${KIND_LABEL[field.section.kind]} preset name`}
                name={field.name}
                nameDisabled={busy}
                onName={(name) =>
                  setFields((current) =>
                    current.map((item, at) =>
                      at === index ? { ...item, name, status: undefined, message: undefined } : item,
                    ),
                  )
                }
                message={field.name && field.status === "invalid" ? field.message : undefined}
                existing={field.overwrite === true}
                project={field.project}
                setProject={(project) =>
                  setFields((current) => current.map((item, at) => (at === index ? { ...item, project } : item)))
                }
                detach={field.detach}
                setDetach={(detach) =>
                  setFields((current) => current.map((item, at) => (at === index ? { ...item, detach } : item)))
                }
                busy={busy}
                radioName={`unsaved-save-destination-${index}`}
              />
            </div>
          ))}
          {saveError && <p role="alert">{saveError}</p>}
        </div>
        <footer className="dialog-footer">
          <button type="button" className="button" disabled={busy} onClick={onCancel}>
            Cancel
          </button>
          <button className="button primary" disabled={invalid || busy}>
            OK
          </button>
        </footer>
      </form>
    </dialog>
  );
}
