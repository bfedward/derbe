import { cn } from "cn";
import { PlusIcon, XIcon } from "lucide-react";
import { type CSSProperties, Fragment, useRef } from "react";
import { Button } from "@/components/ui/button";
import type { useDockWidth } from "../use-dock-width";
import { useFileDrop } from "../use-file-drop";
import type { useLeaveAssistant } from "../use-leave-assistant";
import { AssistantAvatar } from "./assistant-avatar";
import { AssistantComposer } from "./assistant-composer";
import { DockResizeHandle } from "./dock-resize-handle";
import { ProposalCard } from "./proposal-card";
import { ThinkingIndicator } from "./thinking-indicator";

const STARTERS = [
  {
    title: "Book time off",
    description: "Say the dates, check the request, confirm",
    prompt: "I want to book some time off.",
  },
  {
    title: "Check my leave",
    description: "What is booked, pending or approved",
    prompt: "What leave do I have booked?",
  },
  {
    title: "Cancel a request",
    description: "Withdraw leave that is still pending",
    prompt: "I want to cancel one of my leave requests.",
  },
  {
    title: "Who is off",
    description: "Approved leave in the coming weeks",
    prompt: "Who is off in the next two weeks?",
  },
  {
    title: "Find a colleague",
    description: "Who someone is, or who works where",
    prompt: "Who works in my division?",
  },
] as const;

const DECIDER_STARTER = {
  title: "Waiting for me",
  description: "Requests you can accept or reject",
  prompt: "Which leave requests are waiting for my decision?",
} as const;

interface AssistantPanelProps {
  canDecide: boolean;
  assistant: ReturnType<typeof useLeaveAssistant>;
  dock: ReturnType<typeof useDockWidth>;
  style: CSSProperties;
  onClose: () => void;
  onNavigate: () => void;
}

export function AssistantPanel({
  canDecide,
  assistant,
  dock,
  style,
  onClose,
  onNavigate,
}: AssistantPanelProps) {
  const conversationRef = useRef<HTMLDivElement>(null);
  const drop = useFileDrop(assistant.attachments.add);
  const starters = canDecide ? [DECIDER_STARTER, ...STARTERS] : STARTERS;

  function send(text?: string) {
    conversationRef.current?.scrollTo({ top: 0 });
    assistant.send(text);
  }

  return (
    <aside
      aria-label="Derbe Assistant"
      className="fixed inset-y-0 right-0 z-50 flex w-full animate-dock-in flex-col border-l bg-background shadow-2xl motion-reduce:animate-none lg:max-w-(--assistant-width)"
      style={style}
      {...drop.handlers}
    >
      {drop.isOver && (
        <div className="pointer-events-none absolute inset-2 z-10 flex items-center justify-center rounded-xl border-2 border-dashed border-primary bg-background/90 text-sm font-medium">
          Drop files to attach to your request
        </div>
      )}
      <DockResizeHandle width={dock.width} onResize={dock.resize} onClose={onClose} />
      <header className="flex shrink-0 items-center gap-3 border-b px-4 py-3">
        <AssistantAvatar size="compact" />
        <div className="min-w-0 flex-1">
          <h2 className="text-sm font-semibold">Derbe Assistant</h2>
          <p className="text-xs text-muted-foreground">
            AI assistant. It can make mistakes.
          </p>
        </div>
        <Button
          aria-label="Start new chat"
          disabled={!assistant.canReset}
          onClick={assistant.reset}
          size="icon-sm"
          title="New chat"
          variant="ghost"
        >
          <PlusIcon />
        </Button>
        <Button
          aria-label="Close assistant"
          onClick={onClose}
          size="icon-sm"
          title="Close"
          variant="ghost"
        >
          <XIcon />
        </Button>
      </header>

      {/* Reversed column: stays pinned to the newest message without any scroll code. */}
      <div
        ref={conversationRef}
        className="flex min-h-0 flex-1 flex-col-reverse overflow-y-auto overscroll-contain px-4 py-3"
      >
        <div
          role="log"
          aria-label="Conversation"
          className="mb-auto flex flex-col gap-2.5"
        >
          {assistant.turns.length === 0 && (
            <div className="py-4">
              <p className="text-sm font-medium">How can I help?</p>
              <p className="mt-2 text-xs leading-5 text-muted-foreground">
                Say when you want time off, ask about your leave or who is off, or find a
                colleague. You confirm before anything changes.
              </p>
              <div className="mt-5 space-y-1">
                {starters.map(({ title, description, prompt }) => (
                  <Button
                    key={title}
                    className="h-auto min-h-14 w-full justify-start rounded-lg px-3 py-2.5 text-left whitespace-normal"
                    onClick={() => send(prompt)}
                    variant="ghost"
                  >
                    <span className="min-w-0">
                      <span className="block text-sm font-medium">{title}</span>
                      <span className="mt-0.5 block text-xs font-normal text-muted-foreground">
                        {description}
                      </span>
                    </span>
                  </Button>
                ))}
              </div>
            </div>
          )}
          {assistant.turns.map((turn, index) => (
            // The conversation only grows, so the position is a stable key.
            // biome-ignore lint/suspicious/noArrayIndexKey: append only list
            <Fragment key={index}>
              <p
                data-role={turn.role}
                className={cn(
                  "leading-relaxed wrap-break-word whitespace-pre-wrap",
                  turn.role === "user" &&
                    "max-w-[85%] self-end rounded-2xl bg-secondary p-3 text-secondary-foreground",
                )}
              >
                {turn.content}
              </p>
              {turn.proposal && (
                <ProposalCard
                  proposal={turn.proposal}
                  savedRequestId={turn.savedRequestId}
                  isLatest={index === assistant.turns.length - 1}
                  {...assistant.submission.stateOf(index)}
                  fileNames={assistant.attachments.files.map(({ file }) => file.name)}
                  failedUploads={turn.failedUploads}
                  onConfirm={() =>
                    turn.proposal &&
                    assistant.submission.confirm(
                      index,
                      turn.proposal,
                      assistant.attachments.files,
                    )
                  }
                  onNavigate={onNavigate}
                />
              )}
            </Fragment>
          ))}
          {assistant.isThinking && <ThinkingIndicator />}
          {assistant.error && (
            <p role="alert" className="text-destructive">
              {assistant.error.message}
            </p>
          )}
        </div>
      </div>

      <div className="shrink-0 border-t p-3">
        <AssistantComposer
          value={assistant.draft}
          canSend={assistant.canSend}
          attachments={assistant.attachments}
          onChange={assistant.setDraft}
          onSend={send}
        />
      </div>
    </aside>
  );
}
