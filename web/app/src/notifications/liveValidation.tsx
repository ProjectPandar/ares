import type { ConfigOptionDef, SlicingWarning, ValidationOutcome } from "@ares-slicer/wasm";
import { useRouter } from "@tanstack/react-router";
import { useEffect, useState } from "react";
import { bedTypeLabel, formatBedFilamentMessage } from "../state/bedFilament";
import { type LiveValidationState, LiveValidationScheduler, type LiveValidationUpdate } from "../state/liveValidation";
import { openPlateGroupingDialog } from "../state/plateGrouping";
import { openFlushingVolumesDialog } from "../state/flushingVolumes";
import { FROM_PROJECT } from "../state/projectPresets";
import { presetCatalog } from "../state/presetCatalog";
import { overrideTokens, presetEdits, profileSliceRequest } from "../state/presetSlice";
import { presetSliceBlocker } from "../state/presets";
import { slicer } from "../state/slicer";
import { type AppState, useApp } from "../state/store";
import { jumpToWarning, warningLinkText } from "../state/warningLinks";
import { filamentNames } from "../sidebar/options";
import { type NotificationInput, notifications } from "./center";

type ValidationWarningRecord = Extract<SlicingWarning, { kind: "validation" }>;
type ValidationUpdate = LiveValidationUpdate<ValidationOutcome>;
type LiveState = AppState;

const validationActive = (state: LiveState): boolean => {
  if (
    state.engine !== "ready" ||
    !state.file ||
    !state.scene ||
    state.loadingFile ||
    state.openingStlSession ||
    state.printerSelectionPending
  ) {
    return false;
  }
  if (state.scene.objects.length === 0) return false;
  const plate = state.scene.plates[state.currentPlate];
  if (!plate || plate.instances.length === 0) return false;
  if (state.presetSelection && presetSliceBlocker(state.presetSelection, state.scene)) return false;
  if (!state.presetSelection && state.file.kind !== "single" && !state.plater) return false;
  return true;
};

const validationInputs = (state: LiveState): readonly unknown[] => [
  state.file,
  state.scene,
  state.plater,
  state.currentPlate,
  state.presetSelection,
  state.processDraft,
  state.filamentDrafts,
  state.printerDraft,
  state.overrides,
  state.plateGroupingRevision,
  state.preferences.enableHighLowTempMixedPrinting,
];

const sameInputs = (left: LiveState, right: LiveState): boolean => {
  const leftInputs = validationInputs(left);
  const rightInputs = validationInputs(right);
  return (
    leftInputs.length === rightInputs.length && leftInputs.every((value, index) => Object.is(value, rightInputs[index]))
  );
};

async function validateState(state: LiveState): Promise<ValidationOutcome> {
  const file = state.file!;
  const scene = state.scene!;
  const plate = scene.plates[state.currentPlate]?.id;
  const captured = state;
  const unchanged = () => sameInputs(captured, useApp.getState());
  const allowMixTemp = state.preferences.enableHighLowTempMixedPrinting;

  if (state.presetSelection) {
    const { profiles, request } = await profileSliceRequest(scene, state.presetSelection, state.processDraft, plate);
    if (!unchanged()) return { warnings: [] };
    const catalog = await presetCatalog();
    if (!unchanged()) return { warnings: [] };
    if (state.plater) return state.plater.validateWithProfiles(catalog, profiles, request, allowMixTemp);
    return file.kind === "single"
      ? catalog.validateWithProfiles(file.bytes, file.name, profiles, request, allowMixTemp)
      : { warnings: [] };
  }
  if (file.kind === "stl-batch" || file.kind === "step") {
    const tokens = await overrideTokens(state.overrides);
    if (!unchanged()) return { warnings: [] };
    return state.plater!.validate(plate, tokens, allowMixTemp);
  }
  if (state.plater) {
    const tokens = await overrideTokens(state.overrides);
    if (!unchanged()) return { warnings: [] };
    const edits = await presetEdits(state.filamentDrafts, state.printerDraft);
    if (!unchanged()) return { warnings: [] };
    const catalog = await presetCatalog();
    if (!unchanged()) return { warnings: [] };
    return state.plater.validateWithProfiles(
      catalog,
      FROM_PROJECT,
      { plate, seed: 0, placement: "none", overrides: tokens, ...(edits.length ? { preset_edits: edits } : {}) },
      allowMixTemp,
    );
  }
  return { warnings: [] };
}

