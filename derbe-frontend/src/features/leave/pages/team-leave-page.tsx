import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { Link } from "react-router-dom";
import { teamLeavePageQueryOptions } from "@/api";
import {
  type DateRange,
  DateRangeFilter,
  NO_DATES,
} from "@/components/date-range-filter";
import { PageControls } from "@/components/list-controls";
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
import { usePagedList } from "@/hooks/use-paged-list";
import { formatDate } from "@/lib/dates";
import { ROUTES } from "@/routes";

export function TeamLeavePage() {
  const pages = usePagedList();
  const [dates, setDates] = useState<DateRange>(NO_DATES);
  const query = useQuery(
    teamLeavePageQueryOptions({
      after: pages.after ?? null,
      limit: null,
      date_from: dates.from || null,
      date_to: dates.to || null,
    }),
  );
  const isFiltered = dates.from !== "" || dates.to !== "";

  return (
    <>
      <PageHeading title="Team Leave" />
      <div className="mb-4 flex flex-wrap items-center gap-3">
        <DateRangeFilter
          value={dates}
          onChange={(next) => {
            setDates(next);
            pages.restart();
          }}
        />
        {isFiltered && (
          <Button
            variant="ghost"
            size="sm"
            onClick={() => {
              setDates(NO_DATES);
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
                <TableHead>Employee</TableHead>
                <TableHead>Leave Type</TableHead>
                <TableHead>Date From</TableHead>
                <TableHead>Date To</TableHead>
                <TableHead>Total Duration</TableHead>
                <TableHead>Requested</TableHead>
                <TableHead />
              </TableRow>
            </TableHeader>
            <TableBody>
              {query.data.rows.map((leave) => (
                <TableRow key={leave.leave_request_id}>
                  <TableCell className="font-medium">{leave.employee_name}</TableCell>
                  <TableCell>{leave.leave_type}</TableCell>
                  <TableCell>{formatDate(leave.date_from)}</TableCell>
                  <TableCell>{formatDate(leave.date_to)}</TableCell>
                  <TableCell>{leave.total_duration}</TableCell>
                  <TableCell>{formatDate(leave.date_requested)}</TableCell>
                  <TableCell>
                    <Button size="sm" variant="secondary" asChild>
                      <Link to={ROUTES.leaveRequest(leave.leave_request_id)}>Review</Link>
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
                  ? "No requests waiting in these dates."
                  : "No leave requests waiting for a decision."}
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
