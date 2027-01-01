import {
  type CSSProperties,
  type KeyboardEvent,
  type MouseEvent,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { shortcutAria, shortcutDisplay } from "../shortcuts/labels";

export type MenuItem = {
  label: string;
  ariaLabel?: string;
  run?: () => void;
  disabled?: boolean;
  reason?: string;
  checked?: boolean;
  shortcut?: string;
  title?: string;
  submenu?: readonly MenuRow[];
  swatch?: CSSProperties;
  swatchText?: string;
};
export type MenuHeading = { heading: string };
export type MenuRow = MenuItem | MenuHeading | "-";

export function clampMenuPosition(position: [number, number], width: number, height: number): [number, number] {
  return [
    Math.max(0, Math.min(position[0], innerWidth - width)),
    Math.max(0, Math.min(position[1], innerHeight - height)),
  ];
}

export function normalizeRows(rows: readonly MenuRow[]): MenuRow[] {
  const result: MenuRow[] = [];
  for (const row of rows) {
    if (row === "-") {
      if (result.length && result[result.length - 1] !== "-") result.push(row);
    } else if ("heading" in row) result.push(row);
    else if (row.submenu && row.submenu.length === 0 && row.run === undefined) continue;
    else result.push(row);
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
  (
    all.find((item) => !item.hasAttribute("disabled") && item.getAttribute("aria-disabled") !== "true") ?? all[0]
  )?.focus();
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
  ariaBusy,
  position,
}: {
  rows: readonly MenuRow[];
  label: string;
  nested?: boolean;
  onClose: () => void;
  onBack?: () => void;
  autoFocus?: boolean;
  style?: CSSProperties;
  ariaBusy?: boolean;
  position?: [number, number];
}) {
  const menu = useRef<HTMLDivElement>(null);
  const [submenu, setSubmenu] = useState<string | null>(null);
  const [at, setAt] = useState<[number, number] | null>(position ?? null);
  useLayoutEffect(() => {
    const element = menu.current;
    if (!element) return;
    const { width, height } = element.getBoundingClientRect();
    if (position) {
      setAt(clampMenuPosition(position, width, height));
      return;
    }
    if (!nested) return;
    const row = element.parentElement?.querySelector<HTMLElement>(":scope > button");
    if (!row) return;
    const rect = row.getBoundingClientRect();
    const left = rect.right + width > innerWidth ? rect.left - width : rect.right;
    setAt([Math.max(0, Math.min(left, innerWidth - width)), Math.max(0, Math.min(rect.top - 5, innerHeight - height))]);
  }, [position, nested]);
  const menuId = useId();
  const clean = normalizeRows(rows);
  useEffect(() => {
    if (autoFocus && menu.current) focusFirst(menu.current);
  }, [autoFocus]);
  const openSubmenu = (name: string) => setSubmenu(name);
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
      !current.hasAttribute("disabled") &&
      current.getAttribute("aria-disabled") !== "true"
    ) {
      openSubmenu(current.getAttribute("aria-label")!);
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
      if ("heading" in row)
        return (
          <div key={`h-${index}`} className="context-menu-label" role="presentation">
            {row.heading}
          </div>
        );
      const enabled =
        !row.disabled &&
        row.reason === undefined &&
        (row.run !== undefined || (row.submenu !== undefined && row.submenu.length > 0));
      const expanded = submenu === row.label;
      const reasonId = row.reason ? `${menuId}-${index}` : undefined;
      const onClick = (event: MouseEvent<HTMLButtonElement>) => {
        if (!enabled) return;
        if (row.submenu) {
          if (event.detail === 0) openSubmenu(row.label);
          else setSubmenu(row.label);
          return;
        }
        onClose();
        row.run?.();
      };
      const control = (
        <button
          key={`${row.label}-${index}`}
          type="button"
          role={row.checked === undefined ? "menuitem" : "menuitemcheckbox"}
          aria-label={row.ariaLabel ?? row.label}
          aria-checked={row.checked}
          aria-disabled={enabled ? undefined : true}
          disabled={row.disabled}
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
          {row.swatch && (
            <span className="filament-swatch" aria-hidden="true" style={row.swatch}>
              {row.swatchText}
            </span>
          )}
          <span className="menu-label">{row.label}</span>
          {row.checked !== undefined && <span className="menu-check" aria-hidden />}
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
        <div key={`${row.label}-${index}`} role="none" className="file-submenu">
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
      aria-busy={ariaBusy}
      data-submenu={nested || undefined}
      onKeyDown={onKeyDown}
      style={at ? { ...style, ...(nested ? { position: "fixed" } : {}), left: at[0], top: at[1] } : style}
    >
      {render(clean, nested)}
    </div>
  );
}
