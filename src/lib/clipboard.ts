import { isTauriRuntime } from "./ipc";

/**
 * Copies plain text to system clipboard using Tauri clipboard plugin when available,
 * gracefully falling back to browser navigator.clipboard or execCommand.
 */
export async function copyTextToClipboard(text: string): Promise<boolean> {
  if (!text) return false;

  if (isTauriRuntime()) {
    try {
      const mod = await import("@tauri-apps/plugin-clipboard-manager");
      await mod.writeText(text);
      return true;
    } catch {
      // Fall through to Web Clipboard API
    }
  }

  if (
    typeof navigator !== "undefined" &&
    navigator.clipboard &&
    typeof navigator.clipboard.writeText === "function"
  ) {
    try {
      await navigator.clipboard.writeText(text);
      return true;
    } catch {
      // Fall through to legacy textarea copy
    }
  }

  if (typeof document !== "undefined") {
    try {
      const textarea = document.createElement("textarea");
      textarea.value = text;
      textarea.setAttribute("readonly", "");
      textarea.style.position = "fixed";
      textarea.style.left = "-9999px";
      textarea.style.top = "0";
      document.body.appendChild(textarea);
      textarea.select();
      const copied = document.execCommand("copy");
      document.body.removeChild(textarea);
      return copied;
    } catch {
      return false;
    }
  }

  return false;
}

/**
 * Reads plain text from system clipboard with safe browser fallback.
 */
export async function readTextFromClipboard(): Promise<string> {
  if (isTauriRuntime()) {
    try {
      const mod = await import("@tauri-apps/plugin-clipboard-manager");
      const text = await mod.readText();
      return text ?? "";
    } catch {
      // Fall through to Web Clipboard API
    }
  }

  if (
    typeof navigator !== "undefined" &&
    navigator.clipboard &&
    typeof navigator.clipboard.readText === "function"
  ) {
    try {
      return await navigator.clipboard.readText();
    } catch {
      return "";
    }
  }

  return "";
}
