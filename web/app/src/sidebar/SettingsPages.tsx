import type { ConfigOptionDef, OptionMap, OptionValue } from "@ares-slicer/wasm";
import { type ReactNode, useEffect, useMemo, useRef, useState } from "react";
import { OrcaIcon } from "../shell/icons";
import { useApp, type ViewMode } from "../state/store";
import { filamentOptionEditable, filamentOptionVisible, isFilamentSelectorKey } from "./dynamicFilamentList";
import type { LayoutGroup, LayoutPage, LayoutRow } from "./layoutTypes";
import { lineVisible, pageVisible } from "./modes";
import { CompatiblePresets } from "./CompatiblePresets";
import { OptionControl, OptionField } from "./OptionField";
import {
  ConfigRulesDialog,
  type FieldRulesState,
  type RuleChangeWriter,
  type RuleKind,
  useFieldRules,
} from "./fieldRules";
import { clearOptionJump, optionFocusKey, optionPage } from "../state/warningLinks";
import { ExtruderCountRow } from "./ExtruderCountField";

interface RowContext {
  values: OptionMap;
  overrides?: Record<string, OptionValue>;
  /** Vector slot shown for options without a fixed `get_option` index (filament slot). */
  slot?: number;
  /** The extruder switch's slot for options with an index (Tab::switch_excluder, Tab.cpp:9340–9344). */
  variantSlot?: number;
  /** The keys this tab offers (`TabPrintModel::has_key`, Tab.cpp:3967-3970). */
  keys?: ReadonlySet<string>;
  /** Writes one edited option for a settings dialog with its own draft. */
  onWrite?: (key: string, value: OptionValue | undefined) => void;
  /** Applies a core rule edit to this tab's target; used once per user edit, with a snapshot. */
  ruleEditWriter?: (key: string) => RuleChangeWriter;
  /** The object tab keeps Enable support's legacy checkbox name and Reset button. */
  supportReset?: boolean;
  /** Opens the printer bed shape dialog for the `printable_area` widget row. */
  onOpenBedShape?: () => void;
  /** The active printer name for the dependency dialog's printer technology filter. */
  printer?: string;
}

/**
 * The slot an option with `index` binds and the props of its control. An edit of a bound vector slot stores
 * the whole vector with that slot replaced; the slot is modified when it differs from the original.
 */
function bound(context: RowContext, def: ConfigOptionDef, index: number | undefined, modelTarget: boolean) {
  const at = index === undefined ? undefined : (context.variantSlot ?? index);
  const values = context.values[def.key];
  const edited = context.overrides?.[def.key];
  const scalarVector =
    at === undefined && Array.isArray(values) && !["point", "points", "points_groups", "strings"].includes(def.type);
  const original = slotValue(context, def, scalarVector ? 0 : at);
  if (at === undefined || !Array.isArray(values)) {
    if (!scalarVector) return { index: at, original, edited };
    return { index: at, original, edited: Array.isArray(edited) ? edited[0] : edited };
  }
  if (modelTarget) {
    const targetVector = Array.isArray(edited) ? edited : undefined;
    const slot = targetVector?.[at];
    const marked = slot !== undefined && slot !== null;
    const target = Array.from({ length: values.length }, (_, slotIndex) => targetVector?.[slotIndex] ?? null);
    return {
      index: at,
      original,
      edited: marked ? slot : undefined,
      vector: { at, values: target, original: values, model: true },
    };
  }
  const element = Array.isArray(edited) ? edited[at] : undefined;
  return {
    index: at,
    original,
    edited: element === undefined || JSON.stringify(element) === JSON.stringify(original) ? undefined : element,
    vector: {
      at,
      values: Array.isArray(edited) ? edited : values,
      original: values,
    },
  };
}

/** A page holding an option with an index shows the extruder switch (Tab.cpp:9264–9277). */
const switched = (page: LayoutPage) =>
  page.groups.some((group) =>
    group.rows.some((row) =>
      row.kind === "line"
        ? row.options.some((option) => option.index !== undefined)
        : row.kind !== "separator" && row.index !== undefined,
    ),
  );

/**
 * Value of `key` at the slot a Tab.cpp `Option` binds (`get_option(key, idx)`): its index, the
 * filament slot, else element 0 (`get_config_value` idx, OptionsGroup.cpp:941-943). A point is one
 * value; strings and `bed_exclude_area` points without a slot show every element.
 */
