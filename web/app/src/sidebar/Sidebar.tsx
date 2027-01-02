import { lazy, Suspense, useCallback, useEffect, useRef, useState } from "react";
import { ObjectIcon } from "../shell/icons";
import { useApp } from "../state/store";
import { registerShortcutHost } from "../shortcuts/host";
import { shortcutRegistry } from "../shortcuts/registryInstance";
import { clearOptionJump } from "../state/warningLinks";
import { confirmFilamentSwitch } from "../state/presetSwitch";
import { currentFilamentDraft } from "../state/unsavedChanges";
import { FilamentSection } from "./FilamentSection";
import { ObjectList } from "./ObjectList";
import { ObjectLayersPanel } from "./ObjectLayersPanel";
import { ObjectManipulation } from "./ObjectManipulation";
import { PrinterSection } from "./PrinterSection";
import { ProcessSection } from "./ProcessSection";
import { Section } from "./Section";
import type { SettingsTab } from "./SettingsDialog";
import { SettingsSearchDialog } from "./SettingsSearchDialog";

// Printer/filament tab layouts are only fetched when a preset edit button is used.
const SettingsDialog = lazy(() => import("./SettingsDialog").then((module) => ({ default: module.SettingsDialog })));

export function Sidebar() {
  const scene = useApp((state) => state.scene);
  const sessionSettings = useApp((state) => state.sessionSettings);
  const selection = useApp((state) => state.presetSelection);
  const settings = scene?.settings ?? (selection ? sessionSettings : null);
  const [tab, setTab] = useState<SettingsTab | null>(null);
  const optionJump = useApp((state) => state.optionJump);
  // Phones show the sidebar as a drawer over the viewport; wider layouts collapse it to the edge.
  const [open, setOpen] = useState(false);
  const [collapsed, setCollapsed] = useState(false);
  const [searchOpen, setSearchOpen] = useState(false);
  const searchTrigger = useRef<HTMLButtonElement>(null);
  const toggleSidebar = useCallback(() => {
    setOpen((value) => !value);
    setCollapsed((value) => !value);
  }, []);
  useEffect(() => registerShortcutHost({ toggleSidebar }), [toggleSidebar]);
  const collapseLabel = collapsed ? "Expand sidebar" : "Collapse sidebar";
  useEffect(() => {
    const openSearch = () => setSearchOpen(true);
    window.addEventListener("ares:open-settings-search", openSearch);
    return () => window.removeEventListener("ares:open-settings-search", openSearch);
  }, []);
  useEffect(() => {
    if (!optionJump) return;
    queueMicrotask(() => {
      setOpen(true);
      if (optionJump.scope === "printer") setTab({ kind: "printer" });
      else if (optionJump.scope === "filament") setTab({ kind: "filament", slot: 0 });
      else setTab(null);
    });
  }, [optionJump]);
  const openTab = async (next: SettingsTab) => {
    clearOptionJump();
    if (next.kind === "filament") {
      const state = useApp.getState();
      const current = state.presetSelection;
      if (current) {
        const slotPreset = current.filaments[next.slot];
        const active = currentFilamentDraft(state);
        if (slotPreset && active && active[0] !== slotPreset) {
          const leave = await confirmFilamentSwitch(active[0], active[1], slotPreset);
          if (!leave.allowed) return;
          useApp.setState({ filamentDrafts: leave.filamentDrafts });
        }
      }
    }
    setTab(next);
  };
  return (
    <>
      <button
        className="panel-toggle"
        aria-label="Settings panel"
        aria-controls="sidebar"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
      >
        <span aria-hidden>{open ? "\u2715" : "\u2630"}</span>
      </button>
      <aside className="sidebar" id="sidebar" data-open={open} data-collapsed={collapsed} data-testid="sidebar">
        <button
          ref={searchTrigger}
          type="button"
          className="settings-search-trigger"
          aria-label="Search settings"
          data-testid="settings-search-trigger"
          onClick={() => setSearchOpen(true)}
        >
          Search settings
        </button>
        <PrinterSection settings={settings} openTab={openTab} />
        <FilamentSection settings={settings} openTab={openTab} />
        <Section
          icon={<ObjectIcon />}
          title="Objects"
          extra={scene ? <span data-testid="object-count">{scene.objects.length}</span> : undefined}
        >
          <ObjectList />
          <ObjectLayersPanel />
        </Section>
        <ObjectManipulation />
        <ProcessSection settings={settings} />
        {tab && (settings || (tab.kind === "filament" && selection)) && (
          <Suspense>
            <SettingsDialog
              tab={tab}
              settings={settings}
              focusKey={optionJump?.scope === tab.kind ? optionJump.optionKey : undefined}
              focusToken={optionJump?.scope === tab.kind ? optionJump.token : undefined}
              focusPage={optionJump?.scope === tab.kind ? optionJump.page : undefined}
              onClose={() => {
                clearOptionJump();
                setTab(null);
              }}
            />
          </Suspense>
        )}
      </aside>
      <button
        type="button"
        className="sidebar-collapse"
        aria-label={collapseLabel}
        title={shortcutRegistry.withKey(collapseLabel, "CollapseSidebar")}
        aria-expanded={!collapsed}
        onClick={toggleSidebar}
      >
        <span aria-hidden>{collapsed ? "\u203a" : "\u2039"}</span>
      </button>
      {searchOpen && (
        <SettingsSearchDialog
          onClose={(focusTrigger) => {
            setSearchOpen(false);
            if (focusTrigger) queueMicrotask(() => searchTrigger.current?.focus());
          }}
        />
      )}
    </>
  );
}
