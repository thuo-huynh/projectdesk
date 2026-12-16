import en from "./en.json";

export type MessageKey = keyof typeof en;

/** Looks up a UI string and fills `{name}` placeholders. English is the only locale for now. */
export function t(key: MessageKey, values: Record<string, string | number> = {}): string {
  return en[key].replace(/\{(\w+)\}/g, (_, name: string) => String(values[name] ?? `{${name}}`));
}
