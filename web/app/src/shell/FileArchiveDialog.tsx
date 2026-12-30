import { type KeyboardEvent, useEffect, useRef, useState } from "react";
import { selectedEntries, setAll, toggleNode, type ArchiveNode } from "../state/zipArchive";
import { useApp } from "../state/store";
import { DialogHeader } from "./DialogHeader";

/** `FileArchiveDialog` (`FileArchiveDialog.cpp:192-425`): tree of model entries, All/None/Open/Cancel. */
export function FileArchiveDialog() {
  const prompt = useApp((state) => state.archivePrompt);
  if (!prompt) return null;
  return <Dialog key={prompt.id} filename={prompt.filename} initial={prompt.roots} resolve={prompt.resolve} />;
}

function Dialog({
  filename,
  initial,
  resolve,
}: {
  filename: string;
  initial: ArchiveNode[];
  resolve: (selected: NonNullable<ArchiveNode["entry"]>[] | null) => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [roots] = useState<ArchiveNode[]>(initial);
  const [version, setVersion] = useState(0);
  useEffect(() => dialog.current!.showModal(), []);
  const refresh = () => setVersion((value) => value + 1);
  const finish = (selected: ReturnType<typeof selectedEntries> | null) => {
    dialog.current?.close();
    resolve(selected);
  };
  const all = () => {
    setAll(roots, true);
    refresh();
  };
  const none = () => {
    setAll(roots, false);
    refresh();
  };
  const onKeyDown = (event: KeyboardEvent<HTMLDialogElement>) => {
    if (event.key !== "Tab") return;
    const controls = event.currentTarget.querySelectorAll<HTMLElement>("button:not(:disabled), input:not(:disabled)");
    const first = controls[0];
    const last = controls[controls.length - 1];
    if (event.target === (event.shiftKey ? first : last)) {
      event.preventDefault();
      (event.shiftKey ? last : first).focus();
    }
  };
  const render = (nodes: ArchiveNode[], depth = 0) =>
    nodes.map((node) => (
      <div key={node.path} className="archive-row" role="treeitem" aria-level={depth + 1}>
        <label className="check" style={{ paddingLeft: `${depth * 18}px` }}>
          <input
            type="checkbox"
            checked={node.toggle}
            aria-label={node.path}
            onChange={(event) => {
              toggleNode(roots, node, event.target.checked);
              refresh();
            }}
          />
          <span>{node.name}</span>
        </label>
        {node.children.length > 0 && <div role="group">{render(node.children, depth + 1)}</div>}
      </div>
    ));
  return (
    <dialog
      ref={dialog}
      className="dialog archive-dialog"
      aria-labelledby="archive-preview-title"
      onCancel={(event) => {
        event.preventDefault();
        finish(null);
      }}
      onKeyDown={onKeyDown}
    >
      <DialogHeader
        id="archive-preview-title"
        title="Archive preview"
        description={filename}
        close={() => finish(null)}
      />
      <div className="dialog-body">
        <div className="archive-columns">
          <span aria-hidden="true">{"\u2714"}</span>
          <span>filename</span>
        </div>
        <div className="archive-tree" role="tree" aria-label="Archive entries">
          {render(roots)}
        </div>
      </div>
      <footer className="dialog-footer archive-footer">
        <button type="button" className="button" onClick={all}>
          All
        </button>
        <button type="button" className="button" onClick={none}>
          None
        </button>
        <span className="spacer" />
        <button
          type="button"
          className="button primary"
          data-version={version}
          onClick={() => finish(selectedEntries(roots))}
        >
          Open
        </button>
        <button type="button" className="button" onClick={() => finish(null)}>
          Cancel
        </button>
      </footer>
    </dialog>
  );
}
