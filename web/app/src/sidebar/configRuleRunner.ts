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
import { showFieldError } from "../state/actions";
import { useApp } from "../state/store";
import {
  applyRuleChanges,
  loadRuleFacts,
  saveAppConfig,
  writeProcessChanges,
  type RuleChangeWriter,
  type RuleKind,
} from "./configRuleFacts";
import { evaluateRulesInWorker } from "./configRulesWorkerClient";

export interface PendingDialog {
  message: RuleMessage;
  answer: (answer: RuleDialogAnswer, checkbox: boolean) => void;
}

export interface RuleRunnerSink {
  setFields: (fields: ConfigRulesResult["fields"]) => void;
  setDialog: (dialog: PendingDialog | null) => void;
  setError: (error: string | null) => void;
}

export interface RunnerLatest {
  sourceKey: string;
  kind: RuleKind;
  values: OptionMap | null;
  overrides?: Record<string, OptionValue>;
  variantSlot?: number;
  filamentPage?: RuleFilamentPage;
  writer?: RuleChangeWriter;
}

interface Token {
  cancelled: boolean;
}

interface EditArgs {
  key: string;
  value: OptionValue | undefined;
  original: unknown;
}

interface EvaluateArgs {
  call: ConfigRulesRequest["call"];
  config: OptionMap;
  optKey?: string;
  baseValues: OptionMap;
  edit?: EditArgs;
  writer?: RuleChangeWriter;
  source: string;
}

// `s_mixed_sublayer_warned` is function-static upstream: shared by every settings page.
let sharedMixedSublayerWarned = false;

const modelRule = (kind: RuleKind) => kind === "object" || kind === "part" || kind === "heightRange";

export class RuleRunner {
  #latest: RunnerLatest = { sourceKey: "", kind: "process", values: null };
  #lastOverrides: Record<string, OptionValue> | undefined;
  #state: RuleState = { ...DEFAULT_RULE_STATE };
  #openToken: Token | null = null;
  #editTokens = new Set<Token>();
  #dialogOwner: { token: Token; resolve: (reply: { answer: RuleDialogAnswer; checkbox: boolean }) => void } | null =
    null;
  #editChain: Promise<void> = Promise.resolve();
  #pendingDraft = new Map<string, OptionValue | undefined>();
  #sink: RuleRunnerSink;

  constructor(sink: RuleRunnerSink) {
    this.#sink = sink;
  }

  setLatest(latest: RunnerLatest) {
    if (this.#lastOverrides !== latest.overrides) this.#pendingDraft.clear();
    this.#lastOverrides = latest.overrides;
    this.#latest = latest;
  }

  cancelAll() {
    this.#cancel(this.#openToken);
    this.#openToken = null;
    for (const token of [...this.#editTokens]) this.#cancel(token);
  }

  #cancel(token: Token | null) {
    if (!token || token.cancelled) return;
    token.cancelled = true;
    this.#editTokens.delete(token);
    if (this.#dialogOwner?.token === token) {
      const owner = this.#dialogOwner;
      this.#dialogOwner = null;
      this.#sink.setDialog(null);
      owner.resolve({ answer: "cancel", checkbox: false });
    }
  }

  #ask(token: Token, message: RuleMessage) {
    if (token.cancelled) return Promise.resolve({ answer: "cancel" as const, checkbox: false });
    return new Promise<{ answer: RuleDialogAnswer; checkbox: boolean }>((resolve) => {
      const owner = {
        token,
        resolve: (reply: { answer: RuleDialogAnswer; checkbox: boolean }) => {
          if (this.#dialogOwner === owner) {
            this.#dialogOwner = null;
            this.#sink.setDialog(null);
          }
          resolve(reply);
        },
      };
      this.#dialogOwner = owner;
      this.#sink.setDialog({
        message,
        answer: (answer, checkbox) => {
          if (this.#dialogOwner === owner) owner.resolve({ answer, checkbox });
        },
      });
    });
  }

