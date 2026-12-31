import type { ReactNode } from "react";

/** Bottom action row shared by the four painting panels: Erase all left, Done right. */
export function PaintActions({
  children,
  erase,
  eraseDisabled,
  onClose,
}: {
  children?: ReactNode;
  erase: () => void;
  eraseDisabled: boolean;
  onClose: () => void;
}) {
  return (
    <div className="paint-actions">
      {children}
      <button type="button" className="button" disabled={eraseDisabled} onClick={erase}>
        Erase all
      </button>
      <button type="button" className="button" onClick={onClose}>
        Done
      </button>
    </div>
  );
}
