import type {
  ConfigRulesRequest,
  ConfigRulesResult,
  OptionMap,
  OptionValue,
  RuleDialogAnswer,
  RuleFilamentPage,
  RuleMessage,
  RuleState,
} from "@ares-slicer/wasm";
import { DEFAULT_RULE_STATE } from "@ares-slicer/wasm";
import { useEffect, useRef, useState } from "react";
import { showFieldError } from "../state/actions";
import { slicer } from "../state/slicer";
import { useApp } from "../state/store";
import {
  applyRuleChanges,
  loadRuleFacts,
  saveAppConfig,
  writeProcessChanges,
  type RuleChangeWriter,
  type RuleKind,
} from "./configRuleFacts";

export type { RuleChangeWriter, RuleKind } from "./configRuleFacts";
export { applyRuleChanges } from "./configRuleFacts";

// `s_mixed_sublayer_warned` is function-static upstream: shared by every settings page.
let sharedMixedSublayerWarned = false;

export interface PendingDialog {
  message: RuleMessage;
  answer: (answer: RuleDialogAnswer, checkbox: boolean) => void;
}

export interface FieldRulesState {
  fields: ConfigRulesResult["fields"];
  dialog: PendingDialog | null;
  error: string | null;
  /** Evaluates an edit directly (`Tab::on_value_change`), writing the value and corrections once. */
  editOption: (
    key: string,
    value: OptionValue | undefined,
    original?: unknown,
    writer?: RuleChangeWriter,
  ) => Promise<void>;
}

const fileIds = new WeakMap<object, number>();
let nextFileId = 1;
function fileIdentity(file: object | null): number {
  if (!file) return 0;
  let id = fileIds.get(file);
  if (id === undefined) {
    id = nextFileId++;
    fileIds.set(file, id);
  }
  return id;
}

interface EvaluateArgs {
  call: ConfigRulesRequest["call"];
  config: OptionMap;
  optKey?: string;
  baseValues: OptionMap;
  edit?: { key: string; value: OptionValue | undefined; original: unknown };
  writer?: RuleChangeWriter;
}

export function useFieldRules(
  kind: RuleKind,
  values: OptionMap | null,
  overrides: Record<string, OptionValue> | undefined,
  variantSlot?: number,
  filamentPage?: RuleFilamentPage,
  writer?: RuleChangeWriter,
): FieldRulesState {
  const selection = useApp((state) => state.presetSelection);
  const file = useApp((state) => state.file);
  const [fields, setFields] = useState<ConfigRulesResult["fields"]>({});
  const [dialog, setDialog] = useState<PendingDialog | null>(null);
  const [error, setError] = useState<string | null>(null);
  const stateRef = useRef<RuleState>({ ...DEFAULT_RULE_STATE });
  const dialogResolve = useRef<((reply: { answer: RuleDialogAnswer; checkbox: boolean }) => void) | null>(null);
  const active = useRef(0);

  const ask = (message: RuleMessage) =>
    new Promise<{ answer: RuleDialogAnswer; checkbox: boolean }>((resolve) => {
      dialogResolve.current = resolve;
      setDialog({
        message,
        answer: (answer, checkbox) => {
          dialogResolve.current = null;
          setDialog(null);
          resolve({ answer, checkbox });
        },
      });
    });

  const evaluate = async (args: EvaluateArgs) => {
    const current = useApp.getState();
    const facts = await loadRuleFacts(
      args.config,
      kind,
      filamentPage ?? "filament",
      variantSlot,
      current.mode,
      current.presetSelection,
      current.scene,
      current.printerPanel,
      current.plater,
    );
    const answers: RuleDialogAnswer[] = [];
    const checkboxes: boolean[] = [];
    let outcome: ConfigRulesResult;
    for (;;) {
      outcome = await slicer.evaluateConfigRules({
        call: args.call,
        config: args.config,
        facts,
        state: { ...stateRef.current, mixedSublayerWarned: sharedMixedSublayerWarned },
        ...(args.optKey ? { optKey: args.optKey } : {}),
        answers,
        checkboxes,
      });
      const pending = outcome.messages[answers.length];
      if (!pending) break;
      const reply = await ask(pending);
      answers.push(reply.answer);
      checkboxes.push(reply.checkbox);
    }
    saveAppConfig(outcome.appConfigWrites);
    stateRef.current = outcome.state;
    sharedMixedSublayerWarned = outcome.state.mixedSublayerWarned;
    const targetWriter = args.writer ?? writer ?? writeProcessChanges;
    if (args.edit) {
      const editValue =
        args.edit.value === undefined || JSON.stringify(args.edit.value) === JSON.stringify(args.edit.original)
          ? undefined
          : args.edit.value;
      const edit = { key: args.edit.key, value: editValue, original: args.edit.original };
      if (outcome.changes.length === 0) await targetWriter([edit]);
      else await applyRuleChanges(outcome.changes, args.baseValues, (changes) => targetWriter([edit, ...changes]));
    } else {
      await applyRuleChanges(outcome.changes, args.baseValues, targetWriter);
    }
    setFields(outcome.fields);
  };

  const editOption: FieldRulesState["editOption"] = async (key, value, original, editWriter) => {
    if (!values) return;
    const merged = { ...values, ...(overrides ?? {}) };
    const resolvedOriginal = original ?? values[key];
    if (value === undefined || JSON.stringify(value) === JSON.stringify(resolvedOriginal)) delete merged[key];
    else merged[key] = value;
    active.current++;
    try {
      await evaluate({
        call: kind === "filament" ? "filament_change" : "change",
        config: merged,
        optKey: key,
        baseValues: values,
        edit: { key, value, original: resolvedOriginal },
        writer: editWriter,
      });
      showFieldError(null);
      setError(null);
    } catch (cause) {
      const message = cause instanceof Error ? cause.message : String(cause);
      dialogResolve.current = null;
      setDialog(null);
      showFieldError({ key, message });
    } finally {
      active.current--;
    }
  };

  const openKey = `${kind}:${filamentPage ?? ""}:${selection?.printer ?? ""}:${selection?.process ?? ""}:${
    selection?.filaments.join("\u0000") ?? ""
  }:${fileIdentity(file)}:${values ? "loaded" : "empty"}`;

  useEffect(() => {
    if (!values || active.current > 0) return;
    let stale = false;
    active.current++;
    const merged = { ...values, ...(overrides ?? {}) };
    void evaluate({
      call: kind === "filament" ? "filament_update" : "open",
      config: merged,
      baseValues: values,
      writer,
    })
      .then(() => {
        if (!stale) setError(null);
      })
      .catch((cause: unknown) => {
        if (stale) return;
        dialogResolve.current = null;
        setDialog(null);
        setError(cause instanceof Error ? cause.message : String(cause));
      })
      .finally(() => {
        active.current--;
      });
    return () => {
      stale = true;
    };
    // The open call runs only when the page's loaded source changes (project, preset, page, filaments).
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [openKey]);

  return { fields, dialog, error, editOption };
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
