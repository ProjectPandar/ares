import { useEffect, useRef, useState } from "react";
import { DAILY_TIPS, nextTip, previousTip } from "../state/dailyTips";
import { drawTip, showTip } from "../state/dailyTip";
import { useApp } from "../state/store";
import { DialogHeader } from "./DialogHeader";

/** `DailyTipsDataRenderer::render_text` and `render_controller_buttons` (DailyTips.cpp:186-252, 405-556). */
export function DailyTip() {
  const index = useApp((state) => state.dailyTip);
  useEffect(() => {
    if (index === null) drawTip();
  }, [index]);
  if (index === null) return null;
  const { title, body, documentation } = DAILY_TIPS[index];
  return (
    <div className="daily-tip">
      <div className="daily-tip-text">
        <strong>{title}</strong>
        {/* `<b>` is a colour marker (HintNotification.cpp:391-405). */}
        <p>{body.split(/<\/?b>/).map((part, position) => (position % 2 ? <em key={position}>{part}</em> : part))}</p>
        {documentation && (
          <p>
            For more information, please check out our{" "}
            <a href={documentation} target="_blank" rel="noreferrer">
              Wiki
            </a>
          </p>
        )}
      </div>
      <div className="daily-tip-pages">
        <span data-testid="daily-tip-page">
          {index + 1}/{DAILY_TIPS.length}
        </span>
        <button type="button" aria-label="Previous tip" onClick={() => showTip(previousTip(index))}>
          <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true">
            <path d="M10 2 4 8l6 6" fill="none" stroke="currentColor" strokeWidth="2" />
          </svg>
        </button>
        <button type="button" aria-label="Next tip" onClick={() => showTip(nextTip(index))}>
          <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true">
            <path d="m6 2 6 6-6 6" fill="none" stroke="currentColor" strokeWidth="2" />
          </svg>
        </button>
      </div>
    </div>
  );
}

/** `DailyTipsWindow` (DailyTips.cpp:574-651): in the middle of the 3D view, not modal, movable at its title. */
export function DailyTipsWindow({ onClose }: { onClose: () => void }) {
  const [offset, setOffset] = useState({ x: 0, y: 0 });
  const grip = useRef({ x: 0, y: 0 });
  useEffect(() => {
    const close = (event: KeyboardEvent) => {
      if (event.key === "Escape") onClose();
    };
    document.addEventListener("keydown", close);
    return () => document.removeEventListener("keydown", close);
  }, [onClose]);
  return (
    <section
      className="dialog daily-tips"
      role="dialog"
      aria-labelledby="daily-tips-title"
      style={{ translate: `calc(-50% + ${offset.x}px) calc(-50% + ${offset.y}px)` }}
    >
      <div
        className="daily-tips-title"
        onPointerDown={(event) => {
          if ((event.target as Element).closest("button")) return;
          event.currentTarget.setPointerCapture(event.pointerId);
          grip.current = { x: event.clientX - offset.x, y: event.clientY - offset.y };
        }}
        onPointerMove={(event) => {
          if (event.currentTarget.hasPointerCapture(event.pointerId))
            setOffset({ x: event.clientX - grip.current.x, y: event.clientY - grip.current.y });
        }}
      >
        <DialogHeader id="daily-tips-title" title="Daily Tips" close={onClose} />
      </div>
      <DailyTip />
    </section>
  );
}
