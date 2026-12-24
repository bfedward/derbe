import { useQuery } from "@tanstack/react-query";
import { Eye, Plus } from "lucide-react";
import { useState } from "react";
import { Link } from "react-router-dom";
import { myLeavePageQueryOptions } from "@/api";
import type { LeaveStatus } from "@/bindings/LeaveStatus";
import {
  type DateRange,
  DateRangeFilter,
  NO_DATES,
} from "@/components/date-range-filter";
import { PageControls } from "@/components/list-controls";
import { MultiSelectFilter } from "@/components/multi-select-filter";
import { PageHeading } from "@/components/page-heading";
import { QueryMessage } from "@/components/query-message";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import { LeaveStatusBadge } from "@/features/leave/components/leave-status-badge";
import { LEAVE_STATUS_LABELS } from "@/features/leave/constants";
import { usePagedList } from "@/hooks/use-paged-list";
import { formatDate } from "@/lib/dates";
import { ROUTES } from "@/routes";

const STATUS_OPTIONS = (Object.keys(LEAVE_STATUS_LABELS) as LeaveStatus[]).map(
  (status) => ({
    value: status,
    label: LEAVE_STATUS_LABELS[status],
  }),
);

export function MyLeavePage() {
  const pages = usePagedList();
  const [dates, setDates] = useState<DateRange>(NO_DATES);
  const [statuses, setStatuses] = useState<LeaveStatus[]>([]);
  const query = useQuery(
    myLeavePageQueryOptions({
      after: pages.after ?? null,
      limit: null,
      date_from: dates.from || null,
      date_to: dates.to || null,
      status: statuses,
    }),
  );
  const isFiltered = dates.from !== "" || dates.to !== "" || statuses.length > 0;

  return (
    <>
      <PageHeading
        title="My Leave"
        action={
          <Button asChild>
            <Link to={ROUTES.newLeaveRequest}>
              <Plus />
              Request Days Off
            </Link>
          </Button>
        }
      />
      <div className="mb-4 flex flex-wrap items-center gap-3">
        <DateRangeFilter
          value={dates}
          onChange={(next) => {
            setDates(next);
            pages.restart();
          }}
        />
        <MultiSelectFilter
          label="Status"
          options={STATUS_OPTIONS}
          selected={statuses}
          onChange={(next) => {
            setStatuses(next);
            pages.restart();
          }}
        />
        {isFiltered && (
          <Button
            variant="ghost"
            size="sm"
            onClick={() => {
              setDates(NO_DATES);
              setStatuses([]);
              pages.restart();
            }}
          >
            Clear filters
          </Button>
        )}
      </div>
      {query.isPending || query.isError ? (
        <QueryMessage error={query.error} />
      ) : (
        <Card>
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Leave Type</TableHead>
                <TableHead>Status</TableHead>
                <TableHead>Date From</TableHead>
                <TableHead>Date To</TableHead>
                <TableHead>Total Duration</TableHead>
                <TableHead />
              </TableRow>
            </TableHeader>
            <TableBody>
              {query.data.rows.map((leave) => (
                <TableRow key={leave.leave_request_id}>
                  <TableCell className="font-medium">{leave.leave_type}</TableCell>
                  <TableCell>
                    <LeaveStatusBadge status={leave.leave_status} />
                  </TableCell>
                  <TableCell>{formatDate(leave.date_from)}</TableCell>
                  <TableCell>{formatDate(leave.date_to)}</TableCell>
                  <TableCell>{leave.total_duration}</TableCell>
                  <TableCell>
                    <Button
                      size="icon"
                      variant="ghost"
                      aria-label="View leave request"
                      asChild
                    >
                      <Link to={ROUTES.leaveRequest(leave.leave_request_id)}>
                        <Eye />
                      </Link>
                    </Button>
                  </TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
          {query.data.rows.length === 0 && (
            <CardContent>
              <p className="text-sm text-muted-foreground">
                {isFiltered
                  ? "No leave matches these filters."
                  : "No leave requests yet."}
              </p>
            </CardContent>
          )}
          <PageControls
            pageNumber={pages.pageNumber}
            hasPrevious={pages.hasPrevious}
            nextCursor={query.data.next_cursor}
            isLoading={query.isPlaceholderData}
            onPrevious={pages.previous}
            onNext={pages.next}
          />
        </Card>
      )}
    </>
  );
}
