import { useQuery } from "@tanstack/react-query";
import { Plus } from "lucide-react";
import { useState } from "react";
import { Link } from "react-router-dom";
import {
  currentUserQueryOptions,
  divisionsQueryOptions,
  employeesPageQueryOptions,
  employeesQueryOptions,
  locationsQueryOptions,
} from "@/api";
import type { EmployeeResponse } from "@/bindings/EmployeeResponse";
import { EmployeeAvatar } from "@/components/employee-avatar";
import { ListSearch, PageControls } from "@/components/list-controls";
import { MultiSelectFilter } from "@/components/multi-select-filter";
import { OrganisationChart } from "@/components/my-components/organisation-chart";
import { PageHeading } from "@/components/page-heading";
import { QueryMessage } from "@/components/query-message";
import { Alert, AlertDescription } from "@/components/ui/alert";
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
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { canOpenEmployee } from "@/features/employees/access";
import { ROLE_LABELS } from "@/features/employees/constants";
import { EMPTY_VALUE } from "@/features/settings/constants";
import { usePagedList } from "@/hooks/use-paged-list";
import { useFlashMessage } from "@/lib/flash-message";
import { ROUTES } from "@/routes";

type CanOpen = (
  employee: Pick<EmployeeResponse, "employee_unid" | "manager_unid">,
) => boolean;

interface Filters {
  divisionIds: number[];
  locationIds: number[];
  managerUnids: string[];
}

const NO_FILTERS: Filters = { divisionIds: [], locationIds: [], managerUnids: [] };

export function OrganisationPage() {
  const { data: currentUser } = useQuery(currentUserQueryOptions());
  const canCreateEmployees =
    currentUser?.role === "Admin" || currentUser?.role === "Manager"; // EmployeePermission::Create
  const canOpen: CanOpen = (employee) => canOpenEmployee(currentUser, employee);
  const message = useFlashMessage();

  return (
    <>
      <PageHeading
        title="Organisation"
        action={
          canCreateEmployees && (
            <Button asChild>
              <Link to={ROUTES.newEmployee}>
                <Plus />
                Create Employee
              </Link>
            </Button>
          )
        }
      />
      {message && (
        <Alert className="mb-5" role="status">
          <AlertDescription>{message}</AlertDescription>
        </Alert>
      )}
      <Tabs defaultValue="list" className="space-y-4">
        <TabsList aria-label="Organisation views">
          <TabsTrigger value="list">List</TabsTrigger>
          <TabsTrigger value="chart">Organisation Chart</TabsTrigger>
        </TabsList>
        <TabsContent value="list">
          <EmployeeList canOpen={canOpen} />
        </TabsContent>
        <TabsContent value="chart">
          <ChartTab canOpen={canOpen} />
        </TabsContent>
      </Tabs>
    </>
  );
}

function EmployeeList({ canOpen }: { canOpen: CanOpen }) {
  const list = usePagedList<string>();
  const [filters, setFilters] = useState<Filters>(NO_FILTERS);
  // A filter change starts again from the first page, like a new search.
  const changeFilters = (change: Partial<Filters>) => {
    setFilters((current) => ({ ...current, ...change }));
    list.restart();
  };

  const divisions = useQuery(divisionsQueryOptions());
  const locations = useQuery(locationsQueryOptions());
  // The Manager filter's options: anyone who can have reports.
  const everyone = useQuery(employeesQueryOptions());
  const managers = (everyone.data ?? []).filter(
    (employee) => employee.role === "Admin" || employee.role === "Manager",
  );

  const query = useQuery(
    employeesPageQueryOptions({
      after: list.after ?? null,
      limit: null,
      search: list.searchTerm ?? null,
      division_id: filters.divisionIds,
      location_id: filters.locationIds,
      manager_unid: filters.managerUnids,
    }),
  );
  const isFiltered =
    list.search.trim() !== "" ||
    filters.divisionIds.length > 0 ||
    filters.locationIds.length > 0 ||
    filters.managerUnids.length > 0;

  return (
    <>
      <div className="mb-4 flex flex-wrap items-center gap-2">
        <ListSearch
          value={list.search}
          onChange={list.setSearch}
          label="Search by name"
          className="w-full max-w-xs"
        />
        <MultiSelectFilter
          label="Manager"
          options={managers.map((manager) => ({
            value: manager.employee_unid,
            label: `${manager.first_name} ${manager.last_name}`,
          }))}
          selected={filters.managerUnids}
          onChange={(managerUnids) => changeFilters({ managerUnids })}
        />
        <MultiSelectFilter
          label="Division"
          options={(divisions.data ?? []).map((division) => ({
            value: division.id,
            label: division.name,
          }))}
          selected={filters.divisionIds}
          onChange={(divisionIds) => changeFilters({ divisionIds })}
        />
        <MultiSelectFilter
          label="Location"
          options={(locations.data ?? []).map((location) => ({
            value: location.id,
            label: location.name,
          }))}
          selected={filters.locationIds}
          onChange={(locationIds) => changeFilters({ locationIds })}
        />
        {isFiltered && (
          <Button
            variant="ghost"
            size="sm"
            onClick={() => {
              list.setSearch("");
              changeFilters(NO_FILTERS);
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
                <TableHead>Name</TableHead>
                <TableHead>Email</TableHead>
                <TableHead>Job Title</TableHead>
                <TableHead>Role</TableHead>
                <TableHead>Manager</TableHead>
                <TableHead>Employment Type</TableHead>
                <TableHead>Division</TableHead>
                <TableHead>Location</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {query.data.rows.map((employee) => (
                <TableRow key={employee.employee_unid}>
                  <TableCell className="font-medium">
                    <div className="flex items-center gap-3">
                      <EmployeeAvatar
                        firstName={employee.first_name}
                        lastName={employee.last_name}
                        pictureId={employee.profile_picture_id}
                        className="size-8"
                        fallbackClassName="text-xs"
                      />
                      {canOpen(employee) ? (
                        <Link
                          className="text-primary hover:underline"
                          to={ROUTES.employee(employee.employee_unid)}
                        >
                          {employee.first_name} {employee.last_name}
                        </Link>
                      ) : (
                        `${employee.first_name} ${employee.last_name}`
                      )}
                    </div>
                  </TableCell>
                  <TableCell>{employee.email}</TableCell>
                  <TableCell>{employee.job_title}</TableCell>
                  <TableCell>{ROLE_LABELS[employee.role]}</TableCell>
                  <TableCell>{employee.manager_name ?? EMPTY_VALUE}</TableCell>
                  <TableCell>{employee.employment_type}</TableCell>
                  <TableCell>{employee.division}</TableCell>
                  <TableCell>{employee.location}</TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
          {query.data.rows.length === 0 && (
            <CardContent>
              <p className="text-sm text-muted-foreground">
                {isFiltered ? "No employees match these filters." : "No employees yet."}
              </p>
            </CardContent>
          )}
          <PageControls
            pageNumber={list.pageNumber}
            hasPrevious={list.hasPrevious}
            nextCursor={query.data.next_cursor}
            isLoading={query.isPlaceholderData}
            onPrevious={list.previous}
            onNext={list.next}
          />
        </Card>
      )}
    </>
  );
}

function ChartTab({ canOpen }: { canOpen: CanOpen }) {
  const query = useQuery(employeesQueryOptions());
  if (query.isPending || query.isError) return <QueryMessage error={query.error} />;
  return <OrganisationChart employees={query.data} canOpen={canOpen} />;
}
