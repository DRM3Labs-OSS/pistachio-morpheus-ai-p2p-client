import { useState, useCallback } from "react";

export function useCopyToast() {
  const [visible, setVisible] = useState(false);
  const [label, setLabel] = useState("Copied");

  const copy = useCallback(
    (text: string, toastLabel = "Copied to clipboard") => {
      navigator.clipboard.writeText(text);
      setLabel(toastLabel);
      setVisible(true);
      setTimeout(() => setVisible(false), 2000);
    },
    [],
  );

  return { copy, visible, label };
}

export function CopyToast({
  visible,
  label,
}: {
  visible: boolean;
  label: string;
}) {
  if (!visible) return null;
  return (
    <div className="fixed bottom-6 right-6 z-50 px-4 py-2 bg-stone-800 border border-green-500/40 rounded-lg shadow-xl text-sm text-green-400 flex items-center gap-2 animate-in fade-in slide-in-from-bottom-2">
      <svg className="w-4 h-4" fill="currentColor" viewBox="0 0 20 20">
        <path
          fillRule="evenodd"
          d="M16.707 5.293a1 1 0 010 1.414l-8 8a1 1 0 01-1.414 0l-4-4a1 1 0 011.414-1.414L8 12.586l7.293-7.293a1 1 0 011.414 0z"
          clipRule="evenodd"
        />
      </svg>
      {label}
    </div>
  );
}
