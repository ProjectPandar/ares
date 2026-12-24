import { type RefObject, useEffect } from "react";

/**
 * Closes an open menu on a pointer outside `root`, or on Escape; an `escape` handler may consume
 * Escape first (FileMenu's open submenu). Shared by the title-bar menus.
 */
export function useMenuDismiss(
  open: boolean,
  root: RefObject<HTMLDivElement | null>,
  button: RefObject<HTMLButtonElement | null>,
  close: () => void,
  escape?: () => boolean,
) {
  useEffect(() => {
    if (!open) return;
    const outside = (event: PointerEvent) => {
      if (!root.current?.contains(event.target as Node)) close();
    };
    const onKey = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      event.preventDefault();
      if (escape?.()) return;
      close();
      button.current?.focus();
    };
    document.addEventListener("pointerdown", outside);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("pointerdown", outside);
      document.removeEventListener("keydown", onKey);
    };
  }, [open, root, button, close, escape]);
}
