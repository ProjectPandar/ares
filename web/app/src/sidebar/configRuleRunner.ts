import type {
  ConfigRulesRequest,
  ConfigRulesResult,
  OptionMap,
  OptionValue,
  RuleDialogAnswer,
  RuleFilamentPage,
  RuleMessage,
  RulePrinterPage,
  RuleState,
} from "@ares-slicer/wasm";
import { DEFAULT_RULE_STATE } from "@ares-slicer/wasm";
import { showFieldError } from "../state/actions";
import { useApp } from "../state/store";
import {
  loadRuleFacts,
  ruleCorrections,
  saveAppConfig,
  writeProcessChanges,
  type RuleChangeWriter,
  type RuleEdit,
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
  printerPage?: RulePrinterPage;
  writer?: RuleChangeWriter;
}

interface Token {
  cancelled: boolean;
}

interface EvaluateArgs {
  call: ConfigRulesRequest["call"];
  config: OptionMap;
  optKey?: string;
  baseValues: OptionMap;
  /** An edit `writer` gets together with the corrections. */
  edit?: RuleEdit;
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

  #recordDraft(changes: RuleEdit[]) {
    const preserve = modelRule(this.#latest.kind);
    for (const { key, value, original } of changes) {
      if (value === undefined || (!preserve && JSON.stringify(value) === JSON.stringify(original)))
        this.#pendingDraft.set(key, undefined);
      else this.#pendingDraft.set(key, value);
    }
  }

  /** The core's result with its changes written, or null when the page moved on before that. */
  async #evaluate(token: Token, args: EvaluateArgs): Promise<ConfigRulesResult | null> {
    const movedOn = () => token.cancelled || this.#latest.sourceKey !== args.source;
    const draft = this.#currentDraft(args.writer);
    const current = useApp.getState();
    const latest = this.#latest;
    const facts = await loadRuleFacts(
      args.config,
      latest.kind,
      latest.filamentPage ?? "filament",
      latest.printerPage ?? "other",
      latest.variantSlot,
      current.mode,
      current.presetSelection,
      current.scene,
      current.printerPanel,
      current.plater,
    );
    if (movedOn()) return null;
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
      if (movedOn()) return null;
      const pending = outcome.messages[answers.length];
      if (!pending) break;
      const reply = await this.#ask(token, pending);
      if (movedOn()) return null;
      answers.push(reply.answer);
      checkboxes.push(reply.checkbox);
    }
    saveAppConfig(outcome.appConfigWrites);
    this.#state = outcome.state;
    sharedMixedSublayerWarned = outcome.state.mixedSublayerWarned;
    const corrections = await ruleCorrections(outcome.changes, args.baseValues);
    if (movedOn()) return null;
    if (args.writer) {
      const changes = args.edit ? [args.edit, ...corrections] : corrections;
      if (changes.length > 0) {
        await args.writer(changes);
        this.#recordDraft(changes);
      }
    } else {
      // A value typed while the rules ran stays: its own run follows.
      const now = this.#currentDraft();
      const changes = corrections.filter(({ key }) => Object.is(now[key], draft[key]));
      if (changes.length > 0) writeProcessChanges(changes);
    }
    if (!movedOn()) this.#sink.setFields(outcome.fields);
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
    const config = { ...values, ...this.#currentDraft(this.#latest.writer) };
    void this.#evaluate(token, {
      call:
        this.#latest.kind === "filament"
          ? "filament_update"
          : this.#latest.kind === "printer"
            ? "printer_update"
            : "open",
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
    const config = { ...values, ...this.#currentDraft(this.#latest.writer) };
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

  /** `values` with the page's draft and `edit`. */
  #configWith(values: OptionMap, { key, value }: RuleEdit, writer?: RuleChangeWriter): OptionMap {
    const config = { ...values, ...this.#currentDraft(writer) };
    if (!writer) return config;
    const shown = values[key];
    if (value === undefined) config[key] = shown;
    else if (modelRule(this.#latest.kind) && Array.isArray(shown) && !Array.isArray(value))
      config[key] = (shown as unknown[]).map((item, index) => (index === 0 ? value : item)) as OptionValue;
    else config[key] = value;
    return config;
  }

  /**
   * A process value is in the config before its rules run (`Tab::on_value_change`). Another writer gets the value
   * together with the corrections, or alone when the page moved on before the rules answered.
   */
  editOption(
    key: string,
    value: OptionValue | undefined,
    original?: unknown,
    writer: RuleChangeWriter | undefined = this.#latest.writer,
  ): Promise<void> {
    const { sourceKey: source, kind, values: shown } = this.#latest;
    const base = original ?? shown?.[key];
    const back = !modelRule(kind) && JSON.stringify(value) === JSON.stringify(base);
    const edit: RuleEdit = { key, value: back ? undefined : value, original: base };
    const previous = this.#currentDraft()[key];
    if (!writer) writeProcessChanges([edit]);
    const task = this.#editChain.then(async () => {
      const token: Token = { cancelled: false };
      this.#editTokens.add(token);
      try {
        const values = this.#latest.sourceKey === source ? this.#latest.values : null;
        const outcome =
          values &&
          (await this.#evaluate(token, {
            call: kind === "filament" ? "filament_change" : kind === "printer" ? "printer_toggle" : "change",
            config: this.#configWith(values, edit, writer),
            optKey: key,
            baseValues: values,
            edit,
            writer,
            source,
          }));
        if (!outcome) await writer?.([edit]);
        else if (!token.cancelled && this.#latest.sourceKey === source) this.#sink.setError(null);
      } catch (cause) {
        const current = !token.cancelled && this.#latest.sourceKey === source;
        this.#cancel(token);
        if (!writer && Object.is(this.#currentDraft()[key], edit.value))
          writeProcessChanges([{ key, value: previous, original: base }]);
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
