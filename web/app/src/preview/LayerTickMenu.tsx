import { useEffect, useRef, useState } from "react";
import { activeFilamentNames } from "../state/filamentAssignment";
import { slotColours, swatchStyle } from "../state/filamentColours";
import { addFilamentChange, deleteTick } from "../state/layerTicks";
import { useApp } from "../state/store";
import type { TickMarker } from "./layerTicks";

/**
 * Whether the slider's menu has a row for that layer (`render_menu`,
 * IMSlider.cpp:1494-1519): the add menu's "Change Filament" with more than one
 * filament, or a ToolChange tick's "Delete Filament Change" (`render_edit_menu`,
 * :1612-1626). The other rows of both menus are deferred, so no other tick
 * opens a menu.
 */
export function hasTickMenu(filaments: number, marker: TickMarker | undefined) {
  return filaments > 1 && (marker === undefined || marker.tick.type === "ToolChange");
}

/**
 * The layer slider's right-click menu for the selected thumb's layer. With no
 * tick there it is the add menu, so far only "Change Filament" → "Filament N"
 * with each filament's colour, disabled when the colour cannot change
 * (`render_add_menu`, IMSlider.cpp:1521-1576). On a ToolChange tick it is the
 * edit menu's "Delete Filament Change". Closes on a pick, Escape or a click
 * elsewhere.
 */
export function LayerTickMenu({
  zs,
  layer,
  marker,
  position,
  onClose,
}: {
  zs: Float32Array;
  /** 0-based layer of the selected thumb. */
  layer: number;
  /** The tick on that layer, if any. */
  marker?: TickMarker;
  position: [number, number];
  onClose: () => void;
}) {
  const menu = useRef<HTMLDivElement>(null);
  const [open, setOpen] = useState(false);
  const scene = useApp((state) => state.scene);
  const selection = useApp((state) => state.presetSelection);
  const canChange = useApp((state) => state.plateTicks?.canChangeColour ?? false);
  const slicing = useApp((state) => state.slice.status === "slicing");
  const names = activeFilamentNames(selection, scene);
  const swatches = slotColours(selection, scene?.settings ?? null, scene?.filamentSlots);
  useEffect(() => {
    const close = (event: Event) => {
      if (event instanceof KeyboardEvent ? event.key === "Escape" : !menu.current?.contains(event.target as Node))
        onClose();
    };
    document.addEventListener("pointerdown", close);
    document.addEventListener("keydown", close);
    return () => {
      document.removeEventListener("pointerdown", close);
      document.removeEventListener("keydown", close);
    };
  }, [onClose]);
  const choose = (filament: number) => {
    onClose();
    void addFilamentChange(zs, layer, filament, swatches[filament - 1]?.primary ?? "");
  };
  return (
    <div
      ref={menu}
      className="context-menu"
      role="menu"
      aria-label="Layer tick menu"
      style={{ left: position[0], top: position[1] }}
    >
      {marker ? (
        <button
          type="button"
          role="menuitem"
          title="Delete the filament change at this layer"
          disabled={slicing}
          onClick={() => {
            onClose();
            void deleteTick(zs, layer);
          }}
        >
          Delete Filament Change
        </button>
      ) : (
        <div className="layer-tick-filaments" role="presentation">
          <button
            type="button"
            role="menuitem"
            aria-haspopup="menu"
            aria-expanded={open}
            aria-disabled={canChange && !slicing ? undefined : true}
            onClick={() => canChange && !slicing && setOpen(!open)}
            onKeyDown={(event) => {
              if (event.key !== "ArrowRight" || !canChange || slicing) return;
              event.preventDefault();
              setOpen(true);
            }}
          >
            Change Filament
            <span aria-hidden="true">›</span>
          </button>
          {open && (
            <div className="layer-tick-choices" role="menu" aria-label="Change Filament">
              {names.map((_, index) => (
                <button key={index} type="button" role="menuitem" onClick={() => choose(index + 1)}>
                  <span className="filament-swatch" aria-hidden="true" style={swatchStyle(swatches[index])}>
                    {index + 1}
                  </span>
                  {`Filament ${index + 1}`}
                </button>
              ))}
            </div>
          )}
        </div>
      )}
    </div>
  );
}
