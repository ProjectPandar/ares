import type {
  ConfigRulesRequest,
  ConfigRulesResult,
  OptionMap,
  OptionValue,
  ProjectRuleFacts,
  RuleDialogAnswer,
  RuleFacts,
  RuleFilamentPage,
  RuleMessage,
  RuleState,
} from "@ares-slicer/wasm";
import { DEFAULT_RULE_STATE } from "@ares-slicer/wasm";
import { useEffect, useMemo, useRef, useState } from "react";
import { saveConfig, storedConfig } from "../state/persistence";
import { presetCatalog } from "../state/presetCatalog";
import { slicer } from "../state/slicer";
import { invalidatedSlices, useApp, type ViewMode } from "../state/store";

let pendingEditKey: string | null = null;
// `s_mixed_sublayer_warned` is function-static upstream: shared by every settings page.
let sharedMixedSublayerWarned = false;

/** Records the field key of the edit that just changed the process values. */
export function notifyRuleEdit(key: string) {
  pendingEditKey = key;
}

export type RuleKind = "process" | "object" | "part" | "heightRange" | "printer" | "filament";

export interface PendingDialog {
  message: RuleMessage;
  answers: RuleDialogAnswer[];
  checkboxes: boolean[];
  answer: (answer: RuleDialogAnswer, checkbox: boolean) => void;
}

export interface FieldRulesState {
  fields: ConfigRulesResult["fields"];
  dialog: PendingDialog | null;
}

const MODE: Record<ViewMode, "simple" | "advanced" | "expert"> = {
  simple: "simple",
  advanced: "advanced",
  expert: "expert",
};

const EMPTY_PROJECT_FACTS: ProjectRuleFacts = {
  modelMaterials: [],
  plateFilamentIds: {},
  hasVariableLayer: false,
  filaments: [],
  mixedFilaments: [],
};

async function loadPrinterValues(
  panel: ReturnType<typeof useApp.getState>["printerPanel"],
  selection: ReturnType<typeof useApp.getState>["presetSelection"],
  scene: ReturnType<typeof useApp.getState>["scene"],
): Promise<OptionMap> {
  if (panel?.options) return panel.options;
  if (scene?.settings) return { ...scene.settings.project, ...scene.settings.printer };
  if (!selection) return {};
  const catalog = await presetCatalog();
  const values = await catalog
    .presetValues(
      "machine",
      [selection.printer],
      [
        "gcode_flavor",
        "belt_printer",
        "belt_slice_rotation",
        "belt_slice_rotation_angle",
        "machine_max_junction_deviation",
        "single_extruder_multi_material",
        "wipe_tower_type",
        "enable_belt_purge_tower",
        "purge_in_prime_tower",
        "support_wrapping_detection",
        "printer_structure",
        "min_layer_height",
        "max_layer_height",
        "extruder_max_nozzle_count",
        "auxiliary_fan",
        "support_air_filtration",
        "support_multi_bed_types",
        "pellet_modded_printer",
        "support_chamber_temp_control",
        "enable_long_retraction_when_cut",
        "nozzle_diameter",
        "retract_before_wipe",
        "retract_after_wipe",
      ],
    )
    .catch(() => []);
  return values[0] ?? {};
}

async function loadFacts(
  effective: OptionMap,
  kind: RuleKind,
  filamentPage: RuleFilamentPage,
  variantSlot: number | undefined,
  mode: ViewMode,
  selection: ReturnType<typeof useApp.getState>["presetSelection"],
  scene: ReturnType<typeof useApp.getState>["scene"],
  printerPanel: ReturnType<typeof useApp.getState>["printerPanel"],
  plater: ReturnType<typeof useApp.getState>["plater"],
): Promise<RuleFacts> {
  const printer = await loadPrinterValues(printerPanel, selection, scene);
  const project = plater ? await plater.configRuleProjectFacts(effective) : EMPTY_PROJECT_FACTS;
  const bedType = scene?.settings?.project?.curr_bed_type;
  return {
    printer,
    page: kind === "object" || kind === "part" || kind === "heightRange" ? kind : "global",
    filamentPage,
    bedType: typeof bedType === "string" ? bedType : null,
    mode: MODE[mode],
    variantIndex: variantSlot ?? -1,
    isBblPrinter: printerPanel?.bbl ?? false,
    filaments: project.filaments,
    mixedFilaments: project.mixedFilaments,
    modelMaterials: project.modelMaterials,
    hasVariableLayer: project.hasVariableLayer,
    noWarnMixedSublayerVariableLayer: storedConfig.noWarnMixedSublayerVariableLayer ?? false,
    plateFilamentIds: project.plateFilamentIds,
  };
}

