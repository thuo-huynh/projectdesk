export type Theme = "light" | "dark";

const STORAGE_KEY = "projectdesk.theme";

export function readTheme(): Theme {
  try {
    return localStorage.getItem(STORAGE_KEY) === "dark" ? "dark" : "light";
  } catch {
    return "light";
  }
}

/** Applies the theme to the document (tokens.css switches on `data-theme`) and remembers it. */
export function applyTheme(theme: Theme, { remember = true } = {}): void {
  document.documentElement.setAttribute("data-theme", theme);
  if (!remember) return;
  try {
    localStorage.setItem(STORAGE_KEY, theme);
  } catch {
    // Storage can be unavailable; the theme still applies for this session.
  }
}
