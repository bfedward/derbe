import { useMutation } from "@tanstack/react-query";
import { useState } from "react";
import { sendAgentMessage } from "@/api";
import type { AgentMessage } from "@/bindings/AgentMessage";
import type { AgentProposal } from "@/bindings/AgentProposal";
import { useProposalSubmission } from "./use-proposal-submission";

// Same limits as the backend (`derbe-agent/src/dto.rs`), which enforces them.
export const AGENT_LIMITS = { messages: 20, messageChars: 2000 } as const;

/** A message, with what it proposed and the request saved once the user confirmed. */
export interface AssistantTurn extends AgentMessage {
  proposal: AgentProposal | null;
  savedRequestId: number | null;
}

const turn = (
  role: AgentMessage["role"],
  content: string,
  proposal: AgentProposal | null = null,
): AssistantTurn => ({ role, content, proposal, savedRequestId: null });

/** The conversation and the proposals made in it. */
export function useLeaveAssistant(employeeUnid: string) {
  const [draft, setDraft] = useState("");
  const [turns, setTurns] = useState<AssistantTurn[]>([]);
  const submission = useProposalSubmission(employeeUnid, (index, requestId) => {
    setTurns((current) =>
      current.map((item, position) =>
        position === index ? { ...item, savedRequestId: requestId } : item,
      ),
    );
  });

  const chat = useMutation({
    mutationFn: (history: AssistantTurn[]) =>
      sendAgentMessage({
        messages: history
          .slice(-AGENT_LIMITS.messages)
          .map(({ role, content }) => ({ role, content })),
      }),
    onSuccess: (answer, history) => {
      setTurns([...history, turn("assistant", answer.reply, answer.proposal)]);
    },
    // Give the message back so it can be resent, unless something new was typed.
    onError: (_error, history) => {
      setDraft((current) => current || (history.at(-1)?.content ?? ""));
    },
  });

  // Not while a proposal is being saved: the new message would supersede it midway.
  const isBusy = chat.isPending || submission.isPending;
  const canSend = draft.trim() !== "" && !isBusy;

  function send(text = draft) {
    const content = text.trim();
    if (!content || isBusy) return;
    submission.reset();
    setDraft("");
    chat.mutate([...turns, turn("user", content)]);
  }

  function reset() {
    setTurns([]);
    setDraft("");
    chat.reset();
    submission.reset();
  }

  return {
    draft,
    setDraft,
    turns: chat.isPending ? chat.variables : turns,
    isThinking: chat.isPending,
    error: chat.error,
    submission,
    canSend,
    send,
    canReset: !isBusy && (turns.length > 0 || chat.isError),
    reset,
  };
}
