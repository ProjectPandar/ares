export type LayoutMode = "simple" | "advanced" | "expert" | "develop";

/** One `Option` of a Tab.cpp line; `index` is the vector slot (`get_option(key, idx)`). */
export interface LayoutOption {
  key: string;
  index?: number;
  /** Tab.cpp `opt.label` override of `ConfigOptionDef::label`. */
  label?: string;
  /** A row whose key has no PrintConfigDef option (local ConfigOptionDef or placeholder). */
  custom?: boolean;
  mode?: LayoutMode;
}

/** A row of a `ConfigOptionsGroup` (`OptionsGroup::append_line` / `append_separator`). */
export type LayoutRow =
  | ({ kind: "option"; full?: boolean; code?: boolean } & LayoutOption)
  | {
      kind: "line";
      label: string;
      options: LayoutOption[];
      custom?: boolean;
      mode?: LayoutMode;
      full?: boolean;
      widget?: boolean;
    }
  | { kind: "separator" }
  | ({ kind: "widget"; full?: boolean } & LayoutOption);

export interface LayoutGroup {
  title: string;
  icon?: string;
  rows: LayoutRow[];
}

export interface LayoutPage {
  title: string;
  /** Core rule page token for pages that evaluate rules; pages without one are not evaluated. */
  rulePage?: string;
  groups: LayoutGroup[];
  /** Extruder page index (0-based) for the printer window's per-extruder pages. */
  extruder?: number;
  /** Stable printer page kind for the core's value-change rules. */
  printerPage?: "basic" | "machineGcode" | "multimaterial" | "extruder" | "motionAbility" | "other";
}
