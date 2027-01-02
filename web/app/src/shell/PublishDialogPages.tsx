import type { GradientPreview, OptionMap } from "@ares-slicer/wasm";
import type { CSSProperties } from "react";
import type { PublishModelGroup, PublishModelRow, PublishModelTab } from "../sidebar/publishModel";
import type { MaterialState } from "../state/publishDialogEntries";
import { OrcaIcon } from "./icons";
import { PublishMixedVisual } from "./PublishDialogMixed";
import "./publishDialogRows.css";

export interface PublishDialogPagesProps {
  tab: PublishModelTab | null;
  groups: PublishModelGroup[];
  material: MaterialState | null;
  values: OptionMap;
  gradientPreviews: Record<number, GradientPreview>;
  info: string | null;
  rowChecked: (tab: PublishModelTab, row: PublishModelRow) => boolean;
  onToggleRow: (tab: PublishModelTab, row: PublishModelRow) => void;
  onEnable: (tab: PublishModelTab, value: boolean) => void;
  onFull: (tab: PublishModelTab, value: boolean) => void;
  slotStyle: (slot: number, colour?: string) => CSSProperties;
}

/** The active inner page: material header, optgroups, rows and the no-match or mixed sentence. */
export function PublishDialogPages(props: PublishDialogPagesProps) {
  const {
    tab,
    groups,
    material,
    values,
    gradientPreviews,
    info,
    rowChecked,
    onToggleRow,
    onEnable,
    onFull,
    slotStyle,
  } = props;
  if (!tab) return <div className="publish-content" />;
  const showMaterial = tab.section === "filament" && material !== null && tab.slot !== undefined;
  return (
    <div className="publish-content">
      {showMaterial && (
        <div className="publish-material">
          <div className="publish-material-header">
            <span className="publish-slot-chip" style={slotStyle(tab.slot!)}>
              {tab.slot! + 1}
            </span>
            <span className="publish-material-title">{tab.title}</span>
            <label className="publish-check">
              <input
                type="checkbox"
                checked={material.enable}
                onChange={(event) => onEnable(tab, event.target.checked)}
              />
              <span>Enable</span>
            </label>
          </div>
          {material.enable && !tab.mixed && (
            <label className="publish-check publish-full">
              <input type="checkbox" checked={material.full} onChange={(event) => onFull(tab, event.target.checked)} />
              <span>Full Publish</span>
            </label>
          )}
        </div>
      )}
      {tab.mixed && tab.slot !== undefined && (
        <PublishMixedVisual values={values} slot={tab.slot} preview={gradientPreviews[tab.slot]} />
      )}
      {(!showMaterial || material?.enable) &&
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
              const ticked = rowChecked(tab, row);
              const disabled = tab.section === "filament" && material?.full === true;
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
                      onChange={() => onToggleRow(tab, row)}
                    />
                    <span className="publish-row-label">{row.label}:</span>
                  </label>
                  <span className="publish-row-tail">
                    {row.kind === "color" && row.value && (
                      <span className="publish-colour-chip" style={slotStyle(tab.slot ?? 0, row.value)}>
                        {(tab.slot ?? 0) + 1}
                      </span>
                    )}
                    <span className="publish-row-value">{row.value}</span>
                    {row.unit && <span className="publish-row-unit">{row.unit}</span>}
                  </span>
                </div>
              );
            })}
          </section>
        ))}
      {info && <p className="publish-info">{info}</p>}
    </div>
  );
}
