import { useEffect, useRef, useState } from "react";
import { closePublishDialog } from "../state/publishDialog";
import type { PublishDialogData } from "../state/publishDialogData";
import { buildPublishSelection, emptyMaterial, type MaterialState } from "../state/publishDialogEntries";
import { exportPublishedProject } from "../state/publishExport";
import { useApp } from "../state/store";
import type { PublishModelRow, PublishModelTab } from "../sidebar/publishModel";
import { OrcaIcon } from "./icons";
import "./publishDialog.css";
type Outer = "printer" | "filament" | "process";
const outerTabs: readonly { id: Outer; title: string; icon: string }[] = [
  { id: "printer", title: "Printer", icon: "printer" },
  { id: "filament", title: "Filament", icon: "filament" },
  { id: "process", title: "Process", icon: "process" },
];

export function PublishDialogBody({ data }: { data: PublishDialogData }) {
  const { model, keys, values, settingIds } = data;
  const defs = useApp((state) => state.configDefs);
  const dialog = useRef<HTMLDialogElement>(null);
  const search = useRef<HTMLInputElement>(null);
  const [outer, setOuter] = useState<Outer>("printer");
  const [inner, setInner] = useState<Record<string, string>>({});
  const [query, setQuery] = useState("");
  const [pseudo, setPseudo] = useState<"selected" | "unselected" | null>(null);
  const [menu, setMenu] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [checked, setChecked] = useState<Set<string>>(() => {
    const result = new Set<string>();
    for (const tab of model.tabs)
      for (const group of tab.groups)
        for (const row of group.rows) if (row.kind === "setting" && row.ticked) result.add(row.id);
    return result;
  });
  const [materials, setMaterials] = useState<Record<number, MaterialState>>(() => {
    const result: Record<number, MaterialState> = {};
    for (const tab of model.tabs) {
      if (tab.section !== "filament" || tab.slot === undefined) continue;
      const state = emptyMaterial();
      if (!tab.mixed)
        for (const group of tab.groups)
          for (const row of group.rows) if (row.kind === "setting" && row.ticked) state.keys[row.id] = true;
      result[tab.slot] = state;
    }
    return result;
  });
  useEffect(() => {
    dialog.current?.showModal();
    search.current?.focus();
  }, []);

  const sectionTabs = model.tabs.filter((tab) => tab.section === outer);
  const activeTab = sectionTabs.find((tab) => tab.id === inner[outer]) ?? sectionTabs[0];
  const materialOf = (slot: number) => materials[slot] ?? emptyMaterial();
  const updateMaterial = (slot: number, patch: (state: MaterialState) => MaterialState) =>
    setMaterials((current) => ({ ...current, [slot]: patch(current[slot] ?? emptyMaterial()) }));

  const rowChecked = (tab: PublishModelTab, row: PublishModelRow) => {
    if (tab.section !== "filament" || tab.slot === undefined) return checked.has(row.id);
    const state = materialOf(tab.slot);
    if (row.kind === "color") return state.color;
    if (row.kind === "type") return state.type;
    return !!state.keys[row.id];
  };
  const toggleRow = (tab: PublishModelTab, row: PublishModelRow) => {
    if (tab.section !== "filament" || tab.slot === undefined) {
      setChecked((current) => {
        const next = new Set(current);
        if (next.has(row.id)) next.delete(row.id);
        else next.add(row.id);
        return next;
      });
      return;
    }
    const slot = tab.slot;
    updateMaterial(slot, (state) => {
      if (row.kind === "color") return { ...state, color: !state.color };
      if (row.kind === "type") return { ...state, type: !state.type };
      return { ...state, keys: { ...state.keys, [row.id]: !state.keys[row.id] } };
    });
  };
  const tabSelected = (tab: PublishModelTab) => {
    if (tab.section === "filament" && tab.slot !== undefined) return materialOf(tab.slot).enable;
    return tab.groups.some((group) => group.rows.some((row) => row.kind === "setting" && checked.has(row.id)));
  };
  const outerSelected = (id: Outer) => model.tabs.some((tab) => tab.section === id && tabSelected(tab));

  const visible = (tab: PublishModelTab, groupTitle: string, row: PublishModelRow) => {
    const q = query.trim().toLowerCase();
    if (q && ![tab.title, groupTitle, row.label, row.value, row.unit].join(" ").toLowerCase().includes(q)) return false;
    if (pseudo !== null && rowChecked(tab, row) !== (pseudo === "selected")) return false;
    return true;
  };
  const groups = activeTab
    ? activeTab.groups
        .map((group) => ({ ...group, rows: group.rows.filter((row) => visible(activeTab, group.title, row)) }))
        .filter((group) => group.rows.length > 0)
    : [];

  const setAll = (value: boolean) => {
    const next = new Set<string>();
    const material: Record<number, MaterialState> = {};
    for (const tab of model.tabs) {
      if (tab.section === "filament" && tab.slot !== undefined) {
        const state = emptyMaterial();
        state.enable = value;
        if (value && !tab.mixed)
          for (const group of tab.groups)
            for (const row of group.rows) {
              if (row.kind === "color") state.color = true;
              else if (row.kind === "type") state.type = true;
              else state.keys[row.id] = true;
            }
        material[tab.slot] = state;
        continue;
      }
      if (value)
        for (const group of tab.groups) for (const row of group.rows) if (row.kind === "setting") next.add(row.id);
    }
    setChecked(next);
    setMaterials(material);
  };

  const onOk = async () => {
    try {
      const { selectedKeys, entries } = buildPublishSelection(
        model,
        keys,
        values,
        defs,
        settingIds,
        checked,
        materialOf,
      );
      await exportPublishedProject(selectedKeys, entries);
      closePublishDialog();
    } catch (cause) {
      setError((cause as Error).message);
    }
  };

  const activeMaterial =
    activeTab?.section === "filament" && activeTab.slot !== undefined ? materialOf(activeTab.slot) : null;
  return (
    <dialog
      ref={dialog}
      className="dialog publish-dialog"
      aria-label="Publish 3MF..."
      onCancel={(event) => {
        event.preventDefault();
        closePublishDialog();
      }}
    >
      <div className="publish-head">
        <p className="publish-message">Select which settings to be published in the 3MF file</p>
        <div className="publish-toolbar">
          <input
            ref={search}
            className="publish-search"
            type="text"
            placeholder="Type to filter..."
            aria-label="Search settings"
            value={query}
            onChange={(event) => {
              setQuery(event.target.value);
              setPseudo(null);
            }}
          />
          <button type="button" className="publish-link" onClick={() => setAll(true)}>
            All
          </button>
          <button type="button" className="publish-link" onClick={() => setAll(false)}>
            None
          </button>
          <button
            type="button"
            className="publish-filter"
            aria-label="Filter"
            aria-haspopup="menu"
            aria-expanded={menu}
            onClick={() => setMenu((value) => !value)}
          >
            ▽
          </button>
          {menu && (
            <div className="publish-filter-menu" role="menu" aria-label="Filter">
              <button
                type="button"
                role="menuitem"
                onClick={() => {
                  setAll(true);
                  setMenu(false);
                }}
              >
                Select All
              </button>
              <button
                type="button"
                role="menuitem"
                onClick={() => {
                  setAll(false);
                  setMenu(false);
                }}
              >
                Deselect All
              </button>
              <button
                type="button"
                role="menuitem"
                onClick={() => {
                  setPseudo("selected");
                  setMenu(false);
                }}
              >
                Filter selected
              </button>
              <button
                type="button"
                role="menuitem"
                onClick={() => {
                  setPseudo("unselected");
                  setMenu(false);
                }}
              >
                Filter non-selected
              </button>
            </div>
          )}
        </div>
      </div>
      <div className="publish-tabs" role="tablist" aria-label="Publish categories">
        {outerTabs.map((tab) => (
          <button
            key={tab.id}
            type="button"
            role="tab"
            aria-selected={outer === tab.id}
            aria-label={tab.title}
            className={`publish-outer-tab${outer === tab.id ? " active" : ""}`}
            onClick={() => setOuter(tab.id)}
          >
            <OrcaIcon name={tab.icon} size={16} />
            <span>{tab.title}</span>
            {outerSelected(tab.id) && <span className="publish-dot" />}
          </button>
        ))}
      </div>
      <div className="publish-inner-tabs" role="tablist" aria-label="Publish pages">
        {sectionTabs.map((tab) => (
          <button
            key={tab.id}
            type="button"
            role="tab"
            aria-selected={activeTab?.id === tab.id}
            aria-label={tab.title}
            className={`publish-inner-tab${activeTab?.id === tab.id ? " active" : ""}`}
            onClick={() => setInner((current) => ({ ...current, [outer]: tab.id }))}
          >
            {tab.slot !== undefined && <span className="publish-slot-chip">{tab.slot + 1}</span>}
            <span>{tab.title}</span>
            {tabSelected(tab) && <span className="publish-dot" />}
          </button>
        ))}
      </div>
      <div className="publish-content">
        {activeTab?.section === "filament" && activeMaterial && activeTab.slot !== undefined && (
          <div className="publish-material">
            <div className="publish-material-header">
              <span className="publish-slot-chip">{activeTab.slot + 1}</span>
              <span className="publish-material-title">{activeTab.title}</span>
              <label className="publish-check">
                <input
                  type="checkbox"
                  checked={activeMaterial.enable}
                  onChange={(event) =>
                    updateMaterial(activeTab.slot!, (state) => ({ ...state, enable: event.target.checked }))
                  }
                />
                <span>Enable</span>
              </label>
            </div>
            {activeMaterial.enable && !activeTab.mixed && (
              <label className="publish-check publish-full">
                <input
                  type="checkbox"
                  checked={activeMaterial.full}
                  onChange={(event) =>
                    updateMaterial(activeTab.slot!, (state) => ({ ...state, full: event.target.checked }))
                  }
                />
                <span>Full Publish</span>
              </label>
            )}
            {activeMaterial.enable && activeTab.mixed && (
              <p className="publish-mixed-info">
                Mixed filament - published as a whole when "Enable" above is selected
              </p>
            )}
          </div>
        )}
        {activeTab &&
          (activeTab.section !== "filament" || activeMaterial?.enable) &&
          groups.map((group) => (
            <section key={group.title} className="publish-group">
              {group.title && (
                <h3 className="publish-group-title">
                  <OrcaIcon
                    name={group.icon === "custom-gcode_filament" ? "filament" : (group.icon ?? "printer")}
                    size={16}
                  />
                  {group.title}
                </h3>
              )}
              {group.rows.map((row) => {
                const isMaterial = activeTab.section === "filament";
                const ticked = rowChecked(activeTab, row);
                const disabled = isMaterial && activeMaterial?.full === true;
                return (
                  <div
                    key={row.id}
                    className={`publish-row${row.bold ? " is-bold" : ""}`}
                    data-option={row.id}
                    data-kind={row.kind}
                  >
                    <label className="publish-check publish-row-check">
                      <input
                        type="checkbox"
                        aria-label={row.label}
                        checked={ticked}
                        disabled={disabled}
                        onChange={() => toggleRow(activeTab, row)}
                      />
                      <span className="publish-row-label">{row.label}:</span>
                    </label>
                    {row.kind === "color" && row.value && (
                      <span className="publish-colour-chip" style={{ background: row.value }}>
                        {(activeTab.slot ?? 0) + 1}
                      </span>
                    )}
                    <span className="publish-row-value">{row.value}</span>
                    {row.unit && <span className="publish-row-unit">{row.unit}</span>}
                  </div>
                );
              })}
            </section>
          ))}
      </div>
      {error && (
        <p className="publish-error" role="alert">
          Failed to export the published 3MF file. Please check whether the folder exists online or if other programs
          have the file open. {error}
        </p>
      )}
      <footer className="publish-footer">
        <div className="publish-guides">
          <a
            className="publish-guide"
            aria-label="Wiki Guide"
            title="Wiki Guide&#10;https://www.orcaslicer.com/wiki/publishing_3mf/publish_3mf"
            href="https://www.orcaslicer.com/wiki/publishing_3mf/publish_3mf"
            target="_blank"
            rel="noopener noreferrer"
          >
            i
          </a>
          <a
            className="publish-guide"
            aria-label="Video Guide"
            title="Video Guide&#10;https://www.youtube.com/watch?v=-xt1N29UIOg"
            href="https://www.youtube.com/watch?v=-xt1N29UIOg"
            target="_blank"
            rel="noopener noreferrer"
          >
            ▶
          </a>
        </div>
        <div className="publish-actions">
          <button type="button" className="button primary" onClick={() => void onOk()}>
            OK
          </button>
          <button type="button" className="button" onClick={closePublishDialog}>
            Cancel
          </button>
        </div>
      </footer>
    </dialog>
  );
}
