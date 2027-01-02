import type { Scene } from "@ares-slicer/wasm";
import { useApp } from "../state/store";
import { ViewportView } from "../viewport/ViewportView";

/** The Prepare tab pane: mounted for the application, hidden while Preview is shown. */
export function PreparePage({ shown, placed }: { shown: boolean; placed: Scene | null }) {
  const scene = useApp((state) => state.scene);
  return (
    <div className="tab-pane" hidden={!shown}>
      <ViewportView scene={placed} shown={shown} editable>
        {(!scene || scene.objects.length === 0) && (
          <div className="canvas-hint">
            <div className="canvas-hint-title">Drag a 3MF project or STL model here</div>
            <div className="canvas-hint-sub">or use Import in the top bar</div>
          </div>
        )}
      </ViewportView>
    </div>
  );
}
