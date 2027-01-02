/** Request and outcome of the OrcaSlicer 2.5.5 process field rules (`ConfigManipulation`). */
export type RulePage = "global" | "plate" | "object" | "part" | "heightRange";
export type RulePrinterPage =
  | "basic"
  | "basic_information"
  | "machineGcode"
  | "machine_gcode"
  | "multimaterial"
  | "extruder"
  | "motionAbility"
  | "motion_ability"
  | "other";
export type RuleFilamentPage = "cooling" | "filament" | "setting_overrides" | "multimaterial";
export type RuleMode = "simple" | "advanced" | "expert" | "develop";
export type RuleDialogAnswer = "ok" | "yes" | "no" | "cancel";

export interface RuleFilamentFacts {
  filamentType?: string;
  filamentSoluble?: boolean;
  filamentIsSupport?: boolean;
}

export interface RuleFilamentSlotFacts extends RuleFilamentFacts {
  isMixed?: boolean;
}

export interface RuleFacts {
  /** The printer option map as presets/projects store it; the core reads its keys. */
  printer: Record<string, unknown>;
  page?: RulePage;
  filamentPage?: RuleFilamentPage;
  printerPage?: RulePrinterPage;
  bedType?: string | null;
  mode?: RuleMode;
  variantIndex?: number;
  isBblPrinter?: boolean;
  filaments?: RuleFilamentFacts[];
  mixedFilaments?: boolean[];
  modelMaterials?: string[];
  hasVariableLayer?: boolean;
  noWarnMixedSublayerVariableLayer?: boolean;
  plateFilamentIds?: Record<string, number>;
}

export interface RuleState {
  supportMaterialOverhangsQueried: boolean;
  mixedSublayerWarned: boolean;
  lastSparseInfillRotateTemplateValue: string;
  wasBeltPrinter?: boolean;
  beltSyncedTiltX?: number;
  beltSyncedTiltY?: number;
}

export const DEFAULT_RULE_STATE: RuleState = {
  supportMaterialOverhangsQueried: false,
  mixedSublayerWarned: false,
  lastSparseInfillRotateTemplateValue: "",
  wasBeltPrinter: false,
  beltSyncedTiltX: 0,
  beltSyncedTiltY: 0,
};

export interface ConfigRulesRequest {
  call:
    | "fields"
    | "open"
    | "change"
    | "filament_toggle"
    | "filament_update"
    | "filament_change"
    | "printer_toggle"
    | "printer_change"
    | "printer_update"
    | "printer_extruder_count";
  /** Effective process values: serialized tokens or typed values as `OptionMap` holds them. */
  config: Record<string, unknown>;
  facts: RuleFacts;
  state?: RuleState;
  optKey?: string;
  answers?: RuleDialogAnswer[];
  checkboxes?: boolean[];
  printerPage?: string;
  autoCalculateFlush?: boolean;
  activeExtruder?: number;
  presetLoaded?: boolean;
  extruderCount?: number;
}

export interface RuleSceneFacts {
  usedFilaments: number[];
  hasVariableLayer: boolean;
  filaments: RuleFilamentFacts[];
  mixedFilaments: boolean[];
}

export interface ProjectRuleFacts {
  modelMaterials: string[];
  plateFilamentIds: Record<string, number>;
  hasVariableLayer: boolean;
  filaments: RuleFilamentFacts[];
  mixedFilaments: boolean[];
}

export interface RuleFieldState {
  enabled?: boolean;
  visible?: boolean;
  label?: string;
  reason?: string;
  values?: string[];
}

export interface RuleCall {
  key: string;
  kind: "field" | "line" | "label" | "override";
  enabled: boolean | null;
  checked?: boolean;
  index: number;
  reason: string;
  label: string;
  values?: string[];
  page?: string;
}

export interface RuleChange {
  key: string;
  value: string;
}

export interface RuleChoice {
  answer: RuleDialogAnswer;
  changes: RuleChange[];
}

export interface RuleMessage {
  text: string;
  title: string;
  buttons: "ok" | "yesNo";
  okLabel: string | null;
  yesLabel: string | null;
  noLabel: string | null;
  dsa: boolean;
  answer: RuleDialogAnswer;
  checkbox: boolean;
  changes: RuleChange[];
  choices: RuleChoice[];
}

export interface ConfigRulesResult {
  changes: RuleChange[];
  calls: RuleCall[];
  fields: Record<string, RuleFieldState>;
  messages: RuleMessage[];
  appConfigWrites: { key: string; value: string }[];
  result: { kind: "layerHeight"; adjusted: boolean } | { kind: "spiralAnswer"; answer: RuleDialogAnswer } | null;
  state: RuleState;
}
