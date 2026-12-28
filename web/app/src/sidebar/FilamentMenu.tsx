// Shared filament popup list: colour swatch + number, keyboard navigation and a
// viewport-clamped native popover. Used by the object filament cell and the
// dynamic process selector fields (FilamentCell.tsx, OptionField.tsx).
import {
  type CSSProperties,
  type KeyboardEvent,
  type MouseEvent,
  type ReactNode,
  useId,
  useRef,
  useState,
} from "react";
import "./filamentAssignment.css";

export interface FilamentMenuOption {
  /** 0 is Default; slot entries use their 1-based slot number. */
  value: number;
  /** Accessible name of the menu item. */
  label: string;
  /** Visible text after the swatch, e.g. the filament type. */
  text?: string;
  swatch?: CSSProperties;
}

export function FilamentMenu({
  menuLabel,
  triggerLabel,
  triggerClassName,
  triggerTitle,
  triggerData,
  triggerContent,
  options,
  selected,
  disabled = false,
  onSelect,
}: {
  menuLabel: string;
  triggerLabel: string;
  triggerClassName: string;
  triggerTitle?: string;
  triggerData?: { option?: string; filamentValue?: string };
  triggerContent: ReactNode;
  options: readonly FilamentMenuOption[];
  selected: number;
  disabled?: boolean;
  onSelect: (value: number) => void;
}) {
  const trigger = useRef<HTMLButtonElement>(null);
  const popup = useRef<HTMLDivElement>(null);
  const [open, setOpen] = useState(false);
  const menuId = useId();

  const close = () => {
    popup.current?.hidePopover();
    trigger.current?.focus();
  };
  const activate = (event: MouseEvent<HTMLButtonElement>) => {
    event.stopPropagation();
    const menu = popup.current!;
    if (menu.matches(":popover-open")) {
      close();
      return;
    }
    const button = event.currentTarget;
    const cell = button.getBoundingClientRect();
    button.focus();
    if (disabled) return;
    menu.showPopover();
    const { width, height } = menu.getBoundingClientRect();
    menu.style.left = `${Math.max(4, Math.min(cell.right, window.innerWidth - 4) - width)}px`;
    menu.style.top = `${cell.bottom + 2 + height <= window.innerHeight - 4 ? cell.bottom + 2 : Math.max(4, cell.top - 2 - height)}px`;
    const active = menu.querySelector<HTMLButtonElement>('[aria-checked="true"]') ?? menu.querySelector("button");
    active?.focus();
  };
  const navigate = (event: KeyboardEvent<HTMLDivElement>) => {
    switch (event.key) {
      case "Escape":
        event.preventDefault();
        event.stopPropagation();
        close();
        break;
      case "ArrowDown":
      case "ArrowUp":
      case "Home":
      case "End": {
        event.preventDefault();
        const items = Array.from(event.currentTarget.querySelectorAll("button"));
        if (items.length === 0) return;
        const index = items.indexOf(document.activeElement as HTMLButtonElement);
        const next =
          event.key === "Home"
            ? 0
            : event.key === "End"
              ? items.length - 1
              : (index + items.length + (event.key === "ArrowDown" ? 1 : -1)) % items.length;
        items[next].focus();
        break;
      }
    }
  };
  return (
    <>
      <button
        type="button"
        ref={trigger}
        className={triggerClassName}
        disabled={disabled}
        title={triggerTitle}
        data-option={triggerData?.option}
        data-filament-value={triggerData?.filamentValue}
        onClick={activate}
        aria-label={triggerLabel}
        aria-haspopup="menu"
        aria-expanded={open}
        aria-controls={menuId}
      >
        {triggerContent}
      </button>
      <div
        id={menuId}
        ref={popup}
        popover="auto"
        className="context-menu filament-cell-menu"
        role="menu"
        aria-label={menuLabel}
        onKeyDown={navigate}
        onToggle={(event) => setOpen(event.newState === "open")}
      >
        {options.map((option) => (
          <button
            key={option.value}
            type="button"
            role="menuitemradio"
            aria-checked={selected === option.value}
            aria-label={option.label}
            tabIndex={-1}
            disabled={disabled}
            onClick={(event) => {
              event.stopPropagation();
              close();
              onSelect(option.value);
            }}
          >
            {option.value ? (
              <>
                <span className="filament-swatch" aria-hidden="true" style={option.swatch}>
                  {option.value}
                </span>
                {option.text && <span className="filament-menu-text">{option.text}</span>}
              </>
            ) : (
              "Default"
            )}
          </button>
        ))}
      </div>
    </>
  );
}
