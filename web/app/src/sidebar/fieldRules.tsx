import type {
  ConfigRulesResult,
  OptionMap,
  OptionValue,
  RuleDialogAnswer,
  RuleFilamentPage,
  RulePrinterPage,
} from "@ares-slicer/wasm";
import { useEffect, useRef, useState } from "react";
import { useApp } from "../state/store";
import type { RuleChangeWriter, RuleKind } from "./configRuleFacts";
import { RuleRunner, type PendingDialog, type RunnerLatest } from "./configRuleRunner";

export type { RuleChangeWriter, RuleKind } from "./configRuleFacts";
export type { PendingDialog } from "./configRuleRunner";

export interface FieldRulesState {
  fields: ConfigRulesResult["fields"];
  dialog: PendingDialog | null;
  error: string | null;
  /** Writes an edit with the core's corrections (`Tab::on_value_change`). */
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

export function useFieldRules(
  kind: RuleKind,
  values: OptionMap | null,
  overrides: Record<string, OptionValue> | undefined,
  variantSlot?: number,
  filamentPage?: RuleFilamentPage,
  writer?: RuleChangeWriter,
  printerPage?: RulePrinterPage,
  activeExtruder?: number,
  autoCalculateFlush?: boolean,
): FieldRulesState {
  const selection = useApp((state) => state.presetSelection);
  const file = useApp((state) => state.file);
  const [fields, setFields] = useState<ConfigRulesResult["fields"]>({});
  const [dialog, setDialog] = useState<PendingDialog | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [runner] = useState(
    () =>
      new RuleRunner({
        setFields,
        setDialog,
        setError,
      }),
  );
  const latestRef = useRef<RunnerLatest>({ sourceKey: "", kind, values });

  const openKey = `${kind}:${filamentPage ?? ""}:${selection?.printer ?? ""}:${selection?.process ?? ""}:${
    selection?.filaments.join("\u0000") ?? ""
  }:${fileIdentity(file)}:${variantSlot ?? ""}:${printerPage ?? ""}:${activeExtruder ?? ""}:${values ? "loaded" : "empty"}`;

  useEffect(() => {
    latestRef.current = {
      sourceKey: openKey,
      kind,
      values,
      overrides,
      variantSlot,
      filamentPage,
      writer,
      printerPage,
      activeExtruder,
      autoCalculateFlush,
    };
    runner.setLatest(latestRef.current);
  }, [
    runner,
    openKey,
    kind,
    values,
    overrides,
    variantSlot,
    filamentPage,
    writer,
    printerPage,
    activeExtruder,
    autoCalculateFlush,
  ]);

  useEffect(() => {
    runner.open(openKey);
    return () => runner.cancelAll();
  }, [runner, openKey]);

  return {
    fields,
    dialog,
    error,
    editOption: (key, value, original, editWriter) => runner.editOption(key, value, original, editWriter),
  };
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
    element.querySelector<HTMLButtonElement>("button.primary")?.focus();
  }, [message]);
  if (!dialog || !message) return null;
  const yesNo = message.buttons === "yesNo";
  const answer = (value: RuleDialogAnswer) => {
    const checked = checkbox;
    setCheckbox(false);
    dialog.answer(value, checked);
  };
  const cancel = () => answer("cancel");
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
            <button className="button primary" type="button" autoFocus onClick={() => answer("yes")}>
              {message.yesLabel ?? "Yes"}
            </button>
          </>
        ) : (
          <button className="button primary" type="button" autoFocus onClick={() => answer("ok")}>
            {message.okLabel ?? "OK"}
          </button>
        )}
      </footer>
    </dialog>
  );
}
