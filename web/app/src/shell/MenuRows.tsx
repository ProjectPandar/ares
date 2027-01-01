import { type CSSProperties, type KeyboardEvent, type MouseEvent, useEffect, useId, useRef, useState } from "react";
import { shortcutAria, shortcutDisplay } from "../shortcuts/labels";

export type MenuItem = {
  label: string;
  run?: () => void;
  reason?: string;
  checked?: boolean;
  shortcut?: string;
  title?: string;
  submenu?: readonly MenuRow[];
};
export type MenuRow = MenuItem | "-";

export function normalizeRows(rows: readonly MenuRow[]): MenuRow[] {
  const result: MenuRow[] = [];
  for (const row of rows) {
    if (row === "-") {
      if (result.length && result[result.length - 1] !== "-") result.push(row);
    } else result.push(row);
  }
  while (result.at(-1) === "-") result.pop();
  return result;
}

const items = (menu: HTMLElement) => [
  ...menu.querySelectorAll<HTMLElement>(
    ":scope > [role=menuitem], :scope > [role=menuitemcheckbox], :scope > [role=none] > [role=menuitem], :scope > [role=none] > [role=menuitemcheckbox]",
  ),
];
const focusFirst = (menu: HTMLElement) => {
  const all = items(menu);
  (all.find((item) => item.getAttribute("aria-disabled") !== "true") ?? all[0])?.focus();
};

/** One rendered menu level: rows, submenus, hover, arrows and separators. */
export function MenuRows({
  rows,
  label,
  nested = false,
  onClose,
  onBack,
  autoFocus = false,
  style,
}: {
  rows: readonly MenuRow[];
  label: string;
  nested?: boolean;
  onClose: () => void;
  onBack?: () => void;
  autoFocus?: boolean;
  style?: CSSProperties;
}) {
  const menu = useRef<HTMLDivElement>(null);
  const [submenu, setSubmenu] = useState<string | null>(null);
  const menuId = useId();
  const clean = normalizeRows(rows);
  useEffect(() => {
    if (autoFocus && menu.current) focusFirst(menu.current);
  }, [autoFocus]);
  const openSubmenu = (name: string, parent: HTMLElement) => {
    setSubmenu(name);
    requestAnimationFrame(() => {
      const child = parent.nextElementSibling;
      if (child instanceof HTMLElement) focusFirst(child);
    });
  };
  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    const current = event.target as HTMLElement;
    const all = items(event.currentTarget);
    const index = all.indexOf(current);
    if (index < 0) return;
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      all[(index + (event.key === "ArrowDown" ? 1 : all.length - 1)) % all.length]?.focus();
    } else if (
      event.key === "ArrowRight" &&
      current.getAttribute("aria-haspopup") &&
      current.getAttribute("aria-disabled") !== "true"
    ) {
      openSubmenu(current.getAttribute("aria-label")!, current);
    } else if (event.key === "ArrowLeft" && nested) {
      setSubmenu(null);
      onBack?.();
    } else if (event.key === "Escape") {
      if (nested) {
        setSubmenu(null);
        onBack?.();
      } else if (submenu) {
        setSubmenu(null);
      } else onClose();
    } else if (event.key === "Tab") {
      onClose();
    } else {
      return;
    }
    event.preventDefault();
    event.stopPropagation();
  };
  const render = (list: readonly MenuRow[], isNested: boolean) =>
    list.map((row, index) => {
      if (row === "-") return <div key={`-${index}`} role="separator" className="menu-separator" />;
      const enabled = row.run !== undefined || (row.submenu !== undefined && row.reason === undefined);
      const expanded = submenu === row.label;
      const reasonId = row.reason ? `${menuId}-${index}` : undefined;
      const onClick = (event: MouseEvent<HTMLButtonElement>) => {
        if (!enabled) return;
        if (row.submenu) {
          if (event.detail === 0) openSubmenu(row.label, event.currentTarget);
          else setSubmenu(row.label);
          return;
        }
        onClose();
        row.run?.();
      };
      const control = (
        <button
          key={row.label}
          type="button"
          role={row.checked === undefined ? "menuitem" : "menuitemcheckbox"}
          aria-label={row.label}
          aria-checked={row.checked}
          aria-disabled={enabled ? undefined : true}
          aria-describedby={reasonId}
          aria-haspopup={row.submenu ? "menu" : undefined}
          aria-expanded={row.submenu ? expanded : undefined}
          aria-keyshortcuts={row.shortcut ? shortcutAria(row.shortcut) : undefined}
          title={row.title}
          onClick={onClick}
          onPointerEnter={(event) => {
            if (!isNested && event.pointerType === "mouse") setSubmenu(row.submenu && enabled ? row.label : null);
          }}
        >
          <span className="menu-label">{row.label}</span>
          {row.checked !== undefined && (
            <span className="menu-check" aria-hidden>
              {row.checked ? "✓" : ""}
            </span>
          )}
          {row.shortcut && <span className="menu-shortcut">{shortcutDisplay(row.shortcut)}</span>}
          {row.submenu && (
            <span className="menu-arrow" aria-hidden>
              ›
            </span>
          )}
          {row.reason && (
            <span className="menu-reason" id={reasonId}>
              {row.reason}
            </span>
          )}
        </button>
      );
      if (!row.submenu) return control;
      return (
        <div key={row.label} role="none" className="file-submenu">
          {control}
          {expanded && (
            <MenuRows
              rows={row.submenu}
              label={row.label}
              nested
              autoFocus
              onClose={onClose}
              onBack={() => {
                setSubmenu(null);
                const parent = menu.current?.querySelector<HTMLElement>(`[aria-expanded=true][role=menuitem]`);
                parent?.focus();
              }}
            />
          )}
        </div>
      );
    });
  return (
    <div
      ref={menu}
      className="context-menu"
      role="menu"
      aria-label={label}
      data-submenu={nested || undefined}
      onKeyDown={onKeyDown}
      style={style}
    >
      {render(clean, nested)}
    </div>
  );
}
