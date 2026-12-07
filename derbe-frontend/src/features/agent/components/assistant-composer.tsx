import { ArrowUpIcon } from "lucide-react";
import type { FormEvent, KeyboardEvent } from "react";
import {
  InputGroup,
  InputGroupAddon,
  InputGroupButton,
  InputGroupTextarea,
} from "@/components/ui/input-group";
import { AGENT_LIMITS } from "../use-leave-assistant";

interface AssistantComposerProps {
  value: string;
  canSend: boolean;
  onChange: (value: string) => void;
  onSend: () => void;
}

export function AssistantComposer({
  value,
  canSend,
  onChange,
  onSend,
}: AssistantComposerProps) {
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
        <InputGroupAddon align="block-end" className="justify-end">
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
    </form>
  );
}
