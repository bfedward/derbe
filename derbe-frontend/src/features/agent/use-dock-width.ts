import { useState } from "react";

export const DOCK_WIDTH = {
  default: 380,
  min: 320,
  max: 640,
  keyboardStep: 16,
  storageKey: "derbe-assistant-width",
} as const;

function clamp(width: number) {
  return Math.min(DOCK_WIDTH.max, Math.max(DOCK_WIDTH.min, Math.round(width)));
}

function storedWidth() {
  const stored = Number(window.localStorage.getItem(DOCK_WIDTH.storageKey));
  return stored > 0 ? clamp(stored) : DOCK_WIDTH.default;
}

/** Width of the docked panel, remembered across reloads. */
export function useDockWidth() {
  const [width, setWidth] = useState(storedWidth);

  function resize(next: number) {
    const clamped = clamp(next);
    setWidth(clamped);
    window.localStorage.setItem(DOCK_WIDTH.storageKey, String(clamped));
  }

  return { width, resize };
}
