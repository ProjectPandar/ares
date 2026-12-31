/** The mixed slots' options by slot (PresetBundle.cpp:4527-4560); absent without a mixed slot. */
export interface MixedSlots {
  filament_is_mixed?: boolean[];
  filament_mixed_components?: string[];
  filament_mixed_sublayer_ratios?: string[];
  filament_mixed_gradient?: boolean[];
  filament_mixed_gradient_range?: string[];
  filament_mixed_gradient_curve?: string[];
  filament_mixed_gradient_per_part?: boolean[];
}

export interface FilamentSlotState extends MixedSlots {
  filaments: string[];
  flush_multiplier: number[];
  flush_volumes_vector: number[];
  flush_volumes_matrix: number[];
  filament_colour: string[];
  filament_multi_colour: string[];
  filament_colour_type: string[];
  filament_map: number[];
  filament_nozzle_map: number[];
  filament_volume_map: number[];
}

export interface AmsTrayRef {
  ams_id: string;
  slot_id: string;
}

export type AmsTrayMapping = Record<number, AmsTrayRef>;

export interface AmsTray extends AmsTrayRef {
  filament_id: string;
  tag_uid: string;
  filament_type: string;
  tray_name: string;
  filament_colour: string;
  filament_colour_type: string;
  filament_multi_colour: string[];
  filament_exist: boolean;
  filament_slot_placeholder: boolean;
  filament_is_support: boolean;
  filament_changed?: boolean;
}

export type AutoCalculateFlush = "disabled" | "color change" | "all";

export interface AmsSyncProject {
  printer: string;
  process: string;
  installed_filaments: string[];
  state: AmsSyncState;
  mode: AmsSyncMode;
  auto_calculate_flush?: AutoCalculateFlush;
}

export type AmsSyncMode =
  | { kind: "overwrite" }
  | { kind: "mapped"; mapping: AmsTrayMapping; append_unmapped: boolean }
  | { kind: "colour_only"; mapping?: AmsTrayMapping | null };

export interface AmsSyncState extends FilamentSlotState {
  support_filament: number;
  support_interface_filament: number;
}

export interface AmsSyncRequest extends AmsSyncProject {
  trays: Record<number, AmsTray>;
}

export type AmsNoticeCode =
  "incompatible_generic" | "unknown_generic" | "unknown_previous" | "incompatible_random" | "unknown_random";

export interface AmsTrayNotice {
  tray_key: number;
  code: AmsNoticeCode;
}

export interface AmsSyncResult {
  state: AmsSyncState;
  sync_count: number;
  flush_recalculation_slots: number[];
  mapping: AmsTrayMapping | null;
  notices: AmsTrayNotice[];
  same_tray_slot_groups: number[][];
  extruder_tray_keys: number[][];
  system_filaments_to_install: string[];
}

export type CatalogAmsRequest =
  | { id: number; kind: "catalogSyncAmsList"; catalogId: number; request: AmsSyncRequest }
  | { id: number; kind: "catalogSyncHubAmsList"; catalogId: number; printerJson: string; project: AmsSyncProject };
