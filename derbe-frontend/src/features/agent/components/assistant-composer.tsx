import { ArrowUpIcon, PaperclipIcon, XIcon } from "lucide-react";
import { type ChangeEvent, type FormEvent, type KeyboardEvent, useRef } from "react";
import {
  InputGroup,
  InputGroupAddon,
  InputGroupButton,
  InputGroupTextarea,
} from "@/components/ui/input-group";
import { ACCEPTED_ATTACHMENT_TYPES, ATTACHMENT_HINT } from "@/features/leave/attachments";
import { AttachmentIcon } from "@/features/leave/components/attachment-chooser";
import { AGENT_LIMITS } from "../use-leave-assistant";
import type { useStagedFiles } from "../use-staged-files";

interface AssistantComposerProps {
  value: string;
  canSend: boolean;
  attachments: ReturnType<typeof useStagedFiles>;
  onChange: (value: string) => void;
  onSend: () => void;
}

export function AssistantComposer({
  value,
  canSend,
  attachments,
  onChange,
  onSend,
}: AssistantComposerProps) {
  const fileInput = useRef<HTMLInputElement>(null);

  function handleFiles(event: ChangeEvent<HTMLInputElement>) {
    attachments.add(Array.from(event.target.files ?? []));
    // Clear the input, so choosing the same file again still counts as a change.
    event.target.value = "";
  }

  function handleSubmit(event: FormEvent) {
    event.preventDefault();
    onSend();
  }

  function handleKeyDown(event: KeyboardEvent<HTMLTextAreaElement>) {
    if (event.key !== "Enter" || event.shiftKey || event.nativeEvent.isComposing) return;
    event.preventDefault();
    onSend();
  }

  return (
    <form onSubmit={handleSubmit} className="rounded-2xl border bg-card p-1.5">
      <InputGroup className="h-auto rounded-[18px] border-0 bg-transparent shadow-none has-[[data-slot=input-group-control]:focus-visible]:ring-0 dark:bg-transparent">
        {attachments.files.length > 0 && (
          <InputGroupAddon align="block-start" className="flex-wrap">
            {attachments.files.map(({ id, file }) => (
              <span
                key={id}
                className="flex max-w-full items-center gap-1.5 rounded-lg border py-0.5 pr-0.5 pl-2 text-xs"
              >
                <AttachmentIcon contentType={file.type} />
                <span className="truncate">{file.name}</span>
                <InputGroupButton
                  aria-label={`Remove ${file.name}`}
                  onClick={() => attachments.remove([id])}
                  size="icon-xs"
                >
                  <XIcon />
                </InputGroupButton>
              </span>
            ))}
          </InputGroupAddon>
        )}
        <InputGroupTextarea
          autoFocus
          aria-label="Message"
          className="max-h-45 min-h-9 px-3 py-2.5"
          maxLength={AGENT_LIMITS.messageChars}
          onChange={(event) => onChange(event.target.value)}
          onKeyDown={handleKeyDown}
          placeholder="How can I help you today?"
          rows={1}
          value={value}
        />
        <InputGroupAddon align="block-end" className="justify-between">
          <InputGroupButton
            aria-label="Attach files"
            className="rounded-full"
            onClick={() => fileInput.current?.click()}
            size="icon-sm"
            title={ATTACHMENT_HINT}
          >
            <PaperclipIcon />
          </InputGroupButton>
          <InputGroupButton
            aria-label="Send message"
            className="rounded-full"
            disabled={!canSend}
            size="icon-sm"
            type="submit"
            variant="default"
          >
            <ArrowUpIcon />
          </InputGroupButton>
        </InputGroupAddon>
      </InputGroup>
      <input
        ref={fileInput}
        type="file"
        multiple
        accept={ACCEPTED_ATTACHMENT_TYPES}
        className="hidden"
        onChange={handleFiles}
      />
      {attachments.problems.length > 0 && (
        <ul role="alert" className="grid gap-1 px-3 pb-1 text-xs text-destructive">
          {attachments.problems.map((problem) => (
            <li key={problem}>{problem}</li>
          ))}
        </ul>
      )}
    </form>
  );
}