function updateFromState(state: LiveState): ValidationUpdate {
  if (!validationActive(state)) {
    return {
      active: false,
      signature: [],
      run: async () => ({ warnings: [] }),
      onResult: () => undefined,
      onClear: () => useApp.setState(({ liveValidation }) => (liveValidation ? { liveValidation: undefined } : {})),
    };
  }
  return {
    active: true,
    signature: validationInputs(state),
    run: () => validateState(state),
    onResult: (result) =>
      useApp.setState({
        liveValidation:
          result.error ||
          result.warnings.length > 0 ||
          (result.placement !== undefined && Object.keys(result.placement).length > 0)
            ? { plate: state.currentPlate, result }
            : undefined,
      }),
  };
}

function useLiveValidationRunner() {
  useEffect(() => {
    const scheduler = new LiveValidationScheduler<ValidationOutcome>({
      delayMs: 200,
      canRun: () => {
        const state = useApp.getState();
        return (
          state.engine === "ready" &&
          !state.loadingFile &&
          !state.openingStlSession &&
          !state.printerSelectionPending &&
          state.slice.status !== "slicing"
        );
      },
      isBusy: () => slicer.busy,
      subscribeIdle: (listener) => slicer.subscribeIdle(listener),
    });
    const push = () => scheduler.update(updateFromState(useApp.getState()));
    push();
    const unsubscribe = useApp.subscribe(push);
    return () => {
      unsubscribe();
      scheduler.dispose();
    };
  }, []);
}

function formattedMessage(
  message: string,
  bedFilament: ValidationWarningRecord["bedFilament"] | undefined,
  names: readonly string[],
  bedDef: ConfigOptionDef | undefined,
): string {
  if (!bedFilament) return message;
  return formatBedFilamentMessage(
    bedFilament,
    names[bedFilament.filament - 1] ?? "",
    bedTypeLabel(bedDef, bedFilament.bed),
  );
}

