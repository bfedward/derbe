import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { format } from "date-fns";
import { useState } from "react";
import { useNavigate, useParams } from "react-router-dom";

import { leaveRequestQueryOptions, updateLeaveRequestStatus } from "@/api";
import type { LeaveRequestDetailsResponse } from "@/bindings/LeaveRequestDetailsResponse";
import type { LeaveStatus } from "@/bindings/LeaveStatus";
import { Detail } from "@/components/detail";
import { PageHeading } from "@/components/page-heading";
import { ErrorAlert, QueryMessage } from "@/components/query-message";
import { Alert, AlertDescription } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { LeaveStatusBadge } from "@/features/leave/components/leave-status-badge";
import {
  HALF_DAY_OPTIONS,
  SINGLE_DAY_HALF_DAY_OPTIONS,
} from "@/features/leave/constants";
import { halfDaySelection } from "@/features/leave/leave-requests";
import { formatDate, parseLocalDate } from "@/lib/dates";
import { useFlashMessage } from "@/lib/flash-message";
import { derbeKeys } from "@/query-keys";
import { ROUTES } from "@/routes";
import { LeaveRequestAttachments } from "../components/leave-request-attachments";

function formatDateRange(dateFrom: string, dateTo: string) {
  const from = format(parseLocalDate(dateFrom), "dd/MM/yyyy");
  return dateFrom === dateTo
    ? from
    : `${from} – ${format(parseLocalDate(dateTo), "dd/MM/yyyy")}`;
}

/** The label shown when the request was made, e.g. "Half day" for a single half day. */
function halfDayLabel(request: LeaveRequestDetailsResponse) {
  const selection = halfDaySelection(request);
  const options =
    request.date_from === request.date_to
      ? SINGLE_DAY_HALF_DAY_OPTIONS
      : HALF_DAY_OPTIONS;
  return (
    options.find((option) => option.value === selection)?.label ??
    HALF_DAY_OPTIONS.find((option) => option.value === selection)?.label ??
    selection
  );
}

export function LeaveRequestProfilePage() {
  const { id } = useParams();
  const requestId = Number(id);
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const [confirmingCancel, setConfirmingCancel] = useState(false);
  // Set by the leave request form when some of its files couldn't be attached.
  const flashMessage = useFlashMessage();

  const query = useQuery({
    ...leaveRequestQueryOptions(requestId),
    enabled: Number.isInteger(requestId) && requestId > 0,
  });

  const statusMutation = useMutation({
    mutationFn: (status: LeaveStatus) =>
      // Keep the employee's notes as they are. The status endpoint overwrites `notes`.
      updateLeaveRequestStatus(requestId, {
        leave_status: status,
        notes: query.data?.notes ?? null,
      }),
    onSuccess: async () => {
      await queryClient.invalidateQueries({
        queryKey: derbeKeys.leaveRequest(requestId),
      });
      await queryClient.invalidateQueries({ queryKey: derbeKeys.myLeaveAll() });
      await queryClient.invalidateQueries({ queryKey: derbeKeys.teamLeave() });
      navigate(request.can_decide ? ROUTES.teamLeave : ROUTES.myLeave);
    },
  });

  if (!Number.isInteger(requestId) || requestId <= 0) {
    return <QueryMessage empty="Leave request not found." />;
  }
  if (query.isPending || query.isError) return <QueryMessage error={query.error} />;

  const request = query.data;
  const busy = statusMutation.isPending;

  return (
    <>
      <PageHeading
        title="Leave Request Details"
        description={`${request.leave_type} Request`}
      />
      <Card>
        <CardContent className="grid max-w-2xl gap-6 pt-6">
          {flashMessage && (
            <Alert>
              <AlertDescription className="whitespace-pre-line">
                {flashMessage}
              </AlertDescription>
            </Alert>
          )}
          <dl className="grid gap-5 sm:grid-cols-2">
            <Detail label="Employee">{request.employee_name}</Detail>
            <Detail label="Status">
              <LeaveStatusBadge status={request.leave_status} />
            </Detail>
            <Detail label="Leave type">{request.leave_type}</Detail>
            <Detail label="Date range">
              {formatDateRange(request.date_from, request.date_to)}
            </Detail>
            <Detail label="Half day options">{halfDayLabel(request)}</Detail>
            <Detail label="Requested duration">
              {request.total_duration} {request.total_duration === 1 ? "day" : "days"}
            </Detail>
            <div className="sm:col-span-2">
              <Detail label="Notes">
                {request.notes ? (
                  <span className="whitespace-pre-wrap">{request.notes}</span>
                ) : (
                  <span className="text-muted-foreground">None</span>
                )}
              </Detail>
            </div>
          </dl>

          <LeaveRequestAttachments request={request} />

          <p className="text-sm text-muted-foreground">
            Requested {formatDate(request.date_requested.slice(0, 10))}
            {request.date_finalised
              ? ` · Finalised ${formatDate(request.date_finalised.slice(0, 10))}`
              : ""}
          </p>

          {statusMutation.error && <ErrorAlert error={statusMutation.error} />}

          <div className="flex flex-wrap items-center gap-2 border-t pt-4">
            <Button
              type="button"
              variant="secondary"
              onClick={() =>
                navigate(request.can_decide ? ROUTES.teamLeave : ROUTES.myLeave)
              }
            >
              Back
            </Button>

            {request.can_cancel &&
              (confirmingCancel ? (
                <>
                  <span className="text-sm">Cancel this leave request?</span>
                  <Button
                    type="button"
                    variant="destructive"
                    disabled={busy}
                    onClick={() => statusMutation.mutate("Cancelled")}
                  >
                    {busy ? "Cancelling…" : "Yes, cancel it"}
                  </Button>
                  <Button
                    type="button"
                    variant="outline"
                    disabled={busy}
                    onClick={() => setConfirmingCancel(false)}
                  >
                    Keep it
                  </Button>
                </>
              ) : (
                <Button
                  type="button"
                  variant="destructive"
                  onClick={() => setConfirmingCancel(true)}
                >
                  Cancel request
                </Button>
              ))}
            {request.can_resubmit && !confirmingCancel && (
              <Button
                type="button"
                className="ml-auto"
                disabled={busy}
                onClick={() => statusMutation.mutate("Pending")}
              >
                {busy ? "Re-submitting…" : "Re-submit"}
              </Button>
            )}

            {request.can_decide && (
              <div className="ml-auto flex flex-wrap gap-2">
                {request.leave_status === "Pending" && (
                  <Button
                    type="button"
                    variant="outline"
                    disabled={busy}
                    onClick={() => statusMutation.mutate("MoreInfoReq")}
                  >
                    More Info Required
                  </Button>
                )}
                <Button
                  type="button"
                  variant="destructive"
                  disabled={busy}
                  onClick={() => statusMutation.mutate("Rejected")}
                >
                  Reject
                </Button>
                <Button
                  type="button"
                  disabled={busy}
                  onClick={() => statusMutation.mutate("Accepted")}
                >
                  Accept
                </Button>
              </div>
            )}
          </div>
        </CardContent>
      </Card>
    </>
  );
}
