export type DeletePrompt = {
  kind: "machine" | "filament";
  name: string;
  allowed: boolean;
  message: string;
  title: string;
  mode: "plain" | "special" | "error";
  childMessage?: string;
  attached?: { kind: "process" | "filament"; name: string }[];
};
