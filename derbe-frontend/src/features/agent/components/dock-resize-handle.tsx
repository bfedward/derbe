import { type KeyboardEvent, type PointerEvent, useRef } from "react";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { DOCK_WIDTH } from "../use-dock-width";

// Movement under this many pixels is a click (close), not a drag (resize).
const DRAG_THRESHOLD_PX = 4;

interface DockResizeHandleProps {
  width: number;
  onResize: (width: number) => void;
  onClose: () => void;
}

/** The panel's left edge: drag to resize, click to close, Home to reset. */
export function DockResizeHandle({ width, onResize, onClose }: DockResizeHandleProps) {
  const dragStart = useRef<number | null>(null);
  const dragged = useRef(false);

  function handlePointerDown(event: PointerEvent<HTMLButtonElement>) {
    dragStart.current = event.clientX;
    dragged.current = false;
    event.currentTarget.setPointerCapture(event.pointerId);
  }

  function handlePointerMove(event: PointerEvent<HTMLButtonElement>) {
    if (dragStart.current === null) return;
    dragged.current ||= Math.abs(event.clientX - dragStart.current) >= DRAG_THRESHOLD_PX;
    if (dragged.current) onResize(window.innerWidth - event.clientX);
  }

  function handleKeyDown(event: KeyboardEvent) {
    const next = {
      ArrowLeft: width + DOCK_WIDTH.keyboardStep,
      ArrowRight: width - DOCK_WIDTH.keyboardStep,
      Home: DOCK_WIDTH.default,
    }[event.key];
    if (next === undefined) return;
    event.preventDefault();
    onResize(next);
  }

  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <button
          type="button"
          aria-label="Close or resize the assistant"
          className="group absolute inset-y-0 -left-1 hidden w-2 cursor-col-resize touch-none justify-center lg:flex"
          onClick={() => {
            if (!dragged.current) onClose();
            dragged.current = false;
          }}
          onKeyDown={handleKeyDown}
          onPointerDown={handlePointerDown}
          onPointerMove={handlePointerMove}
          onPointerUp={() => {
            dragStart.current = null;
          }}
        >
          <span className="h-full w-px transition-colors group-hover:bg-ring group-active:bg-primary" />
        </button>
      </TooltipTrigger>
      <TooltipContent side="left">Click or Esc to close, drag to resize</TooltipContent>
    </Tooltip>
  );
}
