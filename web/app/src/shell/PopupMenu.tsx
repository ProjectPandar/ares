import { type CSSProperties, useEffect, useRef } from "react";
import { MenuRows, type MenuRow } from "./MenuRows";

/** A positioned context menu that closes on Escape or a pointer press outside it. */
export function PopupMenu({
  rows,
  label,
  position,
  onClose,
  className,
  style,
  ariaBusy,
}: {
  rows: readonly MenuRow[];
  label: string;
  position: [number, number];
  onClose: () => void;
  className?: string;
  style?: CSSProperties;
  ariaBusy?: boolean;
}) {
  const menu = useRef<HTMLDivElement>(null);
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
    <div ref={menu} className={className}>
      <MenuRows
        rows={rows}
        label={label}
        ariaBusy={ariaBusy}
        onClose={onClose}
        style={{ left: position[0], top: position[1], zIndex: 60, ...style }}
      />
    </div>
  );
}
