import type {
  ConfigOptionDef,
  ObjectTableRowRef,
  ObjectTableSidePanel,
  OptionMap,
  OptionValue,
  PlaterSession,
} from "@ares-slicer/wasm";
import { decodeOptions } from "../../state/typedSettings";
import type { SidePanelData } from "./SidePanel";

export interface TableRuleContext {
  panel: ObjectTableSidePanel;
  side: SidePanelData;
  values: OptionMap;
  overrides: Record<string, OptionValue>;
  kind: "object" | "part";
}

export async function loadRuleContext(
  plater: PlaterSession,
  defs: ReadonlyMap<string, ConfigOptionDef>,
  row: ObjectTableRowRef,
  category: string,
): Promise<TableRuleContext> {
  const panel = await plater.objectTableSidePanel(row, category);
  const [inheritedTyped, overridesTyped] = await Promise.all([
    decodeOptions(defs, panel.inherited as OptionMap),
    decodeOptions(defs, panel.overrides as OptionMap),
  ]);
  const values = { ...panel.inherited, ...inheritedTyped } as OptionMap;
  const overrides = { ...panel.overrides, ...overridesTyped } as Record<string, OptionValue>;
  const side: SidePanelData = {
    categories: panel.categories,
    inherited: values as Record<string, OptionValue>,
    overrides,
  };
  return {
    panel,
    side,
    values,
    overrides,
    kind: row.volume === undefined ? "object" : "part",
  };
}
