import { useQuery } from "@tanstack/react-query";
import { cn } from "cn";
import { ArrowLeft, ArrowRight } from "lucide-react";
import { useState } from "react";
import {
  type AllLeaveFilters,
  allLeaveQueryOptions,
  divisionsQueryOptions,
  locationsQueryOptions,
  NO_ALL_LEAVE_FILTERS,
} from "@/api";
import { MultiSelectFilter } from "@/components/multi-select-filter";
import { PageHeading } from "@/components/page-heading";
import { QueryMessage } from "@/components/query-message";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { daysInMonth, monthOffset, parseLocalDate } from "@/lib/dates";

export function AllLeavePage() {
  const [currentMonth, setCurrentMonth] = useState(() => ({
    year: new Date().getFullYear(),
    month: new Date().getMonth(),
  }));
  const [filters, setFilters] = useState<AllLeaveFilters>(NO_ALL_LEAVE_FILTERS);
  const divisions = useQuery(divisionsQueryOptions());
  const locations = useQuery(locationsQueryOptions());
  const query = useQuery(
    allLeaveQueryOptions(currentMonth.year, currentMonth.month, filters),
  );
  const isFiltered = filters.divisionIds.length > 0 || filters.locationIds.length > 0;
  const dayCount = daysInMonth(currentMonth.year, currentMonth.month);
  const monthLabel = new Intl.DateTimeFormat("en-GB", {
    month: "long",
    year: "numeric",
  }).format(new Date(currentMonth.year, currentMonth.month, 1));

  function changeMonth(offset: number) {
    setCurrentMonth((month) => monthOffset(month.year, month.month, offset));
  }

  return (
    <>
      <PageHeading
        title="All Leave"
        description="Team leave calendar."
        action={
          <div className="flex items-center gap-2">
            <Button
              size="icon"
              variant="outline"
              aria-label="Previous month"
              onClick={() => changeMonth(-1)}
            >
              <ArrowLeft />
            </Button>
            <span className="min-w-36 text-center font-medium">{monthLabel}</span>
            <Button
              size="icon"
              variant="outline"
              aria-label="Next month"
              onClick={() => changeMonth(1)}
            >
              <ArrowRight />
            </Button>
          </div>
        }
      />
      <div className="mb-4 flex flex-wrap items-center gap-2">
        <MultiSelectFilter
          label="Division"
          options={(divisions.data ?? []).map((division) => ({
            value: division.id,
            label: division.name,
          }))}
          selected={filters.divisionIds}
          onChange={(divisionIds) => setFilters({ ...filters, divisionIds })}
        />
        <MultiSelectFilter
          label="Location"
          options={(locations.data ?? []).map((location) => ({
            value: location.id,
            label: location.name,
          }))}
          selected={filters.locationIds}
          onChange={(locationIds) => setFilters({ ...filters, locationIds })}
        />
        {isFiltered && (
          <Button
            variant="ghost"
            size="sm"
            onClick={() => setFilters(NO_ALL_LEAVE_FILTERS)}
          >
            Clear filters
          </Button>
        )}
      </div>
      {query.isPending || query.isError ? (
        <QueryMessage error={query.error} />
      ) : (
        <Card className={cn("overflow-hidden", query.isPlaceholderData && "opacity-60")}>
          <div className="overflow-x-auto">
            <div className="min-w-max">
              <div
                className="grid border-b bg-muted/60"
                style={{
                  gridTemplateColumns: `12rem repeat(${dayCount}, minmax(2rem, 1fr))`,
                }}
              >
                <div className="sticky left-0 z-10 bg-card px-3 py-2 text-sm font-medium">
                  Employee
                </div>
                {Array.from({ length: dayCount }, (_, index) => index + 1).map((day) => (
                  <div
                    key={day}
                    className="px-1 py-2 text-center text-xs text-muted-foreground"
                  >
                    {day}
                  </div>
                ))}
              </div>
              {query.data.map((employee) => (
                <div
                  key={employee.employee_unid}
                  className="grid border-b last:border-b-0"
                  style={{
                    gridTemplateColumns: `12rem repeat(${dayCount}, minmax(2rem, 1fr))`,
                  }}
                >
                  <div className="sticky left-0 z-10 row-span-2 flex items-center border-r bg-card px-3 py-2 text-sm font-medium">
                    {employee.employee_name}
                  </div>
                  {(["upper", "lower"] as const).map((row) =>
                    Array.from({ length: dayCount }, (_, index) => index + 1).map(
                      (day) => {
                        const date = new Date(currentMonth.year, currentMonth.month, day);
                        const active = employee.leaves.find((leave) => {
                          const from = parseLocalDate(leave.date_from);
                          const to = parseLocalDate(leave.date_to);
                          return date >= from && date <= to;
                        });
                        const from = active && parseLocalDate(active.date_from);
                        const to = active && parseLocalDate(active.date_to);
                        const half =
                          active &&
                          ((active.first_day_half &&
                            date.getTime() === from?.getTime()) ||
                            (active.last_day_half && date.getTime() === to?.getTime()));
                        const visible = active && (!half || (half && row === "lower"));
                        return (
                          <div
                            key={`${row}-${day}`}
                            title={
                              active
                                ? `${active.date_from} to ${active.date_to}`
                                : undefined
                            }
                            className="h-5 border-r border-b last:border-r-0"
                            style={{
                              backgroundColor: visible ? active.colour : undefined,
                            }}
                          />
                        );
                      },
                    ),
                  )}
                </div>
              ))}
            </div>
          </div>
          {query.data.length === 0 && (
            <CardContent>
              <p className="text-sm text-muted-foreground">
                {isFiltered
                  ? "No leave matches these filters this month."
                  : "No leave to show this month."}
              </p>
            </CardContent>
          )}
        </Card>
      )}
    </>
  );
}
