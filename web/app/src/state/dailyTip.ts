import { DAILY_TIPS, randomTip } from "./dailyTips";
import { setPreference } from "./preferenceActions";
import { useApp } from "./store";

/** `HintDatabase::get_hint(Random)`: a tip not shown yet; its index is remembered like in `hints.cereal`. */
export function drawTip(): void {
  const { shownTips } = useApp.getState().preferences;
  const tip = randomTip(shownTips);
  useApp.setState({ dailyTip: tip });
  setPreference({ shownTips: shownTips.length >= DAILY_TIPS.length ? [tip] : [...shownTips, tip] });
}
export const showTip = (dailyTip: number) => useApp.setState({ dailyTip });
