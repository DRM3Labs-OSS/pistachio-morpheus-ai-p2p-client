import { useState, useRef, useEffect } from "react";

/**
 * Shared open/close + positioning behavior for the dropdown components:
 * - close on outside click (optionally clearing search state via onClose)
 * - measure trigger position to decide whether to open upward
 */
export function useDropdown(onClose?: () => void) {
  const [isOpen, setIsOpen] = useState(false);
  const [openUpward, setOpenUpward] = useState(false);
  const containerRef = useRef<HTMLDivElement>(null);
  const triggerRef = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    const handleClickOutside = (event: MouseEvent) => {
      if (
        containerRef.current &&
        !containerRef.current.contains(event.target as Node)
      ) {
        setIsOpen(false);
        onClose?.();
      }
    };
    document.addEventListener("mousedown", handleClickOutside);
    return () => document.removeEventListener("mousedown", handleClickOutside);
  }, []);

  // Measure trigger position to decide open direction
  useEffect(() => {
    if (isOpen && triggerRef.current) {
      const rect = triggerRef.current.getBoundingClientRect();
      const spaceBelow = window.innerHeight - rect.bottom;
      setOpenUpward(spaceBelow < 300);
    }
  }, [isOpen]);

  return { isOpen, setIsOpen, openUpward, containerRef, triggerRef };
}