export function useLiveValidationNotices() {
  useLiveValidationRunner();
  const router = useRouter();
  const liveEntry = useApp((state) => state.liveValidation);
  const presetSelection = useApp((state) => state.presetSelection);
  const scene = useApp((state) => state.scene);
  const bedDef = useApp((state) => state.configDefs.get("curr_bed_type"));
  const currentPlate = useApp((state) => state.currentPlate);
  const live = liveEntry && liveEntry.plate === currentPlate ? liveEntry : undefined;
  const [dismissed, setDismissed] = useState<{ live?: LiveValidationState; keys: Set<string> }>({
    live: undefined,
    keys: new Set(),
  });

  useEffect(() => {
    const inputs: NotificationInput[] = [];
    if (live) {
      const names = presetSelection ? presetSelection.filaments : filamentNames(scene?.settings ?? null);
      const hidden = dismissed.live === live ? dismissed.keys : new Set<string>();
      const dismiss = (key: string) => setDismissed({ live, keys: new Set([...hidden, key]) });
      const linkFor = (target: ValidationWarningRecord["target"], kind: "error" | "validation") => {
        const label = target ? warningLinkText(target) : null;
        if (!target || !label) return undefined;
        return {
          label,
          onClick: () => {
            jumpToWarning(target, kind === "error");
            void router.navigate({ to: "/prepare" });
          },
        };
      };

      if (live.result.error && !hidden.has("error")) {
        const error = live.result.error;
        inputs.push({
          type: "validate-error",
          key: "error",
          level: "error",
          text: `Error:\n${formattedMessage(error.message, error.bedFilament, names, bedDef)}`,
          role: "status",
          testId: "slice-warning",
          closable: true,
          attrs: { "data-kind": "error", "data-level": "error" },
          link: linkFor(error.target, "error"),
          onClose: () => dismiss("error"),
        });
      }
      const seen = new Set<string>();
      for (const warning of live.result.warnings) {
        if (warning.kind !== "validation") continue;
        const normalized = warning.message.replace(/\s+/g, "");
        if (seen.has(normalized)) continue;
        seen.add(normalized);
        const key = `validation:${normalized}`;
        if (hidden.has(key)) continue;
        inputs.push({
          type: "validate-warning",
          key,
          level: "warning",
          text: `WARNING:\n${formattedMessage(warning.message, warning.bedFilament, names, bedDef)}`,
          role: "status",
          testId: "slice-warning",
          closable: true,
          attrs: { "data-kind": "validation", "data-level": "warning" },
          link: linkFor(warning.target, "validation"),
          onClose: () => dismiss(key),
        });
      }
      const placement = live.result.placement;
      if (placement) {
        const push = (
          key: string,
          type: string,
          level: "error" | "warning",
          text: string,
          link?: NotificationInput["link"],
        ) => {
          if (hidden.has(key)) return;
          inputs.push({
            type,
            key,
            level,
            text,
            role: "status",
            testId: "slice-warning",
            closable: true,
            attrs: { "data-kind": key, "data-level": level },
            link,
            onClose: () => dismiss(key),
          });
        };
        const publishDialogError = (error: unknown) => {
          const message = error instanceof Error ? error.message : String(error);
          notifications.publish({
            type: "dialog-error",
            level: "error",
            text: `Error:\n${message}`,
            role: "alert",
            testId: "slice-warning",
            closable: true,
            attrs: { "data-kind": "error", "data-level": "error" },
          });
        };
        const openRegroup = () => {
          void openPlateGroupingDialog(currentPlate).catch(publishDialogError);
        };
        const plate = placement.plate;
        const regroup =
          placement.regroup && (placement.leftExtruder || placement.rightExtruder || plate?.filamentPrintable)
            ? { label: "Click here to regroup", onClick: openRegroup }
            : undefined;
        if (placement.objectClashed) {
          push("object-clashed", "object-clashed", "error", `Error:\n${placement.objectClashed}`);
        }
        if (placement.leftExtruder) {
          push("left-extruder", "left-extruder", "error", `Error:\n${placement.leftExtruder}`, regroup);
        }
        if (placement.rightExtruder) {
          push("right-extruder", "right-extruder", "error", `Error:\n${placement.rightExtruder}`, regroup);
        }
        if (plate?.filamentPrintable) {
          push(
            "filament-printable",
            "filament-printable-error",
            "error",
            `Error:\n${plate.filamentPrintable}`,
            regroup,
          );
        }
        if (plate?.plaPetgMixed) {
          const region = navigator.language.toLowerCase().startsWith("zh") ? "zh" : "en";
          const url = `https://wiki.bambulab.com/${region}/filament-acc/filament/h2d-pla-and-petg-mutual-support`;
          push("pla-petg", "pla-petg-warning", "warning", `Warning:\n${plate.plaPetgMixed}`, {
            label: "Click Wiki for help.",
            onClick: () => {
              window.open(url, "_blank", "noopener,noreferrer");
            },
          });
        }
        if (plate?.mixtureFilamentIncompatible) {
          push(
            "mixture-filament-incompatible",
            "mixture-filament-incompatible-warning",
            "warning",
            `Warning:\n${plate.mixtureFilamentIncompatible}`,
          );
        }
        if (plate?.singleExtruderMixedFilament) {
          push(
            "single-extruder-mixed",
            "single-extruder-mixed-warning",
            "warning",
            `Warning:\n${plate.singleExtruderMixedFilament}`,
          );
        }
        if (plate?.flushingVolumeZero) {
          push(
            "flushing-volume-zero",
            "flushing-volume-zero-warning",
            "warning",
            `Warning:\n${plate.flushingVolumeZero}`,
            {
              label: "Flushing Volume",
              onClick: () => {
                void openFlushingVolumesDialog().catch(publishDialogError);
              },
            },
          );
        }
        if (plate?.nozzleFilamentIncompatible) {
          push(
            "nozzle-filament-incompatible",
            "nozzle-filament-incompatible-warning",
            "warning",
            `Warning:\n${plate.nozzleFilamentIncompatible}`,
          );
        }
        if (plate?.mixedFilamentBroken) {
          push("mixed-filament-broken", "mixed-filament-broken-error", "error", plate.mixedFilamentBroken);
        }
      }
    }
    notifications.syncSource("live-validation", inputs);
  }, [live, presetSelection, scene, bedDef, currentPlate, router, dismissed]);
}
