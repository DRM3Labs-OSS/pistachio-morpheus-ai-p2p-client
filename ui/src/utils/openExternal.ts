/** Open URL in system browser. Works in both Tauri webview and normal browser. */
export function openExternal(url: string) {
  // Open in system browser. Use Tauri opener plugin if available, else standard link.
  const tauri = (window as any).__TAURI__;
  if (tauri?.opener?.openUrl) {
    tauri.opener.openUrl(url);
  } else if (tauri?.core?.invoke) {
    // Fallback: invoke Tauri's open command directly
    tauri.core.invoke("plugin:opener|open_url", { url }).catch(() => {
      window.open(url, "_blank", "noopener,noreferrer");
    });
  } else {
    window.open(url, "_blank", "noopener,noreferrer");
  }
}
