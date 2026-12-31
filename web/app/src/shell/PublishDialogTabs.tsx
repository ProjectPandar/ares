import type { OptionMap } from "@ares-slicer/wasm";
import { slotColour } from "../state/publishDialogData";
import type { PublishModelTab } from "../sidebar/publishModel";
import { OrcaIcon } from "./icons";

export type PublishOuter = "printer" | "filament" | "process";
const outerTabs: readonly { id: PublishOuter; title: string; icon: string }[] = [
  { id: "printer", title: "Printer", icon: "printer" },
  { id: "filament", title: "Filament", icon: "filament" },
  { id: "process", title: "Process", icon: "process" },
];

export function PublishOuterTabs({
  outer,
  selected,
  onOuter,
}: {
  outer: PublishOuter;
  selected: (id: PublishOuter) => boolean;
  onOuter: (id: PublishOuter) => void;
}) {
  return (
    <div className="publish-tabs" role="tablist" aria-label="Publish categories">
      {outerTabs.map((tab) => (
        <button
          key={tab.id}
          type="button"
          role="tab"
          aria-selected={outer === tab.id}
          aria-label={tab.title}
          className={`publish-outer-tab${outer === tab.id ? " active" : ""}`}
          onClick={() => onOuter(tab.id)}
        >
          <OrcaIcon name={tab.icon} size={16} />
          <span>{tab.title}</span>
          {selected(tab.id) && <span className="publish-dot" />}
        </button>
      ))}
    </div>
  );
}

export function PublishInnerTabs({
  outer,
  tabs,
  activeTab,
  values,
  selected,
  onChoose,
}: {
  outer: PublishOuter;
  tabs: PublishModelTab[];
  activeTab: PublishModelTab | undefined;
  values: OptionMap;
  selected: (tab: PublishModelTab) => boolean;
  onChoose: (tab: PublishModelTab) => void;
}) {
  const physicalTabs = tabs.filter((tab) => tab.mixed !== true);
  const mixedTabs = tabs.filter((tab) => tab.mixed === true);
  const extruderTabs = tabs.filter((tab) => tab.id.startsWith("printer:") || tab.id.startsWith("process:extruder:"));
  const pageTabs = tabs.filter((tab) => !extruderTabs.includes(tab));
  const button = (tab: PublishModelTab, switchStyle = false) => (
    <button
      key={tab.id}
      type="button"
      role="tab"
      aria-selected={activeTab?.id === tab.id}
      aria-label={tab.title}
      className={
        switchStyle
          ? `publish-switch-option${activeTab?.id === tab.id ? " active" : ""}`
          : `publish-inner-tab${activeTab?.id === tab.id ? " active" : ""}`
      }
      onClick={() => onChoose(tab)}
    >
      {!switchStyle && tab.slot !== undefined && (
        <span className="publish-slot-chip" style={{ background: slotColour(values, tab.slot), color: "white" }}>
          {tab.slot + 1}
        </span>
      )}
      <span>
        {tab.title}
        {switchStyle && selected(tab) ? " •" : null}
      </span>
      {!switchStyle && selected(tab) && <span className="publish-dot" />}
    </button>
  );
  const list = (items: PublishModelTab[], label: string, className = "publish-inner-tabs") =>
    items.length > 0 ? (
      <div className={className} role="tablist" aria-label={label}>
        {items.map((tab) => button(tab))}
      </div>
    ) : null;
  const switchList = (items: PublishModelTab[], label: string) =>
    items.length > 1 ? (
      <div className="publish-variant-switch" role="tablist" aria-label={label}>
        {items.map((tab) => button(tab, true))}
      </div>
    ) : null;
  if (outer === "filament")
    return (
      <>
        {list(physicalTabs, "Filament slots")}
        {list(mixedTabs, "Mixed filaments", "publish-inner-tabs publish-mixed-tabs")}
      </>
    );
  if (outer === "process")
    return extruderTabs.length > 1 ? (
      <>
        {list(pageTabs, "Process pages")}
        {switchList(extruderTabs, "Extruder switch")}
      </>
    ) : (
      list(pageTabs.length > 0 ? tabs : extruderTabs, "Process pages")
    );
  return extruderTabs.length > 1 ? switchList(extruderTabs, "Extruder switch") : list(tabs, "Printer pages");
}
