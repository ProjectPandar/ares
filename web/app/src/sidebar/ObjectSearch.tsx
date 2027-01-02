import { useEffect, useMemo, useRef, useState } from "react";
import { selectPlate } from "../state/plates";
import { useApp } from "../state/store";
import { objectSearchHits, objectSearchRows, type ObjectSearchRow } from "../state/objectSearch";
import { selectRows } from "./listClick";

/** The object list search field and its hit popup (`Plater.cpp:3584-3639`, `Search.cpp:753-957`). */
export function ObjectSearch() {
  const scene = useApp((state) => state.scene);
  const fileName = useApp((state) => state.file?.name);
  const [query, setQuery] = useState("");
  const [open, setOpen] = useState(false);
  const wrap = useRef<HTMLDivElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const rows = useMemo(() => (scene ? objectSearchRows(scene, fileName) : []), [scene, fileName]);
  const hits = useMemo(() => objectSearchHits(rows, query), [rows, query]);
  const close = () => {
    setOpen(false);
    setQuery("");
  };
  useEffect(() => {
    const focus = () => {
      if (!input.current) return;
      input.current.focus();
      setOpen(true);
    };
    window.addEventListener("ares:open-object-search", focus);
    return () => window.removeEventListener("ares:open-object-search", focus);
  }, []);
  useEffect(() => {
    if (!open) return;
    const outside = (event: PointerEvent) => {
      if (!wrap.current?.contains(event.target as Node)) {
        setOpen(false);
        setQuery("");
      }
    };
    window.addEventListener("pointerdown", outside);
    return () => window.removeEventListener("pointerdown", outside);
  }, [open]);
  const jump = (hit: ObjectSearchRow) => {
    close();
    if (hit.target.kind === "plate") {
      void selectPlate(hit.target.plate);
    } else if (hit.target.kind === "row") {
      if (hit.plate !== useApp.getState().currentPlate) void selectPlate(hit.plate);
      selectRows([hit.target.row]);
    }
    const key = hit.key;
    queueMicrotask(() => {
      const row =
        document.querySelector<HTMLElement>(`[data-list-row="${key}"]`) ??
        document.querySelector<HTMLElement>(`[data-testid="object-list"]`);
      row?.scrollIntoView({ block: "nearest" });
      document.querySelector<HTMLElement>('[data-testid="object-list"]')?.focus();
    });
  };
  return (
    <div className="object-search" ref={wrap}>
      <div className={`object-search-field${open ? " focused" : ""}`}>
        <input
          ref={input}
          type="search"
          aria-label="Search plate, object and part."
          placeholder="Search plate, object and part."
          value={query}
          onChange={(event) => {
            setQuery(event.target.value);
            setOpen(true);
          }}
          onFocus={() => setOpen(true)}
          onBlur={() => {
            // pointerdown inside the popup prevents focus loss; leaving the field closes.
            queueMicrotask(() => {
              if (!wrap.current?.contains(document.activeElement)) close();
            });
          }}
          onKeyDown={(event) => {
            if (event.key === "Escape") {
              event.preventDefault();
              event.stopPropagation();
              close();
              document.querySelector<HTMLElement>('[data-testid="object-list"]')?.focus();
            }
          }}
        />
      </div>
      {open && (
        <div
          className="object-search-popup"
          role="listbox"
          aria-label="Object search"
          data-testid="object-search-popup"
          onPointerDown={(event) => event.preventDefault()}
        >
          {hits.map(({ row, segments }) => (
            <button
              key={row.key}
              type="button"
              role="option"
              title={row.path}
              data-testid="object-search-hit"
              className="object-search-hit"
              onClick={() => jump(row)}
            >
              {segments.map((segment, index) =>
                segment.mark ? <mark key={index}>{segment.text}</mark> : <span key={index}>{segment.text}</span>,
              )}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
