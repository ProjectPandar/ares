import type { BedAssets } from "./bedAssets.js";
import type { OptionMap, PresetKind } from "./types.js";
import type { PresetInfo, PresetNameCheck } from "./presetCatalogTypes.js";
import type { PresetExportArchive, PresetExportChoices, PresetExportRequest } from "./typesPresets.js";
import type { Call } from "./presetCatalogTypes.js";

export class PresetCatalogBase {
  protected readonly call: Call;
  protected readonly catalogId: number;

  /** @internal */
  constructor(call: Call, catalogId: number) {
    this.call = call;
    this.catalogId = catalogId;
  }

  /** @internal The worker's id of this catalog. */
  get workerId(): number {
    return this.catalogId;
  }

  /**
   * The `keys` of each named preset of `kind` as loaded (`inherits` applied,
   * `PresetBundle.cpp:4885-4927`), in `names` order: the stored value of the
   * nearest preset in the chain that sets a key, else the option's default
   * text. Rejects an unknown name or key.
   */
  async presetValues(kind: PresetKind, names: string[], keys: string[]): Promise<OptionMap[]> {
    return (await this.call({
      kind: "catalogPresetValues",
      catalogId: this.catalogId,
      presetKind: kind,
      names,
      keys,
    })) as OptionMap[];
  }

  /** Selected printer's bed model, texture and BBL flags, with `edits` applied. */
  async bedAssets(name: string, edits: Record<string, string | string[]>, bedType: string): Promise<BedAssets> {
    return (await this.call({
      kind: "catalogBedAssets",
      catalogId: this.catalogId,
      name,
      edits: JSON.stringify(edits),
      bedType,
    })) as BedAssets;
  }

  /** Export Preset Bundle dialog choice lists. */
  async presetExportChoices(): Promise<PresetExportChoices> {
    return (await this.call({
      kind: "catalogPresetExportChoices",
      catalogId: this.catalogId,
    })) as PresetExportChoices;
  }

  /** Export the checked names of one dialog radio as `{fileName, bytes}` archives. */
  async exportPresetBundle(request: PresetExportRequest): Promise<PresetExportArchive[]> {
    return (await this.call({
      kind: "catalogExportPresetBundle",
      catalogId: this.catalogId,
      request: { kind: request.kind, selected: request.selected, localTime: request.localTime },
      bedFiles: Object.entries(request.bedFiles).map(([name, bytes]) => ({
        name,
        bytes: bytes as Uint8Array<ArrayBuffer>,
      })),
    })) as PresetExportArchive[];
  }

  async publishSettingIds(names: readonly string[]): Promise<string[]> {
    return (await this.call({
      kind: "catalogPublishSettingIds",
      catalogId: this.catalogId,
      names: [...names],
    })) as string[];
  }

  async presetConfig(kind: PresetKind, name: string): Promise<OptionMap> {
    return (await this.call({
      kind: "catalogPresetConfig",
      catalogId: this.catalogId,
      presetKind: kind,
      name,
    })) as OptionMap;
  }

  async presetNameTaken(kind: PresetKind, name: string): Promise<boolean> {
    return (await this.call({
      kind: "catalogPresetNameTaken",
      catalogId: this.catalogId,
      presetKind: kind,
      name,
    })) as boolean;
  }

  async presetCheckName(kind: PresetKind, name: string, selected?: string, context?: string): Promise<PresetNameCheck> {
    return (await this.call({
      kind: "catalogPresetCheckName",
      catalogId: this.catalogId,
      presetKind: kind,
      name,
      selected,
      context,
    })) as PresetNameCheck;
  }

  async presetInfo(kind: PresetKind, name: string): Promise<PresetInfo> {
    return (await this.call({
      kind: "catalogPresetInfo",
      catalogId: this.catalogId,
      presetKind: kind,
      name,
    })) as PresetInfo;
  }

  async presetDeletePrompt(kind: PresetKind, name: string): Promise<{ allowed: boolean; message: string }> {
    return (await this.call({
      kind: "catalogPresetDeletePrompt",
      catalogId: this.catalogId,
      presetKind: kind,
      name,
    })) as { allowed: boolean; message: string };
  }

  async presetDeleteReplacement(kind: PresetKind, name: string, installed: string[]): Promise<string | null> {
    return (await this.call({
      kind: "catalogPresetDeleteReplacement",
      catalogId: this.catalogId,
      presetKind: kind,
      name,
      installed: JSON.stringify(installed),
    })) as string | null;
  }

  async presetUserPresetsForPrinter(printer: string): Promise<{ kind: "process" | "filament"; name: string }[]> {
    return (await this.call({
      kind: "catalogPresetUserPresetsForPrinter",
      catalogId: this.catalogId,
      printer,
    })) as { kind: "process" | "filament"; name: string }[];
  }

  async presetTemperatureWarning(name: string, edits: Record<string, string | string[]>): Promise<string | null> {
    return (await this.call({
      kind: "catalogPresetTemperatureWarning",
      catalogId: this.catalogId,
      name,
      edits: JSON.stringify(edits),
    })) as string | null;
  }

  async presetCanDelete(kind: PresetKind, name: string): Promise<boolean> {
    return (await this.call({
      kind: "catalogPresetCanDelete",
      catalogId: this.catalogId,
      presetKind: kind,
      name,
    })) as boolean;
  }

  async deletePreset(kind: PresetKind, name: string): Promise<boolean> {
    return (await this.call({
      kind: "catalogDeletePreset",
      catalogId: this.catalogId,
      presetKind: kind,
      name,
    })) as boolean;
  }
}