function slotValue({ values, slot }: RowContext, def: ConfigOptionDef, index?: number) {
  const value = values[def.key];
  if (!Array.isArray(value) || def.type === "point" || def.type === "points_groups") return value;
  const at = index ?? slot ?? (def.type === "strings" || def.type === "points" ? undefined : 0);
  // ConfigOptionVector::get_at falls back to values.front() past the end (Config.hpp:676-679).
  return at === undefined ? value : at < value.length ? value[at] : value[0];
}

function optionLocked(def: ConfigOptionDef, values: Record<string, unknown>): boolean {
  return isFilamentSelectorKey(def.key) && !filamentOptionEditable(def.key, values);
}

type RuleEditor = Pick<FieldRulesState, "fields" | "editOption">;

function compatibilityAll(values: Record<string, unknown>, key: string, state?: Record<string, boolean>): boolean {
  return state?.[key] ?? (Array.isArray(values[key]) ? values[key].length === 0 : true);
}

function Row({
  row,
  context,
  values,
  defs,
  rules,
  modelTarget,
  compatAll,
  onCompatAll,
}: {
  row: LayoutRow;
  context: RowContext;
  values: Record<string, unknown>;
  defs: ReadonlyMap<string, ConfigOptionDef>;
  rules?: RuleEditor;
  modelTarget: boolean;
  compatAll?: Record<string, boolean>;
  onCompatAll?: (key: string, value: boolean) => void;
}) {
  const readOnly = !context.overrides;
  switch (row.kind) {
    case "separator":
      return <hr className="optgroup-separator" />;
    case "line": {
      const options = row.options.filter(
        ({ key }) => key in context.values && defs.has(key) && (!context.keys || context.keys.has(key)),
      );
      if (row.custom && options.length === 0) {
        const key = row.options[0]?.key;
        return (
          <div className="option-row option-line" data-testid={`line-${row.label}`} data-option={key}>
            <span className="option-label">{row.label}</span>
            <span className="option-line-fields">
              {key === "imex_pre_slice_warnings" ? (
                <input type="checkbox" disabled defaultChecked readOnly aria-label={row.label} />
              ) : (
                <span>{row.label}</span>
              )}
            </span>
          </div>
        );
      }
      return (
        <div className="option-row option-line" data-testid={`line-${row.label}`}>
          <span className="option-label">{row.label}</span>
          <span className="option-line-fields">
            {options.map(({ key, index, label }) => {
              const def = defs.get(key)!;
              const rule = rules?.fields[key];
              const text = rule?.label ?? label ?? def.label ?? "";
              return (
                <span className="option-subfield" key={key}>
                  <span className="option-sublabel">{text}</span>
                  <OptionControl
                    def={def}
                    {...bound(context, def, index, modelTarget)}
                    label={text}
                    readOnly={readOnly}
                    disabled={optionLocked(def, values) || rule?.enabled === false}
                    ruleReason={rule?.enabled === false ? rule.reason : undefined}
                    onEdit={
                      rules &&
                      ((value, original) => rules.editOption(key, value, original, context.ruleEditWriter?.(key)))
                    }
                    onWrite={context.onWrite && ((value) => context.onWrite!(key, value))}
                    supportReset={context.supportReset}
                    modelTarget={modelTarget}
                  />
                </span>
              );
            })}
          </span>
        </div>
      );
    }
    default: {
      if (row.kind === "widget" && (row.key === "compatible_printers" || row.key === "compatible_prints")) {
        const def = defs.get(row.key);
        const kind = row.key === "compatible_printers" ? "printers" : "prints";
        const all = compatibilityAll(values, row.key, compatAll);
        const edited = context.overrides?.[row.key] !== undefined;
        return (
          <div className={`option-row${edited ? " edited" : ""}`} data-option={row.key}>
            <span className="option-label" title={def?.tooltip ?? undefined}>
              {def?.label ?? row.key}
            </span>
            {edited && !readOnly && (
              <button
                className="option-reset"
                type="button"
                title="Revert to original value"
                aria-label={`Revert ${row.key}`}
                onClick={() => context.onWrite?.(row.key, undefined)}
              >
                ↺
              </button>
            )}
            <CompatiblePresets
              kind={kind}
              value={values[row.key]}
              printer={context.printer}
              disabled={readOnly}
              all={all}
              onAllChange={(next) => onCompatAll?.(row.key, next)}
              onWrite={context.onWrite && ((value) => context.onWrite!(row.key, value))}
            />
          </div>
        );
      }
      const def = defs.get(row.key);
      if (!def && row.key === "extruders_count" && rules) {
        return (
          <ExtruderCountRow
            values={values}
            label={row.label ?? "Extruders"}
            readOnly={readOnly}
            rule={rules.fields.extruders_count}
            onCommit={(next, count) => rules.editOption("extruders_count", next, count)}
          />
        );
      }
      if (row.kind === "widget" && row.key === "printable_area") {
        const edited = context.overrides?.printable_area !== undefined;
        return (
          <div className={`option-row${edited ? " edited" : ""}`} data-testid={`option-${row.key}`}>
            <span className="option-label" title={def?.tooltip ?? undefined}>
              {row.label ?? def?.label ?? row.key}
            </span>
            {edited && !readOnly && context.onWrite && (
              <button
                className="option-reset"
                type="button"
                title="Revert to original value"
                aria-label={`Revert ${row.key}`}
                onClick={() => context.onWrite!(row.key, undefined)}
              >
                ↺
              </button>
            )}
            <span className="option-value">
              <button
                type="button"
                className="button"
                data-option={row.key}
                disabled={!context.onOpenBedShape}
                onClick={context.onOpenBedShape}
              >
                Set...
              </button>
            </span>
          </div>
        );
      }
      if (!def) {
        return (
          <div className="option-row" data-option={row.key} data-testid={`option-${row.key}`}>
            <span className="option-label">{row.label ?? row.key}</span>
            <span className="option-line-fields">
              <input
                type="number"
                disabled
                defaultValue={Number(context.values[row.key] ?? 1)}
                aria-label={row.label ?? row.key}
              />
            </span>
          </div>
        );
      }
      const conditionKey =
        def.key === "compatible_printers_condition"
          ? "compatible_printers"
          : def.key === "compatible_prints_condition"
            ? "compatible_prints"
            : null;
      const conditionEnabled = conditionKey === null || compatibilityAll(values, conditionKey, compatAll);
      const ruleDisabled = rules?.fields[row.key]?.enabled === false;
      return (
        <OptionField
          def={def}
          {...bound(context, def, row.index, modelTarget)}
          label={rules?.fields[row.key]?.label ?? row.label ?? def.label ?? ""}
          readOnly={readOnly || row.kind === "widget"}
          disabled={optionLocked(def, values) || ruleDisabled || !conditionEnabled}
          ruleReason={
            !conditionEnabled
              ? 'Select "All" to edit the compatibility condition instead of using an explicit profile list.'
              : ruleDisabled
                ? rules.fields[row.key].reason
                : undefined
          }
          code={row.kind === "option" && row.code}
          full={row.kind === "option" && row.full}
          onEdit={
            rules &&
            ((value, original) => rules.editOption(def.key, value, original, context.ruleEditWriter?.(def.key)))
          }
          onWrite={context.onWrite && ((value) => context.onWrite!(def.key, value))}
          supportReset={context.supportReset}
          modelTarget={modelTarget}
        />
      );
    }
  }
}

