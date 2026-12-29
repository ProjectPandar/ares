import type { Viewport } from "./Viewport";
import {
  alignSectionView,
  setSectionPanelOpen,
  setSectionRatio,
  toggleSectionView,
  useSectionView,
} from "./sectionViewState";

/** GLCanvas3D canvas toolbar: Section view button and its panel (slice 1). */
export function CanvasToolbar({ viewport }: { viewport: Viewport | null }) {
  const ratio = useSectionView((state) => state.ratio);
  const panelOpen = useSectionView((state) => state.panelOpen);

  const align = () => {
    alignSectionView(viewport?.section.cameraForward() ?? [0, 1, 0]);
  };

  return (
    <div className="canvas-toolbar" role="toolbar" aria-label="Canvas toolbar">
      {panelOpen && (
        <section className="popup section-panel" aria-label="Section view">
          <details className="section-tips">
            <summary>Section view tips</summary>
            <ul>
              <li>Alt+Mouse wheel: Move section plane</li>
              <li>Mouse wheel on icon: Move section plane</li>
              <li>Right click on icon: Toggle section view</li>
              <li>Middle click on icon: Set viewing angle</li>
            </ul>
          </details>
          <div className="section-row">
            <button
              type="button"
              className="button section-button"
              aria-pressed={ratio !== 0}
              title="Section view"
              aria-label="Section view"
              onClick={() => setSectionPanelOpen(!panelOpen)}
              onWheel={(event) => {
                event.preventDefault();
                setSectionRatio(useSectionView.getState().ratio + (event.deltaY < 0 ? 0.01 : -0.01));
              }}
              onContextMenu={(event) => {
                event.preventDefault();
                toggleSectionView();
              }}
              onMouseDown={(event) => {
                if (event.button === 1) {
                  event.preventDefault();
                  align();
                }
              }}
            >
              Section view
            </button>
            <input
              type="range"
              aria-label="Section view slider"
              min={0}
              max={1}
              step={0.01}
              value={ratio}
              onChange={(event) => setSectionRatio(Number(event.target.value))}
            />
            <input
              type="number"
              aria-label="Section view ratio"
              min={0}
              max={1}
              step={0.01}
              value={ratio.toFixed(2)}
              onChange={(event) => {
                const value = Number(event.target.value);
                if (Number.isFinite(value)) setSectionRatio(value);
              }}
            />
            <button type="button" className="button" onClick={align}>
              Set viewing angle
            </button>
            <button
              type="button"
              className="button"
              aria-label="Reset section view"
              disabled={ratio === 0}
              onClick={() => setSectionRatio(0)}
            >
              Reset
            </button>
          </div>
        </section>
      )}
      <button
        type="button"
        className="button canvas-toolbar-button"
        aria-pressed={ratio !== 0}
        title="Section view"
        aria-label="Section view button"
        onClick={() => setSectionPanelOpen(!panelOpen)}
        onWheel={(event) => {
          event.preventDefault();
          setSectionRatio(useSectionView.getState().ratio + (event.deltaY < 0 ? 0.01 : -0.01));
        }}
        onContextMenu={(event) => {
          event.preventDefault();
          toggleSectionView();
        }}
        onMouseDown={(event) => {
          if (event.button === 1) {
            event.preventDefault();
            align();
          }
        }}
      >
        Section view
      </button>
    </div>
  );
}
