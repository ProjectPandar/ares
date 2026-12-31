import type { ConfigOptionDef, ConfigRulesResult, OptionValue } from "@ares-slicer/wasm";
import { OptionField } from "../../sidebar/OptionField";

export interface SidePanelData {
  categories: { name: string; options: { key: string; label?: string; priority: number; modified: boolean }[] }[];
  inherited: Record<string, OptionValue>;
  overrides: Record<string, OptionValue>;
}

export function SidePanel({
  data,
  fields,
  defs,
  busy,
  error,
  onEdit,
}: {
  data: SidePanelData | null;
  fields: ConfigRulesResult["fields"];
  defs: ReadonlyMap<string, ConfigOptionDef>;
  busy: boolean;
  error: string | null;
  onEdit: (category: string, key: string, value: OptionValue | undefined, original: unknown) => void;
}) {
  if (!data) return null;
  return (
    <aside className="object-table-side" aria-label="Object/Part Settings side panel">
      {error && (
        <p className="preset-error" role="alert">
          {error}
        </p>
      )}
      {data.categories.map((category) => (
        <section key={category.name} className="optgroup frame">
          <div className="optgroup-title frame-head">
            <span className="optgroup-heading">
              <h2>{category.name}</h2>
            </span>
          </div>
          <div className="frame-content">
            {category.options.map((option) => {
              const def = defs.get(option.key);
              if (!def) return null;
              const rule = fields[option.key];
              if (rule?.visible === false) return null;
              const original = data.inherited[option.key];
              const edited = Object.prototype.hasOwnProperty.call(data.overrides, option.key)
                ? data.overrides[option.key]
                : undefined;
              return (
                <OptionField
                  key={option.key}
                  def={def}
                  original={original}
                  edited={edited}
                  label={rule?.label ?? option.label ?? def.label ?? option.key}
                  readOnly={false}
                  disabled={busy || rule?.enabled === false}
                  ruleReason={rule?.enabled === false ? rule.reason : undefined}
                  onEdit={(value) => onEdit(category.name, option.key, value, original)}
                />
              );
            })}
          </div>
        </section>
      ))}
    </aside>
  );
}