  #currentDraft(writer?: RuleChangeWriter): Record<string, OptionValue> {
    const custom = Boolean(writer ?? this.#latest.writer);
    if (!custom) {
      const store = useApp.getState();
      return store.presetSelection ? store.processDraft : store.overrides;
    }
    const draft = { ...(this.#latest.overrides ?? {}) } as Record<string, OptionValue | undefined>;
    for (const [key, value] of this.#pendingDraft) {
      if (value === undefined) delete draft[key];
      else draft[key] = value;
    }
    return draft as Record<string, OptionValue>;
  }

  #recordDraft(changes: { key: string; value: OptionValue | undefined; original: unknown }[]) {
    const preserve = modelRule(this.#latest.kind);
    for (const { key, value, original } of changes) {
      if (value === undefined || (!preserve && JSON.stringify(value) === JSON.stringify(original)))
        this.#pendingDraft.set(key, undefined);
      else this.#pendingDraft.set(key, value);
    }
  }

  async #evaluate(token: Token, args: EvaluateArgs): Promise<ConfigRulesResult | null> {
    const current = useApp.getState();
    const latest = this.#latest;
    const facts = await loadRuleFacts(
      args.config,
      latest.kind,
      latest.filamentPage ?? "filament",
      latest.variantSlot,
      current.mode,
      current.presetSelection,
      current.scene,
      current.printerPanel,
      current.plater,
    );
    if (token.cancelled || this.#latest.sourceKey !== args.source) return null;
    const answers: RuleDialogAnswer[] = [];
    const checkboxes: boolean[] = [];
    let outcome: ConfigRulesResult;
    for (;;) {
      outcome = await evaluateRulesInWorker({
        call: args.call,
        config: args.config,
        facts,
        state: { ...this.#state, mixedSublayerWarned: sharedMixedSublayerWarned },
        ...(args.optKey ? { optKey: args.optKey } : {}),
        answers,
        checkboxes,
      });
      if (token.cancelled || this.#latest.sourceKey !== args.source) return null;
      const pending = outcome.messages[answers.length];
      if (!pending) break;
      const reply = await this.#ask(token, pending);
      if (token.cancelled || this.#latest.sourceKey !== args.source) return null;
      answers.push(reply.answer);
      checkboxes.push(reply.checkbox);
    }
    saveAppConfig(outcome.appConfigWrites);
    this.#state = outcome.state;
    sharedMixedSublayerWarned = outcome.state.mixedSublayerWarned;
    if (token.cancelled || this.#latest.sourceKey !== args.source) return null;
    const targetWriter = args.writer ?? latest.writer ?? writeProcessChanges;
    const applyEdits = async (changes: { key: string; value: OptionValue | undefined; original: unknown }[]) => {
      if (token.cancelled || this.#latest.sourceKey !== args.source) return;
      await targetWriter(changes);
      this.#recordDraft(changes);
    };
    if (args.edit) {
      const editValue =
        args.edit.value === undefined ||
        (!modelRule(latest.kind) && JSON.stringify(args.edit.value) === JSON.stringify(args.edit.original))
          ? undefined
          : args.edit.value;
      const edit = { key: args.edit.key, value: editValue, original: args.edit.original };
      if (outcome.changes.length === 0) await applyEdits([edit]);
      else await applyRuleChanges(outcome.changes, args.baseValues, (changes) => applyEdits([edit, ...changes]));
    } else {
      await applyRuleChanges(outcome.changes, args.baseValues, applyEdits);
    }
    if (token.cancelled || this.#latest.sourceKey !== args.source) return null;
    this.#sink.setFields(outcome.fields);
    return outcome;
  }

  open(sourceKey: string) {
    this.cancelAll();
    this.#latest = { ...this.#latest, sourceKey };
    this.#pendingDraft.clear();
    const token: Token = { cancelled: false };
    this.#openToken = token;
    const values = this.#latest.values;
    if (!values) return;
    const config = { ...values, ...this.#currentDraft() };
    void this.#evaluate(token, {
      call: this.#latest.kind === "filament" ? "filament_update" : "open",
      config,
      baseValues: values,
      writer: this.#latest.writer,
      source: sourceKey,
    })
      .then((outcome) => {
        if (outcome && !token.cancelled) this.#sink.setError(null);
      })
      .catch((cause: unknown) => {
        if (token.cancelled || this.#latest.sourceKey !== sourceKey) return;
        const message = cause instanceof Error ? cause.message : String(cause);
        this.#cancel(token);
        this.#sink.setError(message);
      });
  }

  /** Field states only (`toggle_print_fff_options`), without opening dialogs or applying changes. */
  openFields(sourceKey: string) {
    this.cancelAll();
    this.#latest = { ...this.#latest, sourceKey };
    this.#pendingDraft.clear();
    const token: Token = { cancelled: false };
    this.#openToken = token;
    const values = this.#latest.values;
    if (!values) return;
    const config = { ...values, ...this.#currentDraft() };
    void this.#evaluate(token, {
      call: "fields",
      config,
      baseValues: values,
      writer: this.#latest.writer,
      source: sourceKey,
    })
      .then((outcome) => {
        if (outcome && !token.cancelled) this.#sink.setError(null);
      })
      .catch((cause: unknown) => {
        if (token.cancelled || this.#latest.sourceKey !== sourceKey) return;
        const message = cause instanceof Error ? cause.message : String(cause);
        this.#cancel(token);
        this.#sink.setError(message);
      });
  }

  editOption(
    key: string,
    value: OptionValue | undefined,
    original?: unknown,
    writer?: RuleChangeWriter,
  ): Promise<void> {
    const source = this.#latest.sourceKey;
    const task = this.#editChain.then(async () => {
      if (this.#latest.sourceKey !== source) return;
      const values = this.#latest.values;
      if (!values) return;
      const token: Token = { cancelled: false };
      this.#editTokens.add(token);
      try {
        const resolvedOriginal = original ?? values[key];
        const merged = { ...values, ...this.#currentDraft(writer) };
        if (
          value === undefined ||
          (!modelRule(this.#latest.kind) && JSON.stringify(value) === JSON.stringify(resolvedOriginal))
        )
          delete merged[key];
        else if (modelRule(this.#latest.kind) && Array.isArray(values[key]) && !Array.isArray(value))
          merged[key] = (values[key] as unknown[]).map((item, index) => (index === 0 ? value : item)) as OptionValue;
        else merged[key] = value;
        const outcome = await this.#evaluate(token, {
          call: this.#latest.kind === "filament" ? "filament_change" : "change",
          config: merged,
          optKey: key,
          baseValues: values,
          edit: { key, value, original: resolvedOriginal },
          writer,
          source,
        });
        if (!outcome || token.cancelled || this.#latest.sourceKey !== source) return;
        showFieldError(null);
        this.#sink.setError(null);
      } catch (cause) {
        const current = !token.cancelled && this.#latest.sourceKey === source;
        this.#cancel(token);
        if (!current) return;
        const message = cause instanceof Error ? cause.message : String(cause);
        showFieldError({ key, message });
      } finally {
        this.#editTokens.delete(token);
      }
    });
    this.#editChain = task.then(
      () => undefined,
      () => undefined,
    );
    return task;
  }
}
