import { useEffect, useRef, useState } from "react";
import type { PresetExportChoices, PresetExportKind } from "@ares-slicer/wasm";
import { loadBedFile } from "../state/bedFiles";
import { presetCatalog } from "../state/presetCatalog";
import { useApp } from "../state/store";
import { download } from "../state/gcodeExport";
import { DialogHeader } from "./DialogHeader";

const KINDS: { kind: PresetExportKind; label: string; description?: string }[] = [
  {
    kind: "printer_bundle",
    label: "Printer config bundle(.orca_printer)",
    description:
      "Printer and all the filament and process presets that belongs to the printer.\nCan be shared with others.",
  },
  {
    kind: "filament_bundle",
    label: "Filament bundle(.orca_filament)",
    description: "User's filament preset set.\nCan be shared with others.",
  },
  { kind: "printer_presets", label: "Printer presets(.zip)" },
  { kind: "filament_presets", label: "Filament presets(.zip)" },
  { kind: "process_presets", label: "Process presets(.zip)" },
];

const KIND_TEXT: Record<PresetExportKind, string> = {
  printer_bundle: "User presets",
  printer_presets: "User presets",
  filament_bundle: "Only display the filament names with changes to filament presets.",
  filament_presets:
    "Only the filament names with user filament presets will be displayed,\nand all user filament presets in each filament name you select will be exported as a ZIP archive.",
  process_presets:
    "Only printer names with changed process presets will be displayed,\nand all user process presets in each printer name you select will be exported as a ZIP archive.",
};

function localTime(): string {
  const now = new Date();
  const pad = (value: number, width = 2) => String(value).padStart(width, "0");
  return `${pad(now.getFullYear(), 4)}${pad(now.getMonth() + 1)}${pad(now.getDate())}${pad(now.getHours())}${pad(now.getMinutes())}${pad(now.getSeconds())}`;
}

export function ExportPresetBundleDialog() {
  const open = useApp((state) => state.presetExportOpen);
  if (!open) return null;
  return <ExportPresetBundleDialogOpen />;
}

function ExportPresetBundleDialogOpen() {
  const dialog = useRef<HTMLDialogElement>(null);
  const [choices, setChoices] = useState<PresetExportChoices>();
  const [kind, setKind] = useState<PresetExportKind | null>(null);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [includeBed, setIncludeBed] = useState(true);
  const [message, setMessage] = useState<string>();
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    dialog.current!.showModal();
    let current = true;
    void presetCatalog()
      .then((catalog) => catalog.presetExportChoices())
      .then(
        (value) => current && setChoices(value),
        (error: Error) => current && setMessage(error.message),
      );
    return () => {
      current = false;
    };
  }, []);
  const close = () => {
    dialog.current!.close();
    useApp.setState({ presetExportOpen: false });
  };
  const names =
    kind === null || choices === undefined
      ? []
      : kind === "printer_bundle" || kind === "printer_presets"
        ? choices.printers
        : kind === "process_presets"
          ? choices.process_printers
          : choices.filament_names;
  const choose = (next: PresetExportKind) => {
    setKind(next);
    setSelected(new Set());
    setMessage(undefined);
  };
  const toggle = (name: string) => {
    setSelected((current) => {
      const next = new Set(current);
      if (next.has(name)) next.delete(name);
      else next.add(name);
      return next;
    });
  };
  const exportNow = async () => {
    if (kind === null || selected.size === 0) {
      setMessage("Please select at least one printer or filament.");
      return;
    }
    setBusy(true);
    setMessage(undefined);
    try {
      const catalog = await presetCatalog();
      const bedFiles: Record<string, Uint8Array> = {};
      if (kind === "printer_bundle" && includeBed) {
        for (const name of selected) {
          const config = await catalog.presetConfig("machine", name);
          for (const key of ["bed_custom_texture", "bed_custom_model"]) {
            const value = config[key];
            if (typeof value === "string" && value) {
              const bytes = await loadBedFile(value);
              if (bytes) bedFiles[value] = bytes;
            }
          }
        }
      }
      const archives = await catalog.exportPresetBundle({
        kind,
        selected: [...selected],
        bedFiles,
        localTime: localTime(),
      });
      for (const archive of archives) {
        download(archive.bytes as Uint8Array<ArrayBuffer>, archive.fileName, "application/octet-stream");
      }
      close();
    } catch (error) {
      setMessage((error as Error).message);
    } finally {
      setBusy(false);
    }
  };
  return (
    <dialog ref={dialog} className="dialog" aria-labelledby="export-preset-bundle-title" onCancel={close}>
      <DialogHeader id="export-preset-bundle-title" title="Export Preset Bundle" close={close} />
      <div className="dialog-body">
        <div className="stack">
          <div className="stack" role="radiogroup" aria-label="Preset type">
            {KINDS.map((item) => (
              <div key={item.kind} className="stack">
                <label className="row" style={{ display: "flex", alignItems: "center", gap: 8 }}>
                  <input
                    type="radio"
                    name="preset-export-kind"
                    value={item.kind}
                    checked={kind === item.kind}
                    onChange={() => choose(item.kind)}
                  />
                  <span>{item.label}</span>
                </label>
                {item.description && <span className="muted">{item.description}</span>}
                {item.kind === "printer_bundle" && (
                  <label className="row" style={{ display: "flex", alignItems: "center", gap: 8 }}>
                    <input
                      type="checkbox"
                      checked={includeBed}
                      disabled={kind !== "printer_bundle"}
                      onChange={(event) => setIncludeBed(event.target.checked)}
                    />
                    <span>Include custom bed texture and model</span>
                  </label>
                )}
              </div>
            ))}
          </div>
          <p>{kind === null ? "Please select a preset type you want to export" : KIND_TEXT[kind]}</p>
          <div className="stack" aria-label="Presets">
            {names.map((name) => (
              <label key={name} className="row" style={{ display: "flex", alignItems: "center", gap: 8 }}>
                <input type="checkbox" checked={selected.has(name)} onChange={() => toggle(name)} />
                <span>{name}</span>
              </label>
            ))}
          </div>
          {message && (
            <p className="notice error" role="alert">
              {message}
            </p>
          )}
        </div>
      </div>
      <div className="dialog-footer">
        <button type="button" className="button" onClick={close}>
          Cancel
        </button>
        <button type="button" className="button primary" disabled={busy} onClick={() => void exportNow()}>
          OK
        </button>
      </div>
    </dialog>
  );
}