const searchTargetPage = (visible: LayoutPage[], focusKey: string | undefined, focusPage: string | undefined) =>
  (focusPage ? visible.find((page) => page.title === focusPage) : undefined) ??
  (focusKey ? optionPage(visible, focusKey) : undefined);

const rowKeys = (row: LayoutRow) =>
  row.kind === "line" ? row.options.map(({ key }) => key) : row.kind === "separator" ? [] : [row.key];

function Group({
  group,
  context,
  values,
  mode,
  focusKey,
  rules,
  modelTarget,
  compatAll,
  onCompatAll,
}: {
  group: LayoutGroup;
  context: RowContext;
  values: Record<string, unknown>;
  mode: ViewMode;
  focusKey?: string;
  rules?: RuleEditor;
  modelTarget: boolean;
  compatAll?: Record<string, boolean>;
  onCompatAll?: (key: string, value: boolean) => void;
}) {
  const defs = useApp((state) => state.configDefs);
  // Lines hidden by the mode, dependency rules or missing config keys are skipped.
  const rows = group.rows.filter(
    (row) =>
      row.kind === "separator" ||
      (((lineVisible(defs, row, mode) &&
        rowKeys(row).every((key) => filamentOptionVisible(key, values)) &&
        (row.custom || !rowKeys(row).some((key) => rules?.fields[key]?.visible === false))) ||
        (focusKey !== undefined && rowKeys(row).includes(focusKey))) &&
        (row.custom || rowKeys(row).some((key) => key in context.values && (!context.keys || context.keys.has(key))))),
  );
  if (!rows.some((row) => row.kind !== "separator")) return null;
  return (
    <div className="optgroup frame">
      <div className="optgroup-title frame-head">
        <span className="optgroup-heading">
          {group.icon && <OrcaIcon name={group.icon} size={18} />}
          <h2>{group.title}</h2>
        </span>
      </div>
      <div className="frame-content">
        {rows.map((row, index) => (
          <Row
            key={index}
            row={row}
            context={context}
            values={values}
            defs={defs}
            rules={rules}
            modelTarget={modelTarget}
            compatAll={compatAll}
            onCompatAll={onCompatAll}
          />
        ))}
      </div>
    </div>
  );
}

