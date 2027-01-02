const HOLD_MS = 600;
const MOVE_PX = 10;

/**
 * Sends `contextmenu` for a finger that rests: Safari on iOS has no such event, and Windows sends it only when the
 * finger leaves. Chrome's own event after 500 ms ends the wait.
 */
export function attachLongPress(signal: AbortSignal): void {
  let timer: ReturnType<typeof setTimeout> | undefined;
  let down: PointerEvent | undefined;
  let opened = false;
  const stop = () => clearTimeout(timer);
  const listen = <K extends keyof DocumentEventMap>(type: K, run: (event: DocumentEventMap[K]) => void) =>
    document.addEventListener(type, run, { capture: true, signal });
  listen("pointerdown", (event) => {
    stop();
    opened = false;
    const target = event.target as Element;
    if (event.pointerType !== "touch" || !event.isPrimary || target.closest("input, textarea")) return;
    down = event;
    timer = setTimeout(() => {
      opened = true;
      const { clientX, clientY } = event;
      target.dispatchEvent(
        new PointerEvent("contextmenu", { bubbles: true, cancelable: true, pointerType: "touch", clientX, clientY }),
      );
    }, HOLD_MS);
  });
  listen("pointermove", (event) => {
    if (down && Math.hypot(event.clientX - down.clientX, event.clientY - down.clientY) > MOVE_PX) stop();
  });
  listen("pointerup", stop);
  listen("pointercancel", stop);
  const swallow = (event: Event) => {
    event.preventDefault();
    event.stopPropagation();
  };
  listen("contextmenu", (event) => {
    stop();
    if (opened && event.isTrusted) swallow(event);
  });
  // The finger that opened the menu leaves: that is no click on what lies below it.
  listen("click", (event) => {
    if (opened) swallow(event);
    opened = false;
  });
}
