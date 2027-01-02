import type { CustomGcodePlaceholderNode } from "@ares-slicer/wasm";
import { type KeyboardEvent, useEffect, useMemo, useRef, useState } from "react";
import { slicer } from "../state/slicer";
import { useApp } from "../state/store";
import { OrcaIcon } from "./icons";
import { type EditGcodeRow, initialExpanded, loadEditGcodeTree, visibleEditGcodeRows } from "./editGcodeTree";

function highlighted(text: string, mark: EditGcodeRow["highlight"]) {
  if (!mark) return text;
  return (
    <>
      {text.slice(0, mark.start)}
      <mark className="edit-gcode-hit">{text.slice(mark.start, mark.end)}</mark>
      {text.slice(mark.end)}
    </>
  );
}

export function EditGcodeDialog() {
  const prompt = useApp((state) => state.editGcode);
  const defs = useApp((state) => state.configDefs);
  const settings = useApp((state) => state.scene?.settings);
  const configKeys = useMemo(
    () =>
      new Set(
        settings
          ? [settings.printer, settings.process, settings.filament, settings.project].flatMap((section) =>
              Object.keys(section),
            )
          : [],
      ),
    [settings],
  );
  const dialogRef = useRef<HTMLDialogElement>(null);
  const searchRef = useRef<HTMLInputElement>(null);
  const editorRef = useRef<HTMLTextAreaElement>(null);
  const rowRefs = useRef(new Map<string, HTMLDivElement>());
  const savedExpanded = useRef<Record<string, boolean> | null>(null);
  const [tree, setTree] = useState<CustomGcodePlaceholderNode[]>([]);
  const [expanded, setExpanded] = useState<Record<string, boolean>>({});
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [search, setSearch] = useState("");
  const [editorValue, setEditorValue] = useState(prompt?.value ?? "");

  useEffect(() => {
    if (dialogRef.current && !dialogRef.current.open) dialogRef.current.showModal();
  }, []);
  useEffect(() => {
    searchRef.current?.focus();
    const editor = editorRef.current;
    if (editor) {
      editor.setSelectionRange(editor.value.length, editor.value.length);
      editor.scrollTop = editor.scrollHeight;
    }
  }, []);
  useEffect(() => {
    if (!prompt || !defs) return;
    let stale = false;
    void (async () => {
      try {
        const loaded = await loadEditGcodeTree(prompt.key, defs, configKeys);
        if (stale) return;
        setTree(loaded);
        const next: Record<string, boolean> = {};
        initialExpanded(loaded, next);
        setExpanded(next);
        setSelectedId(null);
        setSearch("");
        savedExpanded.current = null;
      } catch {
        if (!stale) setTree([]);
      }
    })();
    return () => {
      stale = true;
    };
  }, [prompt, defs, configKeys]);

  const rows = useMemo(() => visibleEditGcodeRows(tree, expanded, search), [tree, expanded, search]);
  const selected = rows.find((row) => row.id === selectedId) ?? null;
  const selectedNode = selected && selected.node.key !== null ? selected.node : null;

  if (!prompt) return null;
  const close = (save: boolean) => {
    const next = editorValue;
    const onSave = prompt.onSave;
    useApp.setState({ editGcode: null });
    if (save) onSave(next);
  };
  const toggle = (row: EditGcodeRow) => {
    if (search) return;
    setExpanded((previous) => ({ ...previous, [row.id]: !row.expanded }));
  };
  const focusRow = (id: string) => {
    setSelectedId(id);
    rowRefs.current.get(id)?.focus();
  };
  const insert = async (node: CustomGcodePlaceholderNode) => {
    if (node.key === null) return;
    const editor = editorRef.current;
    if (!editor) return;
    const cursor = editor.selectionStart ?? editor.value.length;
    const result = await slicer.insertCustomGcodePlaceholder(editor.value, cursor, node.text);
    editor.focus();
    editor.setSelectionRange(cursor, cursor);
    if (!document.execCommand("insertText", false, result.inserted)) {
      editor.setRangeText(result.inserted, cursor, cursor, "end");
    }
    setEditorValue(editor.value);
    editor.setSelectionRange(result.selectionStart, result.selectionEnd);
  };
  const activate = (row: EditGcodeRow) => {
    if (row.node.key === null) toggle(row);
    else void insert(row.node);
  };
  const updateSearch = (next: string) => {
    if (!search && next) savedExpanded.current = expanded;
    if (search && !next && savedExpanded.current) {
      setExpanded(savedExpanded.current);
      savedExpanded.current = null;
    }
    setSearch(next);
  };
  const onTreeKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (!rows.length) return;
    const index = rows.findIndex((row) => row.id === selectedId);
    const current = index >= 0 ? rows[index] : rows[0];
    switch (event.key) {
      case "ArrowDown":
        event.preventDefault();
        focusRow(rows[Math.min(index < 0 ? 0 : index + 1, rows.length - 1)].id);
        break;
      case "ArrowUp":
        event.preventDefault();
        focusRow(rows[Math.max(index < 0 ? 0 : index - 1, 0)].id);
        break;
      case "ArrowRight":
        event.preventDefault();
        if (current.hasChildren && !current.expanded) toggle(current);
        else if (current.hasChildren && index >= 0) {
          const child = rows[index + 1];
          if (child && child.depth > current.depth) focusRow(child.id);
        }
        break;
      case "ArrowLeft":
        event.preventDefault();
        if (current.hasChildren && current.expanded) toggle(current);
        else if (current.parentId) focusRow(current.parentId);
        break;
      case "Home":
        event.preventDefault();
        focusRow(rows[0].id);
        break;
      case "End":
        event.preventDefault();
        focusRow(rows[rows.length - 1].id);
        break;
      case "Enter":
        event.preventDefault();
        activate(current);
        break;
    }
  };

  return (
    <dialog
      ref={dialogRef}
      className="dialog edit-gcode-dialog"
      aria-label={`Edit Custom G-code (${prompt.key})`}
      onCancel={(event) => {
        event.preventDefault();
        close(false);
      }}
    >
      <div className="edit-gcode-body">
        <div className="edit-gcode-caption">Built-in placeholders (Double click item to add to G-code):</div>
        <div className="edit-gcode-panes">
          <div className="edit-gcode-side">
            <input
              ref={searchRef}
              className="edit-gcode-search"
              type="search"
              value={search}
              placeholder="Search G-code placeholders"
              aria-label="Search G-code placeholders"
              onChange={(event) => updateSearch(event.target.value)}
            />
            <div className="edit-gcode-tree" role="tree" aria-label="Placeholders" onKeyDown={onTreeKeyDown}>
              {rows.map((row) => (
                <div
                  key={row.id}
                  ref={(element) => {
                    if (element) rowRefs.current.set(row.id, element);
                    else rowRefs.current.delete(row.id);
                  }}
                  role="treeitem"
                  aria-label={row.node.text}
                  aria-level={row.depth + 1}
                  aria-expanded={row.hasChildren ? row.expanded : undefined}
                  aria-selected={selectedId === row.id}
                  tabIndex={selectedId === row.id ? 0 : -1}
                  className={`edit-gcode-row${selectedId === row.id ? " selected" : ""}`}
                  style={{ paddingLeft: 4 + row.depth * 14 }}
                  onClick={() => setSelectedId(row.id)}
                  onDoubleClick={(event) => {
                    event.preventDefault();
                    activate(row);
                  }}
                >
                  {row.node.key === null ? (
                    <button
                      type="button"
                      className="edit-gcode-expander"
                      tabIndex={-1}
                      aria-label={row.expanded ? "Collapse" : "Expand"}
                      onClick={(event) => {
                        event.stopPropagation();
                        toggle(row);
                      }}
                    >
                      {row.hasChildren ? (row.expanded ? "▾" : "▸") : ""}
                    </button>
                  ) : (
                    <span className="edit-gcode-expander" />
                  )}
                  <OrcaIcon name={row.node.icon} size={14} />
                  <span className="edit-gcode-row-text">{highlighted(row.node.text, row.highlight)}</span>
                </div>
              ))}
            </div>
          </div>
          <button
            type="button"
            className="edit-gcode-add"
            title="Add selected placeholder to G-code"
            disabled={!selectedNode}
            onClick={() => selectedNode && void insert(selectedNode)}
          >
            +
          </button>
          <textarea
            ref={editorRef}
            className="edit-gcode-editor"
            spellCheck={false}
            aria-label="G-code"
            value={editorValue}
            onChange={(event) => setEditorValue(event.target.value)}
          />
        </div>
        <div className="edit-gcode-detail">
          {selectedNode ? (
            <>
              <div className="edit-gcode-detail-label">
                {(selectedNode.labelLine ?? selectedNode.text).split("\n").map((line, index) => (
                  <div key={index}>{line}</div>
                ))}
              </div>
              {selectedNode.tooltip && <div className="edit-gcode-detail-tooltip">{selectedNode.tooltip}</div>}
            </>
          ) : (
            <div className="edit-gcode-detail-label">Select placeholder</div>
          )}
        </div>
      </div>
      <div className="dialog-footer">
        <button type="button" className="button primary" onClick={() => close(true)}>
          OK
        </button>
        <button type="button" className="button" onClick={() => close(false)}>
          Cancel
        </button>
      </div>
    </dialog>
  );
}
