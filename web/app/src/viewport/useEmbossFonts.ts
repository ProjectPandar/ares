import type { TextFontMetadata, TextFontProp, TextVolumeSettings } from "@ares-slicer/wasm";
import type { PlaterSession } from "@ares-slicer/wasm";
import type { Dispatch, RefObject, SetStateAction } from "react";
import { defaultEmbossSettings, withFontStyle } from "../state/embossText";
import {
  DEFAULT_EMBOSS_FONT,
  addUserEmbossFont,
  ensureEmbossFont,
  listEmbossFonts,
  type EmbossFontEntry,
  type ResolvedEmbossFont,
} from "../state/embossFonts";
import { messageOf } from "./embossEditorHelpers";

/** Font row actions of the open Emboss window (face choice, user font, bold and italic faces, reset). */
export function useEmbossFonts({
  plater,
  fonts,
  setFonts,
  settings,
  settingsRef,
  metadataRef,
  pendingRef,
  unknownRef,
  unknownMissing,
  setUnknownMissing,
  setPendingPath,
  putSettings,
  putMetadata,
  setError,
}: {
  plater: PlaterSession | null;
  fonts: EmbossFontEntry[];
  setFonts: Dispatch<SetStateAction<EmbossFontEntry[]>>;
  settings: TextVolumeSettings | null;
  settingsRef: RefObject<TextVolumeSettings | null>;
  metadataRef: RefObject<TextFontMetadata | null>;
  pendingRef: RefObject<ResolvedEmbossFont | null>;
  unknownRef: RefObject<string | null>;
  unknownMissing: string | null;
  setUnknownMissing: Dispatch<SetStateAction<string | null>>;
  setPendingPath: Dispatch<SetStateAction<string>>;
  putSettings: (next: TextVolumeSettings) => void;
  putMetadata: (next: TextFontMetadata | null) => void;
  setError: Dispatch<SetStateAction<string | null>>;
}) {
  const applyFont = (resolved: ResolvedEmbossFont, base = settingsRef.current) => {
    if (!base) return;
    putSettings(withFontStyle(base, resolved));
    putMetadata(resolved.metadata);
    pendingRef.current = resolved;
    setPendingPath(resolved.path);
    setError(null);
  };

  const resolvePath = async (path: string) => {
    if (!plater || !settingsRef.current) return null;
    return ensureEmbossFont(plater, { ...settingsRef.current.style, path });
  };

  const selectFont = async (path: string) => {
    const resolved = await resolvePath(path);
    if (!resolved) {
      setError(`UnknownFont: ${path}`);
      return;
    }
    if (unknownMissing) {
      pendingRef.current = resolved;
      setPendingPath(resolved.path);
      putMetadata(resolved.metadata);
    } else {
      applyFont(resolved);
    }
  };

  const addFont = async (file: File) => {
    if (!plater) return;
    try {
      const resolved = await addUserEmbossFont(plater, file);
      setFonts(await listEmbossFonts());
      if (unknownMissing) {
        pendingRef.current = resolved;
        setPendingPath(resolved.path);
        putMetadata(resolved.metadata);
      } else {
        applyFont(resolved);
      }
      setError(null);
    } catch (failure) {
      setError(messageOf(failure));
    }
  };

  const applyPending = () => {
    const pending = pendingRef.current;
    if (!unknownMissing || !pending) return;
    unknownRef.current = null;
    setUnknownMissing(null);
    applyFont(pending);
  };

  const familyEntries = (current: TextFontMetadata | null) =>
    fonts.filter(
      (entry) => current && entry.metadata && entry.metadata.faceName.toLowerCase() === current.faceName.toLowerCase(),
    );

  const toggleFaces = async (
    choose: (entry: EmbossFontEntry, current: TextFontMetadata) => boolean,
    fallback: Partial<TextFontProp>,
  ) => {
    const current = metadataRef.current;
    const base = settingsRef.current;
    if (!plater || !current || !base) return;
    const entry = familyEntries(current).find((candidate) => choose(candidate, current));
    if (entry) {
      const resolved = await resolvePath(entry.path);
      if (resolved)
        applyFont(resolved, { ...base, style: { ...base.style, prop: { ...base.style.prop, ...fallback } } });
      return;
    }
    putSettings({ ...base, style: { ...base.style, prop: { ...base.style.prop, ...fallback } } });
  };

  const toggleBold = async () => {
    const current = metadataRef.current;
    const base = settingsRef.current;
    if (!current || !base) return;
    if (base.style.prop.boldness !== null || current.bold)
      await toggleFaces((entry, cur) => entry.metadata?.bold === false && cur.bold, { boldness: null });
    else await toggleFaces((entry) => entry.metadata?.bold === true, { boldness: 20 });
  };

  const toggleItalic = async () => {
    const current = metadataRef.current;
    const base = settingsRef.current;
    if (!current || !base) return;
    if (base.style.prop.skew !== null || current.italic)
      await toggleFaces((entry, cur) => entry.metadata?.italic === false && cur.italic, { skew: null });
    else await toggleFaces((entry) => entry.metadata?.italic === true, { skew: 0.2 });
  };

  const reset = async () => {
    if (!plater || !settings) return;
    const defaults = defaultEmbossSettings(DEFAULT_EMBOSS_FONT);
    const resolved = await ensureEmbossFont(plater, defaults.style);
    if (!resolved) return;
    applyFont(resolved, { ...settings, depth: defaults.depth, style: defaults.style });
  };

  return { selectFont, addFont, applyPending, toggleBold, toggleItalic, reset };
}
