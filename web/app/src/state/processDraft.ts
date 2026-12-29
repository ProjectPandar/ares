import type { OptionValue } from "@ares-slicer/wasm";
import { presetCatalog } from "./presetCatalog";
import { notifyRuleEdit } from "../sidebar/fieldRules";
import { overrideTokens } from "./presetSlice";
import { invalidatedSlices, useApp } from "./store";

/** Preset.cpp:4072-4079: compare the draft to the selected config using the option's type. */
export function setProcessOverride(process: string, key: string, value: OptionValue | undefined, original: unknown) {
  const { processDraft, slice, vendors, presetImports } = useApp.getState();
  const next = { ...processDraft };
  if (value === undefined || JSON.stringify(value) === JSON.stringify(original)) delete next[key];
  else next[key] = value;
  if (next[key] === processDraft[key]) return;
  notifyRuleEdit(key);
  useApp.setState({ processDraft: next, ...invalidatedSlices(slice) });
  if (!(key in next)) return;
  void (async () => {
    const tokens = await overrideTokens({ [key]: next[key] });
    const dirty = await (await presetCatalog()).processDirtyOptions(process, tokens);
    if (dirty.length) return;
    const current = useApp.getState();
    if (
      current.presetSelection?.process !== process ||
      current.vendors !== vendors ||
      current.presetImports !== presetImports ||
      current.processDraft[key] !== value
    )
      return;
    const cleaned = { ...current.processDraft };
    delete cleaned[key];
    useApp.setState({ processDraft: cleaned });
  })().catch(() => undefined); // Invalid tokens stay editable; Save As reports validation errors.
}

/** Tab.cpp:7692-7702: replacing a dirty selection needs an explicit discard. */
export function mayReplaceProcess(next: string | undefined): Promise<boolean> {
  const { processDraft, presetSelection, confirmProcessDiscard } = useApp.getState();
  if (!presetSelection?.process || presetSelection.process === next || !Object.keys(processDraft).length) {
    return Promise.resolve(true);
  }
  if (confirmProcessDiscard) return Promise.resolve(false);
  return new Promise((resolve) => {
    useApp.setState({
      confirmProcessDiscard: (discard) => {
        useApp.setState({ confirmProcessDiscard: null });
        resolve(discard);
      },
    });
  });
}
