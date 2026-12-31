import { useEffect, useRef, useState } from "react";
import type { Viewport } from "./Viewport";
import { toggleCenterOfMass } from "../state/centerOfMass";
import { useApp } from "../state/store";
import { OrcaIcon } from "../shell/icons";
import { toggleViewMenu, useViewMenu, type ViewMenuKey } from "./viewMenuState";
import {
  alignSectionView,
  setSectionPanelOpen,
  setSectionRatio,
  toggleSectionView,
  useSectionView,
} from "./sectionViewState";

function RatioField() {
  const ratio = useSectionView((state) => state.ratio);
  const formatted = ratio.toFixed(2);
  const [text, setText] = useState(formatted);
  const focused = useRef(false);
  useEffect(() => {
    if (!focused.current) setText(formatted);
  }, [formatted]);
  const commit = (input: HTMLInputElement) => {
    focused.current = false;
    if (input.value !== formatted) {
      const value = Number(input.value);
      if (Number.isFinite(value) && input.value.trim() !== "") setSectionRatio(value);
    }
    setText(useSectionView.getState().ratio.toFixed(2));
  };
  return (
    <input
      type="number"
      aria-label="Section view ratio"
      min={0}
      max={1}
      step={0.01}
      value={text}
      onFocus={(event) => {
        focused.current = true;
        event.currentTarget.select();
      }}
      onChange={(event) => setText(event.target.value)}
      onBlur={(event) => commit(event.currentTarget)}
      onKeyDown={(event) => {
        if (event.key === "Enter") event.currentTarget.blur();
      }}
    />
  );
}

/** GLCanvas3D canvas toolbar: Section view button and its panel (slice 1). */
export function CanvasToolbar({
  viewport,
  canvas = "prepare",
}: {
  viewport: Viewport | null;
  canvas?: "prepare" | "preview" | "assembly";
}) {
  const ratio = useSectionView((state) => state.ratio);
  const panelOpen = useSectionView((state) => state.panelOpen);
  const wheelButton = useRef<HTMLButtonElement | null>(null);
  const align = () => alignSectionView(viewport?.section.cameraForward() ?? [0, 1, 0]);

  useEffect(() => {
    const button = wheelButton.current;
    if (!button) return;
    const onWheel = (event: WheelEvent) => {
      event.preventDefault();
      setSectionRatio(useSectionView.getState().ratio + (event.deltaY < 0 ? 0.01 : -0.01));
    };
    button.addEventListener("wheel", onWheel, { passive: false });
    return () => button.removeEventListener("wheel", onWheel);
  }, []);
  useEffect(() => {
    if (!panelOpen) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      event.preventDefault();
      event.stopImmediatePropagation();
      setSectionPanelOpen(false);
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [panelOpen]);

  const [menuOpen, setMenuOpen] = useState(false);
  const menuRoot = useRef<HTMLDivElement | null>(null);
  useEffect(() => {
    if (!menuOpen) return;
    const down = (event: PointerEvent) => {
      if (!menuRoot.current?.contains(event.target as Node)) setMenuOpen(false);
    };
    const key = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      event.preventDefault();
      event.stopImmediatePropagation();
      setMenuOpen(false);
    };
    window.addEventListener("pointerdown", down);
    window.addEventListener("keydown", key, true);
    return () => {
      window.removeEventListener("pointerdown", down);
      window.removeEventListener("keydown", key, true);
    };
  }, [menuOpen]);
  const view = useViewMenu();
  const showCenterOfMass = useApp((state) => state.showCenterOfMass);
  const prepare = canvas === "prepare";
  const notAssembly = canvas !== "assembly";
  const rows: { key: ViewMenuKey | "centerOfMass"; label: string; enabled: boolean; checked: boolean }[] = [
    { key: "navigator", label: "3D Navigator", enabled: notAssembly, checked: view.navigator },
    { key: "zoomButton", label: "Zoom button", enabled: true, checked: view.zoomButton },
    { key: "overhang", label: "Overhangs", enabled: prepare, checked: view.overhang },
    { key: "outline", label: "Outline", enabled: canvas !== "preview", checked: view.outline },
    { key: "wireframe", label: "Wireframe", enabled: canvas !== "preview", checked: view.wireframe },
    { key: "xray", label: "X-Ray", enabled: canvas !== "preview", checked: view.xray },
    { key: "axes", label: "Axes", enabled: notAssembly, checked: view.axes },
    { key: "gridlines", label: "Gridlines", enabled: notAssembly, checked: view.gridlines },
    { key: "focusMode", label: "Focus mode", enabled: prepare, checked: view.focusMode },
    { key: "labels", label: "Labels", enabled: prepare, checked: view.labels },
    { key: "centerOfMass", label: "Center of mass", enabled: notAssembly, checked: showCenterOfMass },
  ];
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
            <span>Section view</span>
            <input
              type="range"
              aria-label="Section view slider"
              min={0}
              max={1}
              step={0.01}
              value={ratio}
              onChange={(event) => setSectionRatio(Number(event.target.value))}
            />
            <RatioField />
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
      {view.zoomButton && (
        <button
          type="button"
          className="button canvas-toolbar-button"
          aria-label="Fit camera to scene or selected object."
          title="Fit camera to scene or selected object."
          onClick={() => viewport?.zoomFit()}
        >
          <OrcaIcon name="canvas_zoom" themePair hoverPair />
        </button>
      )}
      <div className="canvas-toolbar-menu" ref={menuRoot}>
        {menuOpen && (
          <div className="popup view-menu" role="menu" aria-label="View menu">
            {rows.map((row) => (
              <button
                key={row.key}
                type="button"
                role="menuitemcheckbox"
                aria-checked={row.checked}
                disabled={!row.enabled}
                onClick={() => {
                  if (row.key === "centerOfMass") toggleCenterOfMass();
                  else {
                    toggleViewMenu(row.key);
                    if (row.key === "focusMode" && !view.focusMode) viewport?.zoomTo("plate");
                  }
                }}
              >
                {row.label}
              </button>
            ))}
          </div>
        )}
        <button
          type="button"
          className="button canvas-toolbar-button"
          aria-label="View menu"
          aria-expanded={menuOpen}
          onClick={() => setMenuOpen(!menuOpen)}
        >
          <OrcaIcon name="canvas_menu" themePair hoverPair />
        </button>
      </div>
      <button
        type="button"
        className="button canvas-toolbar-button"
        aria-pressed={ratio !== 0}
        title="Section view"
        aria-label="Section view button"
        ref={wheelButton}
        onClick={() => setSectionPanelOpen(!panelOpen)}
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
        <OrcaIcon name={ratio !== 0 ? "canvas_section_active" : "canvas_section"} themePair hoverPair />
      </button>
    </div>
  );
}
