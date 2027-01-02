import { type MouseEvent, useEffect, useRef, useState } from "react";

/** Filename, warning icon and the file menu (`GLGizmoSVG.cpp:1462-1666`). */
export function SvgFileRow({
  path,
  fileName,
  warnings,
  disabled,
  onChangeFile,
  onForget,
  onSaveAs,
  onBake,
}: {
  path: string;
  fileName: string;
  warnings: readonly string[];
  disabled: boolean;
  onChangeFile: (file: File) => void;
  onForget: () => void;
  onSaveAs: () => void;
  onBake: () => void;
}) {
  const [menu, setMenu] = useState<{ left: number; top: number } | null>(null);
  const button = useRef<HTMLButtonElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const open = (event: MouseEvent<HTMLButtonElement>) => {
    if (menu) {
      setMenu(null);
      return;
    }
    const rect = event.currentTarget.getBoundingClientRect();
    setMenu({ left: rect.left, top: rect.bottom + 2 });
  };
  useEffect(() => {
    if (!menu) return;
    const outside = (event: PointerEvent) => {
      if (!(event.target instanceof Element && event.target.closest(".svg-file-menu"))) setMenu(null);
    };
    const escape = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      event.preventDefault();
      event.stopPropagation();
      setMenu(null);
    };
    document.addEventListener("pointerdown", outside);
    document.addEventListener("keydown", escape, true);
    return () => {
      document.removeEventListener("pointerdown", outside);
      document.removeEventListener("keydown", escape, true);
    };
  }, [menu]);
  const pick = () => {
    setMenu(null);
    input.current?.click();
  };
  return (
    <div className="svg-file-row">
      {warnings.length > 0 && (
        <span
          className="svg-warning-icon"
          data-testid="svg-warnings"
          role="img"
          aria-label="SVG warnings"
          title={warnings.join("\n")}
        >
          ⚠
        </span>
      )}
      <span className="svg-filename" data-testid="svg-filename" title={`SVG file path is "${path}"`}>
        {fileName}
        <span className="emboss-unit">.svg</span>
      </span>
      <button
        ref={button}
        type="button"
        className="button svg-file-button"
        aria-label="File options"
        aria-haspopup="menu"
        aria-expanded={menu !== null}
        onClick={open}
      >
        ▾
      </button>
      {menu && (
        <div
          className="context-menu svg-file-menu"
          role="menu"
          aria-label="File options"
          style={{ position: "fixed", left: menu.left, top: menu.top, zIndex: 70 }}
        >
          <button type="button" role="menuitem" disabled={disabled} onClick={pick}>
            Change file…
          </button>
          <button
            type="button"
            role="menuitem"
            disabled={disabled || !path}
            onClick={() => {
              setMenu(null);
              onForget();
            }}
          >
            Forget the file path
          </button>
          <button
            type="button"
            role="menuitem"
            disabled={disabled}
            onClick={() => {
              setMenu(null);
              onBake();
            }}
          >
            Bake
          </button>
          <button
            type="button"
            role="menuitem"
            disabled={disabled}
            onClick={() => {
              setMenu(null);
              onSaveAs();
            }}
          >
            Save as…
          </button>
        </div>
      )}
      <input
        ref={input}
        type="file"
        accept=".svg"
        hidden
        onChange={(event) => {
          const file = event.target.files?.[0];
          event.target.value = "";
          if (file) onChangeFile(file);
        }}
      />
    </div>
  );
}
