import { commitCreatedPresets } from "../state/presetBatch";
import { presetCatalog } from "../state/presetCatalog";
import { updateCompatible } from "../state/presets";

export interface AliasPrompt {
  presetName: string;
  id: string;
  sources: import("@ares-slicer/wasm").FilamentCloneSource[];
}

export interface OverwritePrompt {
  message: string;
  retry: () => Promise<void>;
}

export interface AliasInput {
  vendor: string;
  customVendor: boolean;
  customName: string;
  filamentType: string;
  serial: string;
}

export interface AliasHooks {
  setBusy: (busy: boolean) => void;
  setError: (error?: string) => void;
  setOverwritePrompt: (prompt?: OverwritePrompt) => void;
  setCreated: (created: boolean) => void;
}

export async function runAliasConfirmation(prompt: AliasPrompt, input: AliasInput, hooks: AliasHooks) {
  hooks.setBusy(true);
  try {
    const catalog = await presetCatalog();
    const plan = await catalog.filamentCreatePlan({
      vendor: input.customVendor ? input.customName : input.vendor,
      custom_vendor: input.customVendor,
      filament_type: input.filamentType,
      serial: input.serial,
      has_selection: prompt.sources.length > 0,
    });
    const result = await catalog.cloneFilamentPresets({
      sources: prompt.sources,
      name: plan.preset_name,
      filament_id: prompt.id,
      vendor: plan.vendor,
      filament_type: plan.filament_type,
      force_rewritten: false,
    });
    if (result.presets.length === 0 && result.failures.length > 0) {
      hooks.setOverwritePrompt({
        message: `Some existing presets have failed to be created, as follows:\n${result.failures.join("\n")}\nDo you want to rewrite it?`,
        retry: async () => {
          const forced = await catalog.cloneFilamentPresets({
            sources: prompt.sources,
            name: plan.preset_name,
            filament_id: prompt.id,
            vendor: plan.vendor,
            filament_type: plan.filament_type,
            force_rewritten: true,
          });
          await commitCreatedPresets(
            forced.presets.map((preset) => ({ kind: preset.kind, name: preset.name, document: preset.document })),
            true,
          );
          await updateCompatible();
          hooks.setOverwritePrompt(undefined);
          hooks.setCreated(true);
          hooks.setBusy(false);
        },
      });
    } else {
      await commitCreatedPresets(
        result.presets.map((preset) => ({ kind: preset.kind, name: preset.name, document: preset.document })),
        false,
      );
      await updateCompatible();
      hooks.setCreated(true);
    }
    hooks.setBusy(false);
  } catch (cause) {
    hooks.setError((cause as Error).message);
    hooks.setBusy(false);
  }
}

export function AliasPromptBox({
  prompt,
  busy,
  onNo,
  onYes,
}: {
  prompt: AliasPrompt;
  busy: boolean;
  onNo: () => void;
  onYes: () => void;
}) {
  return (
    <div role="alertdialog" aria-label="Existing filament name" className="field">
      <p>
        The Filament name {prompt.presetName} you created already exists.
        {"\n"}If you continue, the preset created will be displayed with its full name. Do you want to continue?
      </p>
      <button type="button" className="button" disabled={busy} onClick={onNo}>
        No
      </button>
      <button type="button" className="button primary" disabled={busy} onClick={onYes}>
        Yes
      </button>
    </div>
  );
}

export function OverwritePromptBox({
  prompt,
  busy,
  onNo,
}: {
  prompt: OverwritePrompt;
  busy: boolean;
  onNo: () => void;
}) {
  return (
    <div role="alertdialog" aria-label="Overwrite presets" className="field">
      <p style={{ whiteSpace: "pre-line" }}>{prompt.message}</p>
      <button type="button" className="button" disabled={busy} onClick={onNo}>
        No
      </button>
      <button type="button" className="button primary" disabled={busy} onClick={() => void prompt.retry()}>
        Yes
      </button>
    </div>
  );
}
