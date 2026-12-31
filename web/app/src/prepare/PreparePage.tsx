import type { Scene } from "@ares-slicer/wasm";
import { useEffect } from "react";
import { cmdDown, isShortcut } from "../shell/keys";
import { copySelection, cutSelection, pasteSelection } from "../state/clipboardActions";
import { deleteAllObjects } from "../state/plates";
import { selectAllPlates, selectCurrentPlateAll } from "../state/selection";
import { useApp } from "../state/store";
import { redo, undo } from "../state/undoRedo";
import { ViewportView } from "../viewport/ViewportView";

/** The Prepare tab pane: mounted for the application, hidden while Preview is shown. */
export function PreparePage({ shown, placed }: { shown: boolean; placed: Scene | null }) {
  const scene = useApp((state) => state.scene);
  // "Delete All" (Shortcut::DeleteAll, Ctrl+D, Shortcuts.cpp:80), enabled on the Prepare tab while the
  // model has objects (MainFrame::can_delete_all, MainFrame.cpp:2128-2131). Undo (Ctrl+Z) and redo
  // (Ctrl+Y, Shortcuts.cpp:74-75, and Ctrl+Shift+Z) act on the plater; a focused field keeps the
  // browser's own undo. The keys act while the tab is shown.
  useEffect(() => {
    if (!shown) return;
    const onKey = (event: KeyboardEvent) => {
      if (!isShortcut(event) || !cmdDown(event) || event.altKey) return;
      const key = event.key.toLowerCase();
      if (key === "z" || key === "y") {
        event.preventDefault();
        void (key === "z" && !event.shiftKey ? undo() : redo());
        return;
      }
      if (key === "c" || key === "x" || key === "v") {
        // Selected page text (a warning, error or code) uses the browser's own copy/cut.
        const text = window.getSelection();
        if ((key === "c" || key === "x") && text && !text.isCollapsed) return;
        event.preventDefault();
        void (key === "v" ? pasteSelection() : key === "c" ? copySelection() : cutSelection());
        return;
      }
      if (key === "a") {
        if (!useApp.getState().scene?.objects.length) return;
        event.preventDefault();
        if (event.shiftKey) selectAllPlates();
        else selectCurrentPlateAll();
        return;
      }
      if (event.shiftKey || key !== "d") return;
      const { scene: current, slice } = useApp.getState();
      if (!current?.objects.length || slice.status === "slicing") return;
      event.preventDefault();
      void deleteAllObjects();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [shown]);
  return (
    <div className="tab-pane" hidden={!shown}>
      <ViewportView scene={placed} shown={shown} editable>
        {!scene && (
          <div className="canvas-hint">
            <div className="canvas-hint-title">Drag a 3MF project or STL model here</div>
            <div className="canvas-hint-sub">or use Import in the top bar</div>
          </div>
        )}
      </ViewportView>
    </div>
  );
}
