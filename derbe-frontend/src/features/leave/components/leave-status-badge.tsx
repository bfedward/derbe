import type { LeaveStatus } from "@/bindings/LeaveStatus";
import { Badge } from "@/components/ui/badge";
import { LEAVE_STATUS_LABELS } from "@/features/leave/constants";

const LEAVE_STATUS_VARIANTS = {
  Accepted: "accepted",
  Pending: "pending",
  MoreInfoReq: "pending",
  Cancelled: "rejected",
  Rejected: "rejected",
} satisfies Record<LeaveStatus, "accepted" | "pending" | "rejected">;

export function LeaveStatusBadge({ status }: { status: LeaveStatus }) {
  return (
    <Badge variant={LEAVE_STATUS_VARIANTS[status]}>{LEAVE_STATUS_LABELS[status]}</Badge>
  );
}
