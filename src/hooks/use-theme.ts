import * as React from "react";
import type { ThemeMode } from "@/types";

export function applyThemeToDocument(theme: ThemeMode): "light" | "dark" {
  const root = document.documentElement;
  const prefersDark =
    typeof window !== "undefined" &&
    typeof window.matchMedia === "function" &&
    window.matchMedia("(prefers-color-scheme: dark)").matches;

  const resolved: "light" | "dark" =
    theme === "system" ? (prefersDark ? "dark" : "light") : theme;

  root.classList.remove("light", "dark");
  root.classList.add(resolved);
  root.style.colorScheme = resolved;
  return resolved;
}

export function useThemeSync(theme: ThemeMode): "light" | "dark" {
  const [resolved, setResolved] = React.useState<"light" | "dark">(() =>
    typeof document !== "undefined" ? applyThemeToDocument(theme) : "light"
  );

  React.useEffect(() => {
    setResolved(applyThemeToDocument(theme));

    if (theme !== "system" || typeof window === "undefined" || !window.matchMedia) {
      return;
    }

    const media = window.matchMedia("(prefers-color-scheme: dark)");
    const listener = () => {
      setResolved(applyThemeToDocument("system"));
    };

    media.addEventListener("change", listener);
    return () => {
      media.removeEventListener("change", listener);
    };
  }, [theme]);

  return resolved;
}
