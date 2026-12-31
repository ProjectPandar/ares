import { useEffect, useRef, useState } from "react";
import { closePublishDialog } from "../state/publishDialog";
import { mixedComponents, slotColour, type PublishDialogData } from "../state/publishDialogData";
import {
  buildPublishSelection,
  emptyMaterial,
  mixedDependencyIssues,
  type MaterialState,
  type MixedDependencyIssue,
} from "../state/publishDialogEntries";
import { exportPublishedProject } from "../state/publishExport";
import { applyPublishSelection } from "../state/publishDialogSelection";
import { useApp } from "../state/store";
import type { PublishModelRow, PublishModelTab } from "../sidebar/publishModel";
import { OrcaIcon } from "./icons";
import { PublishDialogPages } from "./PublishDialogPages";
import { PublishInnerTabs, PublishOuterTabs, type PublishOuter as Outer } from "./PublishDialogTabs";
import { PublishDialogToolbar } from "./PublishDialogToolbar";
import { PublishWarningDialog } from "./PublishWarningDialog";
import "./publishDialog.css";

type Pseudo = "selected" | "unselected" | null;

const sectionTitle = (section: Outer) =>
  section === "printer" ? "Printer" : section === "filament" ? "Filament" : "Process";

export function PublishDialogBody({ data }: { data: PublishDialogData }) {
  const { model, keys, values, settingIds, gradientPreviews } = data;
  const defs = useApp((state) => state.configDefs);
  const dialog = useRef<HTMLDialogElement>(null);
  const [outer, setOuter] = useState<Outer>("printer");
  const [inner, setInner] = useState<Record<string, string>>({});
  const [query, setQuery] = useState("");
  const [pseudo, setPseudo] = useState<Pseudo>(null);
  const [menu, setMenu] = useState(false);
  const [warning, setWarning] = useState<MixedDependencyIssue[] | null>(null);
  const suppressEscape = useRef(false);
  const [initial] = useState(() => applyPublishSelection(model, keys, values, useApp.getState().publishedPending));
  const [checked, setChecked] = useState<Set<string>>(initial.checked);
  const [materials, setMaterials] = useState<Record<number, MaterialState>>(initial.materials);
  useEffect(() => {
    dialog.current?.showModal();
  }, []);

  const sectionTabs = model.tabs.filter((tab) => tab.section === outer);
  const activeTab = sectionTabs.find((tab) => tab.id === inner[outer]) ?? sectionTabs[0];
  const materialOf = (slot: number) => materials[slot] ?? emptyMaterial();
  const updateMaterial = (slot: number, patch: (state: MaterialState) => MaterialState) =>
    setMaterials((current) => ({ ...current, [slot]: patch(current[slot] ?? emptyMaterial()) }));
  const rowDisabled = (tab: PublishModelTab) =>
    tab.section === "filament" && tab.slot !== undefined && !tab.mixed && materialOf(tab.slot).full === true;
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
    updateMaterial(tab.slot, (state) => {
      if (row.kind === "color") return { ...state, color: !state.color };
      if (row.kind === "type") return { ...state, type: !state.type };
      return { ...state, keys: { ...state.keys, [row.id]: !state.keys[row.id] } };
    });
  };
  const setEnabled = (tab: PublishModelTab, value: boolean) => {
    const slot = tab.slot!;
    setMaterials((current) => {
      const next = { ...current, [slot]: { ...(current[slot] ?? emptyMaterial()), enable: value } };
      if (value && tab.mixed) {
        for (const component of mixedComponents(values, slot)) {
          const componentSlot = component - 1;
          next[componentSlot] = { ...(next[componentSlot] ?? emptyMaterial()), enable: true, full: true };
        }
      }
      return next;
    });
  };
  const setFull = (tab: PublishModelTab, value: boolean) =>
    updateMaterial(tab.slot!, (state) => ({ ...state, full: value }));
  const tabSelected = (tab: PublishModelTab) => {
    if (tab.section === "filament" && tab.slot !== undefined) return materialOf(tab.slot).enable;
    return tab.groups.some((group) => group.rows.some((row) => row.kind === "setting" && checked.has(row.id)));
  };
  const outerSelected = (id: Outer) => model.tabs.some((tab) => tab.section === id && tabSelected(tab));

  const matches = (tab: PublishModelTab, groupTitle: string, row: PublishModelRow, text: string, mode: Pseudo) => {
    if (mode !== null) return !rowDisabled(tab) && rowChecked(tab, row) === (mode === "selected");
    if (text === "") return true;
    const haystack = `${sectionTitle(tab.section)} ${tab.title} ${groupTitle} ${row.label} ${row.value} ${row.unit}`;
    return haystack.toLowerCase().includes(text.toLowerCase());
  };
  const tabMatches = (tab: PublishModelTab, text: string, mode: Pseudo) =>
    tab.groups.some((group) => group.rows.some((row) => matches(tab, group.title, row, text, mode)));
  const switchToFirstMatch = (text: string, mode: Pseudo) => {
    if (activeTab && tabMatches(activeTab, text, mode)) return;
    const first = model.tabs.find((tab) => tabMatches(tab, text, mode));
    if (!first) return;
    setOuter(first.section);
    setInner((current) => ({ ...current, [first.section]: first.id }));
  };
  const applyText = (text: string) => {
    setQuery(text);
    setPseudo(null);
    switchToFirstMatch(text, null);
  };
  const applyPseudo = (mode: "selected" | "unselected") => {
    const clearing = pseudo === mode;
    setPseudo(clearing ? null : mode);
    if (clearing) switchToFirstMatch(query, null);
    else switchToFirstMatch("", mode);
  };
  const clearPseudo = () => applyText(query);

  const groups =
    activeTab && activeTab.slot !== undefined && activeTab.section === "filament" && !materialOf(activeTab.slot).enable
      ? []
      : activeTab
        ? activeTab.groups
            .map((group) => ({
              ...group,
              rows: group.rows.filter((row) => matches(activeTab, group.title, row, query, pseudo)),
            }))
            .filter((group) => group.rows.length > 0)
        : [];
  const materialEnabled =
    activeTab?.section !== "filament" ||
    (activeTab.slot !== undefined && materialOf(activeTab.slot).enable && !activeTab.mixed);
  const mixedEnabled = activeTab?.section === "filament" && activeTab.mixed && materialOf(activeTab.slot!).enable;
  const info = !activeTab
    ? null
    : activeTab.mixed
      ? mixedEnabled
        ? 'Mixed filament - published as a whole when "Enable" above is selected'
        : null
      : activeTab.section === "filament" && !materialEnabled
        ? null
        : groups.length === 0
          ? pseudo
            ? pseudo === "selected"
              ? "No selected items..."
              : "All items selected..."
            : "No matching items..."
          : null;
  const visibleCount =
    activeTab && activeTab.section !== "filament"
      ? groups.reduce((total, group) => total + group.rows.length, 0)
      : activeTab && activeTab.slot !== undefined && materialEnabled
        ? groups.reduce((total, group) => total + group.rows.length, 0)
        : 0;
  const filtering = query !== "" || pseudo !== null;
  const listEmpty = visibleCount === 0;

  const selectAll = (value: boolean) => {
    setChecked((current) => {
      const next = new Set(current);
      for (const tab of model.tabs) {
        if (tab.section === "filament") continue;
        for (const group of tab.groups)
          for (const row of group.rows) {
            if (row.kind !== "setting") continue;
            if (value) next.add(row.id);
            else next.delete(row.id);
          }
      }
      return next;
    });
    setMaterials((current) => {
      const next: Record<number, MaterialState> = { ...current };
      for (const tab of model.tabs) {
        if (tab.section !== "filament" || tab.slot === undefined) continue;
        const slot = tab.slot;
        const previous = current[slot] ?? emptyMaterial();
        const state: MaterialState = { ...previous, enable: value, keys: { ...previous.keys } };
        if (!previous.full && !tab.mixed)
          for (const group of tab.groups)
            for (const row of group.rows) {
              if (row.kind === "color") state.color = value;
              else if (row.kind === "type") state.type = value;
              else state.keys[row.id] = value;
            }
        next[slot] = state;
      }
      if (value)
        for (const tab of model.tabs)
          if (tab.section === "filament" && tab.mixed && tab.slot !== undefined && next[tab.slot]?.enable)
            for (const component of mixedComponents(values, tab.slot)) {
              const componentSlot = component - 1;
              next[componentSlot] = { ...(next[componentSlot] ?? emptyMaterial()), enable: true, full: true };
            }
      return next;
    });
  };

  const selectVisible = (value: boolean) => {
    if (!activeTab) return;
    const clearPseudoFilter = (pseudo === "unselected" && !value) || (pseudo === "selected" && value);
    const targets: { tab: PublishModelTab; row: PublishModelRow }[] = [];
    for (const group of activeTab.groups)
      for (const row of group.rows)
        if (matches(activeTab, group.title, row, query, pseudo)) targets.push({ tab: activeTab, row });
    setChecked((current) => {
      const next = new Set(current);
      for (const { tab, row } of targets) {
        if (tab.section === "filament" || row.kind !== "setting") continue;
        if (value) next.add(row.id);
        else next.delete(row.id);
      }
      return next;
    });
    setMaterials((current) => {
      const next = { ...current };
      for (const { tab, row } of targets) {
        if (tab.section !== "filament" || tab.slot === undefined) continue;
        const state = { ...(next[tab.slot] ?? emptyMaterial()), keys: { ...(next[tab.slot]?.keys ?? {}) } };
        if (row.kind === "color") state.color = value;
        else if (row.kind === "type") state.type = value;
        else state.keys[row.id] = value;
        next[tab.slot] = state;
      }
      return next;
    });
    if (clearPseudoFilter) {
      setPseudo(null);
      setQuery("");
    }
  };

  const activeMaterial =
    activeTab?.section === "filament" && activeTab.slot !== undefined ? materialOf(activeTab.slot) : null;
  const publish = async () => {
    const { selectedKeys, entries } = buildPublishSelection(model, keys, values, defs, settingIds, checked, materialOf);
    useApp.setState({ publishedPending: { keys: selectedKeys, material: entries, legacy: false } });
    setWarning(null);
    closePublishDialog();
    try {
      await exportPublishedProject(selectedKeys, entries);
    } catch (error) {
      console.error(error);
      useApp.setState({
        publishError:
          "Failed to export the published 3MF file.\nPlease check whether the folder exists online or if other programs have the file open.",
      });
    }
  };
  const onOk = () => {
    const issues = mixedDependencyIssues(model, values, materialOf);
    if (issues.length > 0) {
      setWarning(issues);
      return;
    }
    void publish();
  };

  return (
    <dialog
      ref={dialog}
      className="dialog publish-dialog"
      aria-label="Publish 3MF..."
      onCancel={(event) => {
        event.preventDefault();
        if (suppressEscape.current) {
          suppressEscape.current = false;
        } else if (warning) {
          suppressEscape.current = true;
          setWarning(null);
        } else {
          closePublishDialog();
        }
      }}
      onKeyDown={(event) => {
        if (event.key !== "Escape") return;
        if (warning) {
          event.preventDefault();
          event.stopPropagation();
          suppressEscape.current = true;
          setWarning(null);
        } else if (suppressEscape.current) {
          event.preventDefault();
          suppressEscape.current = false;
        }
      }}
    >
      <PublishDialogToolbar
        query={query}
        pseudo={pseudo}
        menu={menu}
        filtering={filtering}
        listEmpty={listEmpty}
        onQuery={applyText}
        onFocusSearch={() => {
          if (pseudo !== null) applyText(query);
        }}
        onClearPseudo={clearPseudo}
        onMenu={setMenu}
        onAll={() => selectAll(true)}
        onNone={() => selectAll(false)}
        onSelectVisible={selectVisible}
        onFilter={(selected) => applyPseudo(selected ? "selected" : "unselected")}
      />
      <PublishOuterTabs outer={outer} selected={outerSelected} onOuter={setOuter} />
      <PublishInnerTabs
        outer={outer}
        tabs={sectionTabs}
        activeTab={activeTab}
        values={values}
        selected={tabSelected}
        onChoose={(tab) => setInner((current) => ({ ...current, [tab.section]: tab.id }))}
      />
      <PublishDialogPages
        tab={activeTab ?? null}
        groups={groups}
        material={activeMaterial}
        values={values}
        gradientPreviews={gradientPreviews}
        info={info}
        rowChecked={rowChecked}
        onToggleRow={toggleRow}
        onEnable={setEnabled}
        onFull={setFull}
        slotColour={(slot) => slotColour(values, slot)}
      />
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
            <OrcaIcon name="toolbar_wiki" size={16} />
          </a>
          <a
            className="publish-guide"
            aria-label="Video Guide"
            title="Video Guide&#10;https://www.youtube.com/watch?v=-xt1N29UIOg"
            href="https://www.youtube.com/watch?v=-xt1N29UIOg"
            target="_blank"
            rel="noopener noreferrer"
          >
            <OrcaIcon name="toolbar_video_guide" size={16} />
          </a>
        </div>
        <div className="publish-actions">
          <button type="button" className="button primary" onClick={onOk}>
            OK
          </button>
          <button type="button" className="button" onClick={closePublishDialog}>
            Cancel
          </button>
        </div>
      </footer>
      {warning && (
        <PublishWarningDialog
          values={values}
          issues={warning}
          onCancel={() => setWarning(null)}
          onPublish={() => void publish()}
        />
      )}
    </dialog>
  );
}
