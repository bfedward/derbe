import { useQuery } from "@tanstack/react-query";
import type { ReactNode } from "react";
import { Link } from "react-router-dom";
import { leaveRequestQueryOptions, leaveTypesQueryOptions } from "@/api";
import type { AgentProposal } from "@/bindings/AgentProposal";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardFooter,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { halfDaySelection, leaveDuration } from "@/features/leave/leave-requests";
import { formatDate } from "@/lib/dates";
import { ROUTES } from "@/routes";
import { blockedReason, type StatusProposal } from "../status-change";

const COPY = {
  create: {
    confirm: "Confirm request",
    pending: "Submitting...",
    done: "Request submitted. View it",
    variant: "default",
  },
  cancel: {
    confirm: "Cancel this leave",
    pending: "Cancelling...",
    done: "Request cancelled. View it",
    variant: "destructive",
  },
  Accepted: {
    confirm: "Accept leave",
    pending: "Accepting...",
    done: "Request accepted. View it",
    variant: "default",
  },
  Rejected: {
    confirm: "Reject leave",
    pending: "Rejecting...",
    done: "Request rejected. View it",
    variant: "destructive",
  },
  MoreInfoReq: {
    confirm: "Ask for more info",
    pending: "Sending...",
    done: "More information requested. View it",
    variant: "outline",
  },
} as const;

interface ProposalCardProps {
  proposal: AgentProposal;
  /** Set once the user confirmed and the app saved it. */
  savedRequestId: number | null;
  /** Only the newest proposal can be confirmed: older ones were replaced. */
  isLatest: boolean;
  isPending: boolean;
  error: Error | null;
  /** Files waiting in the chat: a new request takes them. */
  fileNames: string[];
  failedUploads: string[];
  onConfirm: () => void;
  onNavigate: () => void;
}

/** Nothing changes until the user presses the button. */
export function ProposalCard(props: ProposalCardProps) {
  return props.proposal.action === "create" ? (
    <CreateCard {...props} proposal={props.proposal} />
  ) : (
    <StoredRequestCard {...props} proposal={props.proposal} />
  );
}

type CardOf<Proposal extends AgentProposal> = ProposalCardProps & {
  proposal: Proposal;
};

function CreateCard(props: CardOf<Extract<AgentProposal, { action: "create" }>>) {
  const { proposal } = props;
  const { data: leaveTypes = [] } = useQuery(leaveTypesQueryOptions());
  const { date_from, date_to } = proposal.values;
  const leaveType = leaveTypes.find((type) => type.id === proposal.leave_type_id);

  return (
    <CardShell
      {...props}
      title={leaveType?.name ?? "Leave request"}
      dateFrom={date_from}
      dateTo={date_to}
      days={leaveDuration(date_from, date_to, halfDaySelection(proposal.values))}
      notes={proposal.notes}
      attaching={
        props.isLatest && props.savedRequestId === null ? props.fileNames : undefined
      }
    />
  );
}

/** Shows the request as stored, so the user sees exactly what will change. */
function StoredRequestCard(props: CardOf<StatusProposal>) {
  const { proposal } = props;
  const { data: request, error } = useQuery(
    leaveRequestQueryOptions(proposal.leave_request_id),
  );
  if (!request) {
    return (
      <p className="text-xs text-muted-foreground">
        {error ? error.message : "Loading the request..."}
      </p>
    );
  }

  return (
    <CardShell
      {...props}
      title={
        proposal.action === "cancel"
          ? `Cancel: ${request.leave_type}`
          : `${request.employee_name}: ${request.leave_type}`
      }
      dateFrom={request.date_from}
      dateTo={request.date_to}
      days={request.total_duration}
      notes={request.notes}
      blockedReason={blockedReason(proposal, request)}
    />
  );
}

type CardShellProps = ProposalCardProps & {
  title: string;
  dateFrom: string;
  dateTo: string;
  days: number;
  notes: string | null;
  blockedReason?: string;
  attaching?: string[];
};

function CardShell({
  proposal,
  savedRequestId,
  isLatest,
  isPending,
  error,
  onConfirm,
  onNavigate,
  title,
  dateFrom,
  dateTo,
  days,
  notes,
  blockedReason,
  attaching,
  failedUploads,
}: CardShellProps) {
  const copy = COPY[proposal.action === "decide" ? proposal.decision : proposal.action];
  const note = (text: string): ReactNode => (
    <span className="text-xs text-muted-foreground">{text}</span>
  );

  function footer() {
    if (savedRequestId !== null) {
      return (
        <Link
          className="underline"
          to={ROUTES.leaveRequest(savedRequestId)}
          onClick={onNavigate}
        >
          {copy.done}
        </Link>
      );
    }
    if (blockedReason) return note(blockedReason);
    if (!isLatest) return note("Not confirmed.");
    return (
      <Button disabled={isPending} onClick={onConfirm} variant={copy.variant}>
        {isPending ? copy.pending : copy.confirm}
      </Button>
    );
  }

  return (
    <Card className="shrink-0">
      <CardHeader>
        <CardTitle>{title}</CardTitle>
      </CardHeader>
      <CardContent className="space-y-1">
        <p>
          {formatDate(dateFrom)}
          {dateTo !== dateFrom && ` to ${formatDate(dateTo)}`} ({days}{" "}
          {days === 1 ? "day" : "days"})
        </p>
        {notes && <p className="text-muted-foreground">{notes}</p>}
        {attaching && attaching.length > 0 && (
          <p className="wrap-break-word text-muted-foreground">
            Attaching: {attaching.join(", ")}
          </p>
        )}
        {failedUploads.length > 0 && (
          <div role="alert" className="text-destructive">
            {failedUploads.map((failure) => (
              <p key={failure}>{failure}</p>
            ))}
            <p>You can add it from the request page.</p>
          </div>
        )}
        {error && (
          <p role="alert" className="text-destructive">
            {error.message}
          </p>
        )}
      </CardContent>
      <CardFooter>{footer()}</CardFooter>
    </Card>
  );
}
