import { type QueryClient, useMutation, useQueryClient } from "@tanstack/react-query";
import { useRef } from "react";
import {
  createLeaveRequest,
  leaveRequestQueryOptions,
  updateLeaveRequestStatus,
} from "@/api";
import type { AgentProposal } from "@/bindings/AgentProposal";
import { derbeKeys } from "@/query-keys";
import { blockedReason, type StatusProposal, targetStatus } from "./status-change";

async function changeStatus(queryClient: QueryClient, proposal: StatusProposal) {
  const id = proposal.leave_request_id;
  // Read it again: it may have changed since the card was shown, and the status
  // endpoint overwrites `notes`.
  const current = await queryClient.fetchQuery({
    ...leaveRequestQueryOptions(id),
    staleTime: 0,
  });
  const reason = blockedReason(proposal, current);
  if (reason) throw new Error(reason);
  return updateLeaveRequestStatus(id, {
    leave_status: targetStatus(proposal),
    notes: current.notes,
  });
}

interface Confirmation {
  index: number;
  proposal: AgentProposal;
}

/**
 * Applies a confirmed proposal through the same endpoints as the rest of the app.
 *
 * Owned by the assistant, not the card: the card unmounts when the panel closes, and a
 * confirmed proposal must never come back as one still waiting to be confirmed.
 */
export function useProposalSubmission(
  employeeUnid: string,
  onSaved: (index: number, requestId: number) => void,
) {
  const queryClient = useQueryClient();
  // `isPending` only updates on a later tick, too late to stop a double click.
  const sending = useRef(false);
  const mutation = useMutation({
    mutationFn: ({ proposal }: Confirmation) => {
      if (proposal.action !== "create") return changeStatus(queryClient, proposal);
      const { action: _, ...request } = proposal;
      return createLeaveRequest({
        ...request,
        employee_unid: employeeUnid,
        leave_status: "Pending",
        date_requested: new Date().toISOString(),
        date_finalised: null,
      });
    },
    onSuccess: async (saved, { index }) => {
      onSaved(index, saved.id);
      await queryClient.invalidateQueries({
        queryKey: derbeKeys.leaveRequest(saved.id),
      });
      await queryClient.invalidateQueries({ queryKey: derbeKeys.myLeaveAll() });
      await queryClient.invalidateQueries({ queryKey: derbeKeys.teamLeave() });
      await queryClient.invalidateQueries({ queryKey: derbeKeys.allLeaveAll() });
    },
    onSettled: () => {
      sending.current = false;
    },
  });

  function confirm(index: number, proposal: AgentProposal) {
    if (sending.current) return;
    sending.current = true;
    mutation.mutate({ index, proposal });
  }

  return {
    confirm,
    reset: mutation.reset,
    isPending: mutation.isPending,
    /** The state of the confirmation made from one message. */
    stateOf: (index: number) => {
      const isTarget = mutation.variables?.index === index;
      return {
        isPending: isTarget && mutation.isPending,
        error: isTarget ? mutation.error : null,
      };
    },
  };
}
