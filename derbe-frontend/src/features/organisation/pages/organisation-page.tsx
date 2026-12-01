import { useQuery } from "@tanstack/react-query";
import { Plus } from "lucide-react";
import { Link } from "react-router-dom";
import {
  currentUserQueryOptions,
  divisionsQueryOptions,
  employeesQueryOptions,
  locationsQueryOptions,
} from "@/api";
import type { EmployeeResponse } from "@/bindings/EmployeeResponse";
import { EmployeeRole } from "@/bindings/EmployeeRole";
import { OrganisationChart } from "@/components/my-components/organisation-chart";
import { PageHeading } from "@/components/page-heading";
import { QueryMessage } from "@/components/query-message";
import { Alert, AlertDescription } from "@/components/ui/alert";
import { Avatar, AvatarFallback } from "@/components/ui/avatar";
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
import { useFlashMessage } from "@/lib/flash-message";
import { ROUTES } from "@/routes";

export function OrganisationPage() {
  const { data: currentUser } = useQuery(currentUserQueryOptions());
  const isAdminOrManager =
    currentUser?.role === EmployeeRole.Admin ||
    currentUser?.role === EmployeeRole.Manager;
  const canCreateEmployees = isAdminOrManager; // EmployeePermission::Create
  const canOpen = (employee: EmployeeResponse) => canOpenEmployee(currentUser, employee);
  const message = useFlashMessage();

  const employeesQuery = useQuery(employeesQueryOptions());
  const divisionsQuery = useQuery(divisionsQueryOptions());
  const locationsQuery = useQuery(locationsQueryOptions());
  const error = employeesQuery.error ?? divisionsQuery.error ?? locationsQuery.error;
  const pending =
    employeesQuery.isPending || divisionsQuery.isPending || locationsQuery.isPending;
  const employees = employeesQuery.data ?? [];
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
      {pending || error ? (
        <QueryMessage error={error} />
      ) : (
        <Tabs defaultValue="list" className="space-y-4">
          <TabsList aria-label="Organisation views">
            <TabsTrigger value="list">List</TabsTrigger>
            <TabsTrigger value="chart">Organisation Chart</TabsTrigger>
          </TabsList>
          <TabsContent value="list">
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
                  {employees.map((employee) => {
                    const initials = `${employee.first_name[0] ?? ""}${employee.last_name[0] ?? ""}`;
                    const manager = employees.find(
                      (candidate) => candidate.employee_unid === employee.manager_unid,
                    );
                    const division = divisionsQuery.data?.find(
                      (candidate) => candidate.id === employee.division_id,
                    );
                    const location = locationsQuery.data?.find(
                      (candidate) => candidate.id === employee.location_id,
                    );
                    return (
                      <TableRow key={employee.employee_unid}>
                        <TableCell className="font-medium">
                          <div className="flex items-center gap-3">
                            <Avatar className="size-8">
                              <AvatarFallback className="text-xs">
                                {initials}
                              </AvatarFallback>
                            </Avatar>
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
                        <TableCell>
                          {manager
                            ? `${manager.first_name} ${manager.last_name}`
                            : EMPTY_VALUE}
                        </TableCell>
                        <TableCell>{employee.employment_type}</TableCell>
                        <TableCell>{division?.name ?? EMPTY_VALUE}</TableCell>
                        <TableCell>{location?.name ?? EMPTY_VALUE}</TableCell>
                      </TableRow>
                    );
                  })}
                </TableBody>
              </Table>
              {employees.length === 0 && (
                <CardContent>
                  <p className="text-sm text-muted-foreground">No employees yet.</p>
                </CardContent>
              )}
            </Card>
          </TabsContent>
          <TabsContent value="chart">
            <OrganisationChart employees={employees} canOpen={canOpen} />
          </TabsContent>
        </Tabs>
      )}
    </>
  );
}
