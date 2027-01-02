import { useEffect, useRef, useState } from "react";
import type { FilamentColourEntry } from "@ares-slicer/wasm";
import { DialogHeader } from "../shell/DialogHeader";
import { recolourSlot, type SlotColours } from "../state/filamentColours";
import { useApp } from "../state/store";
import { ColourPickerDialog } from "./ColourPickerDialog";
import { pickerChanged, pickerInitial, type Selection } from "./colourPickerModel";
import {
  entryDisplayName,
  entryPreview,
  initialPickerSelection,
  slotFilamentColor,
  slotPreview,
  storageColours,
} from "./filamentPickerModel";
import { FilamentSwatchCanvas } from "./FilamentSwatchCanvas";
import "./filamentPicker.css";

interface MoreSelection {
  colours: string[];
  gradient: boolean;
}

function initialOrdered(value: SlotColours): MoreSelection {
  const colours = value.colours.length ? value.colours : value.primary ? [value.primary] : [];
  return { colours, gradient: value.gradient };
}

function moreValue(selection: MoreSelection): SlotColours {
  return { primary: selection.colours[0] ?? "#000000", colours: selection.colours, gradient: selection.gradient };
}

function customPreview(selection: MoreSelection) {
  return {
    name: storageColours(selection.colours).join(" / "),
    code: "",
    colors: selection.colours,
    gradient: selection.gradient,
  };
}

/**
 * Select Filament (FilamentPickerDialog.cpp:87-164): official colours of the selected Bambu filament
 * id, plus "+ More Colors" through the shared ColorPickerDialog, and the `sync_colour_config` write.
 */
export function FilamentPickerDialog({
  slot,
  value,
  presetName,
  entries,
  onClose,
}: {
  slot: number;
  value: SlotColours;
  presetName: string;
  entries: FilamentColourEntry[];
  onClose: () => void;
}) {
  const dark = useApp((state) => state.theme) === "dark";
  const dialog = useRef<HTMLDialogElement>(null);
  const [current] = useState(() => slotFilamentColor(value));
  const [selected, setSelected] = useState(() => initialPickerSelection(entries, current).selectedIndex);
  const [custom, setCustom] = useState<MoreSelection | null>(null);
  const [ordered, setOrdered] = useState<MoreSelection | null>(() => initialOrdered(value));
  const [changed, setChanged] = useState(false);
  const [more, setMore] = useState<MoreSelection | null>(null);
  useEffect(() => dialog.current!.showModal(), []);

  const preview = custom
    ? customPreview(custom)
    : selected >= 0
      ? entryPreview(entries[selected])
      : slotPreview(value, current);

  const chooseEntry = (index: number) => {
    setSelected(index);
    setCustom(null);
    setOrdered(null);
    setChanged(true);
  };
  const openMore = () => {
    setMore(ordered ?? { colours: storageColours(preview.colors), gradient: preview.gradient });
  };
  const applyMore = (result: MoreSelection) => {
    if (!more) return;
    const initial = pickerInitial(moreValue(more));
    const selection: Selection = { type: result.gradient ? "gradient" : "solid", colors: result.colours };
    if (!pickerChanged(initial, selection)) {
      setMore(null);
      return;
    }
    setOrdered(result);
    setCustom(result);
    setSelected(-1);
    setChanged(true);
    setMore(null);
  };
  const confirm = () => {
    if (changed) {
      if (custom) void recolourSlot(slot, custom.colours, custom.gradient);
      else if (selected >= 0) {
        const entry = entries[selected];
        void recolourSlot(slot, storageColours(entry.colors), entry.colorType === "gradient");
      }
    }
    dialog.current?.close();
  };

  return (
    <>
      <dialog ref={dialog} className="dialog filament-picker" aria-labelledby="filament-picker-title" onClose={onClose}>
        <DialogHeader id="filament-picker-title" title="Select Filament" close={() => dialog.current?.close()} />
        <div className="dialog-body">
          <div className="filament-picker-preview">
            <FilamentSwatchCanvas colors={preview.colors} size={50} forceGradient={preview.gradient} dark={dark} />
            <div className="filament-picker-info">
              <div className="filament-picker-name">
                <span>{preview.name}</span>
                {preview.code && <span className="filament-picker-code">({preview.code})</span>}
              </div>
              <div className="filament-picker-type">{presetName}</div>
            </div>
          </div>
          <div className="filament-picker-separator">Official Filament</div>
          <div className="filament-picker-grid">
            {entries.map((entry, index) => {
              const name = entryDisplayName(entry);
              return (
                <button
                  key={`${entry.code}-${index}`}
                  type="button"
                  title={name}
                  aria-label={name}
                  aria-pressed={index === selected}
                  className={index === selected ? "selected" : undefined}
                  onClick={() => chooseEntry(index)}
                >
                  <FilamentSwatchCanvas
                    colors={entry.colors}
                    size={24}
                    forceGradient={entry.colorType === "gradient"}
                    dark={dark}
                  />
                </button>
              );
            })}
          </div>
          <button type="button" className="button filament-picker-more" onClick={openMore}>
            + More Colors
          </button>
        </div>
        <footer className="dialog-footer">
          <button type="button" className="button primary" onClick={confirm}>
            OK
          </button>
          <button type="button" className="button" onClick={() => dialog.current?.close()}>
            Cancel
          </button>
        </footer>
      </dialog>
      {more && (
        <ColourPickerDialog
          value={moreValue(more)}
          onClose={() => setMore(null)}
          onResult={(result) => applyMore(result)}
        />
      )}
    </>
  );
}
