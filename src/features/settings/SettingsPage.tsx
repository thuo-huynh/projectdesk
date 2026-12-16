import { useTheme } from "../../app/Providers";
import { PageTitle } from "../../components/PageTitle";
import { t } from "../../i18n";
import type { Theme } from "../../lib/theme";

const themes: Theme[] = ["light", "dark"];

export function SettingsPage() {
  const { theme, setTheme } = useTheme();

  return (
    <div className="max-w-[680px]">
      <PageTitle>{t("settings.title")}</PageTitle>
      <fieldset className="mt-9 border-0 p-0">
        <legend className="mb-2 text-sm font-semibold">{t("settings.theme")}</legend>
        <div className="inline-flex gap-0.5 rounded-[7px] bg-hover p-0.5">
          {themes.map((value) => (
            <label
              key={value}
              className={`cursor-pointer rounded-[5px] px-3 py-1 text-[13px] font-medium ${
                theme === value ? "bg-bg text-text shadow-sm" : "text-text-muted"
              }`}
            >
              <input
                type="radio"
                name="theme"
                value={value}
                checked={theme === value}
                onChange={() => setTheme(value)}
                className="sr-only"
              />
              {t(`settings.theme.${value}`)}
            </label>
          ))}
        </div>
      </fieldset>
    </div>
  );
}
