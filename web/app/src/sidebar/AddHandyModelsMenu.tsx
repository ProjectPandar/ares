import type { MenuRow } from "../shell/MenuRows";
import { HANDY_MODELS, loadHandyModel } from "../state/handyModels";

/** `MenuFactory::append_submenu_add_handy_model` (`GUI_Factories.cpp:714-724`). */
export function addHandyModelRows(): MenuRow[] {
  return HANDY_MODELS.map((model, index) => ({ label: model.label, run: () => void loadHandyModel(index) }));
}
