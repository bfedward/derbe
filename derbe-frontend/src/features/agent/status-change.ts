import type { AgentProposal } from "@/bindings/AgentProposal";
import type { LeaveRequestDetailsResponse } from "@/bindings/LeaveRequestDetailsResponse";
import type { LeaveStatus } from "@/bindings/LeaveStatus";

/** A proposal that changes the status of a request that already exists. */
export type StatusProposal = Exclude<AgentProposal, { action: "create" }>;

export const targetStatus = (proposal: StatusProposal): LeaveStatus =>
  proposal.action === "cancel" ? "Cancelled" : proposal.decision;

/**
 * Why the change is not possible now, from what the server says about the stored request.
 * The server checks again when the change is sent.
 */
export function blockedReason(
  proposal: StatusProposal,
  request: LeaveRequestDetailsResponse,
): string | undefined {
  if (proposal.action === "cancel") {
    return request.can_cancel ? undefined : "This request can no longer be cancelled.";
  }
  if (!request.can_decide) return "You cannot decide this request.";
  if (proposal.decision === "MoreInfoReq" && request.leave_status !== "Pending") {
    return "More information was already asked for.";
  }
  return undefined;
}
