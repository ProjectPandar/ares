/** Filament presets whose temperature warning was dismissed for this page session. */
const suppressed = new Set<string>();

export function suppressTemperatureWarning(name: string): void {
  if (name) suppressed.add(name);
}

export function temperatureWarningSuppressed(name: string): boolean {
  return suppressed.has(name);
}