/** The page each settings tab selected last (`Tab::m_last_select_item`, Tab.cpp:7994-8000). */
const rememberedPages = new Map<string, string>();

/** A settings `Tab`: the page selector of the pages the mode shows plus the optgroups of the active `Page`. */
export function SettingsPages({
  pages,
  context,
  empty,
  switcher,
  focusKey,
  focusToken,
  ruleKind,
  focusPage,
  ruleWriter: explicitRuleWriter,
  rememberAs,
}: {
  pages: LayoutPage[];
  /** Identity whose selected page this tab keeps across unmounts and scope switches. */
  rememberAs: string;
  context: RowContext | null;
  empty?: string;
  /** The extruder switch, shown above a page with options bound to its slot. */
  switcher?: ReactNode;
  /** Warning-link option to select and focus. */
  focusKey?: string;
  /** Warning-link click token: each jump acts once. */
  focusToken?: number;
  /** Evaluate the core field rules for this settings kind. */
  ruleKind?: RuleKind;
  /** Target page title of a search jump (Extruder N for printer nozzles). */
  focusPage?: string;
  /** Applies the core's rule corrections to this tab's target (process overrides by default). */
  ruleWriter?: RuleChangeWriter;
}) {
  const defs = useApp((state) => state.configDefs);
  const mode = useApp((state) => state.mode);
  const baseValues = context?.values;
  const overrides = context?.overrides;
  const values = useMemo(() => (baseValues ? { ...baseValues, ...(overrides ?? {}) } : {}), [baseValues, overrides]);
  const [title, setTitle] = useState(() => rememberedPages.get(rememberAs) ?? pages[0].title);
  const selectTitle = (next: string) => {
    rememberedPages.set(rememberAs, next);
    setTitle(next);
  };
  const targetKey = focusKey ? optionFocusKey(focusKey) : undefined;
  const compatKey = JSON.stringify([values.compatible_printers, values.compatible_prints]);
  const [compatState, setCompatState] = useState<{ key: string; values: Record<string, boolean> }>({
    key: "",
    values: {},
  });
  const compatAll = compatState.key === compatKey ? compatState.values : {};
  // Until the engine has loaded PrintConfigDef the (empty) tab lists every page.
  const shown = useMemo(
    () =>
      defs.size
        ? pages.filter(
            (page) =>
              pageVisible(defs, page, mode) ||
              (focusKey !== undefined && (optionPage([page], focusKey) || page.title === focusPage)),
          )
        : pages,
    [defs, pages, mode, focusKey, focusPage],
  );
  const current = shown.find((page) => page.title === title) ?? shown[0];
  const filamentPage =
    current?.title === "Cooling"
      ? "cooling"
      : current?.title === "Setting Overrides"
        ? "setting_overrides"
        : current?.title === "Multimaterial"
          ? "multimaterial"
          : "filament";
  const contextRuleWriter = context?.onWrite
    ? async (edits: { key: string; value: OptionValue | undefined }[]) => {
        for (const edit of edits) context.onWrite!(edit.key, edit.value);
      }
    : undefined;
  const modelTarget = ruleKind === "object" || ruleKind === "part" || ruleKind === "heightRange";
  const activeRuleKind = ruleKind === "printer" && !current?.rulePage ? undefined : ruleKind;
  const activeExtruder = current?.title?.startsWith("Extruder ")
    ? Math.max(0, Number(current.title.slice("Extruder ".length)) - 1)
    : 0;
  const autoCalculateFlush = useApp((state) => state.preferences.autoCalculateFlush !== "disabled");
  const rules = useFieldRules(
    activeRuleKind ?? "process",
    activeRuleKind ? (context?.values ?? null) : null,
    context?.overrides,
    context?.variantSlot,
    filamentPage,
    explicitRuleWriter ?? contextRuleWriter,
    activeRuleKind === "printer" ? current?.rulePage : undefined,
    activeRuleKind === "printer" ? activeExtruder : undefined,
    activeRuleKind === "printer" ? autoCalculateFlush : undefined,
  );
  const appliedTitle = useRef<number | undefined>(undefined);
  const appliedFocus = useRef<number | undefined>(undefined);
  useEffect(() => {
    if (focusToken === undefined || appliedTitle.current === focusToken) return;
    const target = searchTargetPage(shown, targetKey ?? focusKey, focusPage);
    if (!target) return;
    appliedTitle.current = focusToken;
    if (title !== target.title) {
      queueMicrotask(() => {
        rememberedPages.set(rememberAs, target.title);
        setTitle(target.title);
      });
    }
  }, [focusToken, focusKey, focusPage, targetKey, shown, title, rememberAs]);
  const hasContext = context !== null;
  useEffect(() => {
    if (!hasContext || focusToken === undefined || !targetKey || appliedFocus.current === focusToken) return;
    const target = searchTargetPage(shown, targetKey, focusPage);
    if (target && title !== target.title) return;
    let inner = 0;
    const frame = requestAnimationFrame(() => {
      inner = requestAnimationFrame(() => {
        const field = document.querySelector(`[data-option="${CSS.escape(targetKey)}"]`) as HTMLElement | null;
        if (!field) return;
        field.scrollIntoView({ block: "center" });
        const row = field.closest<HTMLElement>(".option-row");
        if (field.matches(":disabled") && row) {
          row.tabIndex = -1;
          row.focus();
        } else {
          field.focus();
        }
        appliedFocus.current = focusToken;
      });
    });
    return () => {
      cancelAnimationFrame(frame);
      cancelAnimationFrame(inner);
    };
  }, [focusToken, targetKey, focusPage, title, shown, hasContext]);
  return (
    <>
      <div className="process-tabs" role="tablist">
        {shown.map((page) => (
          <button
            key={page.title}
            role="tab"
            aria-selected={page === current}
            className={`process-tab${page === current ? " active" : ""}${
              context?.overrides &&
              page.groups.some((group) =>
                group.rows.some((row) => rowKeys(row).some((key) => context.overrides![key] !== undefined)),
              )
                ? " edited"
                : ""
            }`}
            onClick={() => {
              selectTitle(page.title);
              if (focusToken !== undefined) clearOptionJump(focusToken);
            }}
          >
            {page.title}
          </button>
        ))}
      </div>
      {!context && empty && <div className="side-empty">{empty}</div>}
      {context && switched(current) && switcher}
      {context &&
        current.groups.map((group, index) => (
          <Group
            key={index}
            group={group}
            context={context}
            values={values}
            mode={mode}
            focusKey={targetKey ?? focusKey}
            rules={activeRuleKind ? rules : undefined}
            modelTarget={modelTarget}
            compatAll={compatAll}
            onCompatAll={(key, value) =>
              setCompatState((previous) => ({
                key: compatKey,
                values: { ...(previous.key === compatKey ? previous.values : {}), [key]: value },
              }))
            }
          />
        ))}
      {activeRuleKind && rules.error && (
        <p className="preset-error" role="alert" data-testid="config-rules-error">
          {rules.error}
        </p>
      )}
      {activeRuleKind && <ConfigRulesDialog dialog={rules.dialog} />}
    </>
  );
}
