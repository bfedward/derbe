import { FileImage, FileText, Paperclip } from "lucide-react";
import { type ChangeEvent, useRef, useState } from "react";

import { Button } from "@/components/ui/button";
import {
  ACCEPTED_ATTACHMENT_TYPES,
  ATTACHMENT_HINT,
  attachmentProblem,
  MAX_ATTACHMENTS,
} from "@/features/leave/attachments";

type AttachmentChooserProps = {
  /** How many more files the request can take. */
  remaining: number;
  disabled?: boolean;
  label?: string;
  /** Called with the files that passed the checks, never more than `remaining`. */
  onChoose: (files: File[]) => void;
};

/** A button that opens the file picker, checks what was chosen, and explains any refusals. */
export function AttachmentChooser({
  remaining,
  disabled = false,
  label = "Add files",
  onChoose,
}: AttachmentChooserProps) {
  const input = useRef<HTMLInputElement>(null);
  const [problems, setProblems] = useState<string[]>([]);
  const room = Math.max(remaining, 0);

  function onFilesChosen(event: ChangeEvent<HTMLInputElement>) {
    const chosen = Array.from(event.target.files ?? []);
    // Clear the input, so choosing the same file again still counts as a change.
    event.target.value = "";
    if (chosen.length === 0) return;

    const found: string[] = [];
    const accepted: File[] = [];
    for (const file of chosen) {
      const problem = attachmentProblem(file);
      if (problem) {
        found.push(problem);
      } else {
        accepted.push(file);
      }
    }
    const skipped = accepted.length - room;
    if (skipped > 0) {
      found.push(
        `A leave request can have up to ${MAX_ATTACHMENTS} files, so ${
          skipped === 1 ? "1 file wasn't" : `${skipped} files weren't`
        } added.`,
      );
    }

    // Two files with the same problem and name would give the same message twice.
    setProblems([...new Set(found)]);
    const toAdd = accepted.slice(0, room);
    if (toAdd.length > 0) onChoose(toAdd);
  }

  return (
    <div className="grid gap-2">
      <div className="flex flex-wrap items-center gap-3">
        <Button
          type="button"
          variant="outline"
          size="sm"
          disabled={disabled || room === 0}
          onClick={() => input.current?.click()}
        >
          <Paperclip />
          {label}
        </Button>
        <p className="text-xs text-muted-foreground">
          {room === 0 ? `That's the most a request can have.` : ATTACHMENT_HINT}
        </p>
      </div>
      <input
        ref={input}
        type="file"
        multiple
        accept={ACCEPTED_ATTACHMENT_TYPES}
        className="hidden"
        onChange={onFilesChosen}
      />
      {problems.length > 0 && (
        <ul role="alert" className="grid gap-1 text-sm text-destructive">
          {problems.map((problem) => (
            <li key={problem}>{problem}</li>
          ))}
        </ul>
      )}
    </div>
  );
}

export function AttachmentIcon({ contentType }: { contentType: string }) {
  const Icon = contentType === "application/pdf" ? FileText : FileImage;
  return <Icon className="size-4 shrink-0 text-muted-foreground" aria-hidden />;
}
