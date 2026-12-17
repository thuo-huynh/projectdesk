import en from "./en.json";

export type MessageKey = keyof typeof en;

/** Looks up a UI string and fills `{name}` placeholders. English is the only locale for now. */
export function t(key: MessageKey, values: Record<string, string | number> = {}): string {
  return en[key].replace(/\{(\w+)\}/g, (_, name: string) => String(values[name] ?? `{${name}}`));
}

/** Looks up a key built at runtime (e.g. from a backend value); undefined when there is none. */
export function tMaybe(key: string, values: Record<string, string | number> = {}): string | undefined {
  return key in en ? t(key as MessageKey, values) : undefined;
}