export type RuleChangeWriter = (
  edits: { key: string; value: OptionValue | undefined; original: unknown }[],
) => void | Promise<void>;

function writeProcessChanges(edits: { key: string; value: OptionValue | undefined; original: unknown }[]) {
  const { presetSelection, overrides, processDraft, slice } = useApp.getState();
  const target = presetSelection ? processDraft : overrides;
  const next = { ...target };
  for (const { key, value, original } of edits) {
    if (value === undefined || JSON.stringify(value) === JSON.stringify(original)) delete next[key];
    else next[key] = value;
  }
  useApp.setState({
    ...(presetSelection ? { processDraft: next } : { overrides: next }),
    ...invalidatedSlices(slice),
  });
}

/** Decodes the core's corrections and hands them to `writer` (process preset by default). */
export function applyRuleChanges(
  changes: { key: string; value: string }[],
  values: OptionMap,
  writer: RuleChangeWriter = writeProcessChanges,
) {
  if (changes.length === 0) return Promise.resolve();
  return slicer.decodeConfigValues(changes.map(({ key, value }) => [key, value] as const)).then((decoded) =>
    writer(
      changes.map((change, index) => ({
        key: change.key,
        value: decoded[index] as OptionValue,
        original: values[change.key],
      })),
    ),
  );
}

function saveAppConfig(writes: { key: string; value: string }[]) {
  for (const write of writes) {
    if (write.key === "no_warn_mixed_sublayer_variable_layer" && write.value === "1")
      saveConfig({ noWarnMixedSublayerVariableLayer: true });
  }
}

/**
 * Evaluates the process field rules in the core after a change or on open, asks each returned
 * dialog in order and applies only the core's returned changes.
 */
export function useFieldRules(
  kind: RuleKind,
  values: OptionMap | null,
  overrides: Record<string, OptionValue> | undefined,
  variantSlot?: number,
  filamentPage?: RuleFilamentPage,
  writer?: RuleChangeWriter,
): FieldRulesState {
  const selection = useApp((state) => state.presetSelection);
  const scene = useApp((state) => state.scene);
  const printerPanel = useApp((state) => state.printerPanel);
  const plater = useApp((state) => state.plater);
  const mode = useApp((state) => state.mode);
  const configDefs = useApp((state) => state.configDefs);
  const effective = useMemo(
    () => (values ? ({ ...values, ...(overrides ?? {}) } as OptionMap) : null),
    [values, overrides],
  );
  const [fields, setFields] = useState<ConfigRulesResult["fields"]>({});
  const [dialog, setDialog] = useState<PendingDialog | null>(null);
  const requestId = useRef(0);
  const skipNext = useRef(false);
  const writerRef = useRef(writer);
  useEffect(() => {
    writerRef.current = writer;
  }, [writer]);
  const state = useRef<RuleState>({ ...DEFAULT_RULE_STATE });

  useEffect(() => {
    if (!effective || configDefs.size === 0) return;
    if (skipNext.current) {
      skipNext.current = false;
      return;
    }
    const editKey = pendingEditKey;
    pendingEditKey = null;
    const call: ConfigRulesRequest["call"] =
      kind === "filament" ? (editKey ? "filament_change" : "filament_update") : editKey ? "change" : "open";
    const optKey = editKey || undefined;
    const id = ++requestId.current;
    let stale = false;
    void (async () => {
      const facts = await loadFacts(
        effective,
        kind,
        filamentPage ?? "filament",
        variantSlot,
        mode,
        selection,
        scene,
        printerPanel,
        plater,
      );
      if (stale) return;
      const run = async (answers: RuleDialogAnswer[], checkboxes: boolean[]): Promise<void> => {
        const request: ConfigRulesRequest = {
          call,
          config: effective,
          facts,
          state: { ...state.current, mixedSublayerWarned: sharedMixedSublayerWarned },
          ...(optKey ? { optKey } : {}),
          answers,
          checkboxes,
        };
        const outcome = await slicer.evaluateConfigRules(request);
        if (stale || id !== requestId.current) return;
        const pending = outcome.messages[answers.length];
        if (pending) {
          setDialog({
            message: pending,
            answers,
            checkboxes,
            answer: (answer, checkbox) => {
              setDialog(null);
              void run([...answers, answer], [...checkboxes, checkbox]).catch(() => undefined);
            },
          });
          return;
        }
        setDialog(null);
        saveAppConfig(outcome.appConfigWrites);
        state.current = outcome.state;
        sharedMixedSublayerWarned = outcome.state.mixedSublayerWarned;
        if (outcome.changes.length > 0) {
          skipNext.current = true;
          await applyRuleChanges(outcome.changes, values ?? {}, writerRef.current);
        }
        if (!stale && id === requestId.current) setFields(outcome.fields);
      };
      await run([], []);
    })().catch(() => undefined);
    return () => {
      stale = true;
    };
  }, [
    effective,
    values,
    configDefs.size,
    kind,
    filamentPage,
    variantSlot,
    selection,
    scene,
    printerPanel,
    plater,
    mode,
  ]);

  return { fields, dialog };
}

