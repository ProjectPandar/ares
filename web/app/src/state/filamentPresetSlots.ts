/** Sidebar::update_presets_from_to: rename every slot using `from` when saving `to`. */
export function replaceFilamentSlotName(slots: readonly string[], from: string, to: string): string[] {
  return slots.map((slot) => (slot === from ? to : slot));
}

/** Delete every slot using the deleted preset name so compatible filaments refill them. */
export function clearFilamentSlotName(slots: readonly string[], name: string): string[] {
  return slots.map((slot) => (slot === name ? "" : slot));
}
