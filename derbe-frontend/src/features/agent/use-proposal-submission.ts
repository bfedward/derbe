import { type QueryClient, useMutation, useQueryClient } from "@tanstack/react-query";
import { useRef } from "react";
import {
  addLeaveAttachment,
  createLeaveRequest,
  leaveRequestQueryOptions,
  updateLeaveRequestStatus,
} from "@/api";
import type { AgentProposal } from "@/bindings/AgentProposal";
import { derbeKeys } from "@/query-keys";
import { blockedReason, type StatusProposal, targetStatus } from "./status-change";
import type { StagedFile } from "./use-staged-files";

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

/**
 * Files can only be attached to a request that exists. A failed upload does not undo
 * the request, so it is reported instead of thrown.
 */
async function attach(requestId: number, files: StagedFile[]) {
  const failed: string[] = [];
  for (const { file } of files) {
    try {
      await addLeaveAttachment(requestId, file);
    } catch (error) {
      const reason = error instanceof Error ? error.message : "Upload failed.";
      failed.push(`"${file.name}" was not attached: ${reason}`);
    }
  }
  return failed;
}

interface Confirmation {
  index: number;
  proposal: AgentProposal;
  /** Attached to a new request only. */
  files: StagedFile[];
}

export interface Saved {
  index: number;
  requestId: number;
  sentFileIds: string[];
  failedUploads: string[];
}

/**
 * Applies a confirmed proposal through the same endpoints as the rest of the app.
 *
 * Owned by the assistant, not the card: the card unmounts when the panel closes, and a
 * confirmed proposal must never come back as one still waiting to be confirmed.
 */
export function useProposalSubmission(
  employeeUnid: string,
  onSaved: (saved: Saved) => void,
) {
  const queryClient = useQueryClient();
  // `isPending` only updates on a later tick, too late to stop a double click.
  const sending = useRef(false);
  const mutation = useMutation({
    mutationFn: async ({ proposal, files }: Confirmation) => {
      if (proposal.action !== "create") {
        const changed = await changeStatus(queryClient, proposal);
        return { id: changed.id, sentFileIds: [], failedUploads: [] };
      }
      const { action: _, ...request } = proposal;
      const created = await createLeaveRequest({
        ...request,
        employee_unid: employeeUnid,
        leave_status: "Pending",
        date_requested: new Date().toISOString(),
        date_finalised: null,
      });
      return {
        id: created.id,
        sentFileIds: files.map(({ id }) => id),
        failedUploads: await attach(created.id, files),
      };
    },
    onSuccess: async (saved, { index }) => {
      const { id: requestId, sentFileIds, failedUploads } = saved;
      onSaved({ index, requestId, sentFileIds, failedUploads });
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

  function confirm(index: number, proposal: AgentProposal, files: StagedFile[]) {
    if (sending.current) return;
    sending.current = true;
    mutation.mutate({ index, proposal, files });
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
