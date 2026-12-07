import { type DragEvent, useState } from "react";

/** Only files: dragging selected text over the panel must keep its normal behaviour. */
const hasFiles = (event: DragEvent) => event.dataTransfer.types.includes("Files");

export function useFileDrop(onFiles: (files: File[]) => void) {
  const [isOver, setIsOver] = useState(false);

  function onDragOver(event: DragEvent) {
    if (!hasFiles(event)) return;
    // Without this the browser opens the file instead of dropping it here.
    event.preventDefault();
    setIsOver(true);
  }

  function onDragLeave(event: DragEvent) {
    // Moving between two children also fires this.
    if (event.currentTarget.contains(event.relatedTarget as Node | null)) return;
    setIsOver(false);
  }

  function onDrop(event: DragEvent) {
    if (!hasFiles(event)) return;
    event.preventDefault();
    setIsOver(false);
    onFiles(Array.from(event.dataTransfer.files));
  }

  return { isOver, handlers: { onDragOver, onDragLeave, onDrop } };
}
