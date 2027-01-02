import { useEffect, useRef } from "react";
import { setPlateImexMode } from "../state/plates";
import { useApp } from "../state/store";

/** The IDEX/IQEX mode icon's right-click choices (`Plater.cpp:23626-23648`), with the stored mode checked. */
export function PlateImexModeMenu({
  plate,
  position,
  onClose,
  onFilaments,
}: {
  plate: number;
  position: [number, number];
  onClose: () => void;
  onFilaments: (plate: number, at: [number, number]) => void;
}) {
  const menu = useRef<HTMLDivElement>(null);
  const stored = useApp((state) => state.plateImex?.plates[plate]?.stored ?? "primary");
  const choices = useApp((state) => state.plateImex?.choices ?? ["primary"]);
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
  return (
    <div
      ref={menu}
      className="context-menu"
      role="menu"
      aria-label="IDEX/IQEX mode"
      style={{ left: position[0], top: position[1] }}
    >
      {choices.map((choice) => (
        <button
          key={choice}
          type="button"
          role="menuitemradio"
          aria-checked={choice === stored}
          onClick={() => {
            onClose();
            void setPlateImexMode(plate, choice);
          }}
        >
          {choice === "primary" ? "Primary" : choice}
        </button>
      ))}
      <button
        type="button"
        role="menuitem"
        onClick={() => {
          onClose();
          onFilaments(plate, position);
        }}
      >
        Filaments per head…
      </button>
    </div>
  );
}