/** One small reused dialog for the core's `DialogMessage`s (title, text, labels, DSA checkbox). */
export function ConfigRulesDialog({ dialog }: { dialog: PendingDialog | null }) {
  const ref = useRef<HTMLDialogElement>(null);
  const [checkbox, setCheckbox] = useState(false);
  const message = dialog?.message;
  useEffect(() => {
    if (!message) return;
    const element = ref.current;
    if (!element) return;
    if (!element.open) element.showModal();
  }, [message]);
  if (!dialog || !message) return null;
  const yesNo = message.buttons === "yesNo";
  const answer = (value: RuleDialogAnswer) => {
    const checked = checkbox;
    setCheckbox(false);
    dialog.answer(value, checked);
  };
  const cancel = () => answer("cancel");
  const defaultAnswer = () => answer(yesNo ? "yes" : "ok");
  return (
    <dialog
      ref={ref}
      className="dialog"
      role="dialog"
      aria-label={message.title || "Message"}
      data-testid="config-rules-dialog"
      onCancel={(event) => {
        event.preventDefault();
        cancel();
      }}
      onKeyDown={(event) => {
        if (event.key === "Enter") {
          event.preventDefault();
          defaultAnswer();
        } else if (event.key === "Escape") {
          event.preventDefault();
          cancel();
        }
      }}
    >
      {message.title && (
        <header className="dialog-header">
          <div className="dialog-heading">
            <h1>{message.title}</h1>
          </div>
        </header>
      )}
      <div className="dialog-body">
        <p className="notice" style={{ whiteSpace: "pre-wrap" }}>
          {message.text}
        </p>
        {message.dsa && (
          <label>
            <input type="checkbox" checked={checkbox} onChange={(event) => setCheckbox(event.currentTarget.checked)} />{" "}
            Don't show again
          </label>
        )}
      </div>
      <footer className="dialog-footer">
        {yesNo ? (
          <>
            <button className="button" type="button" onClick={() => answer("no")}>
              {message.noLabel ?? "No"}
            </button>
            <button className="button primary" type="button" onClick={() => answer("yes")}>
              {message.yesLabel ?? "Yes"}
            </button>
          </>
        ) : (
          <button className="button primary" type="button" onClick={() => answer("ok")}>
            {message.okLabel ?? "OK"}
          </button>
        )}
      </footer>
    </dialog>
  );
}
