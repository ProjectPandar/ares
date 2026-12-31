/** wxTextValidator(wxFILTER_NUMERIC) + ToDouble: optional sign and decimal digits. */
export function numeric(text: string): number | undefined {
  const trimmed = text.trim();
  if (!/^-?(?:\d+(?:\.\d*)?|\.\d+)$/.test(trimmed)) return undefined;
  const value = Number(trimmed);
  return Number.isFinite(value) ? value : undefined;
}

/** Read an unsigned decimal like wxTextValidator(wxFILTER_NUMERIC) + ToULong. */
export function unsigned(text: string): number | undefined {
  const trimmed = text.trim();
  if (!/^\d+$/.test(trimmed)) return undefined;
  const value = Number(trimmed);
  return Number.isSafeInteger(value) ? value : undefined;
}
