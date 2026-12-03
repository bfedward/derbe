import { zodResolver } from "@hookform/resolvers/zod";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useForm } from "react-hook-form";
import { useNavigate } from "react-router-dom";
import { z } from "zod";
import {
  createEmployee,
  currentUserQueryOptions,
  divisionsQueryOptions,
  employeeQueryOptions,
  employeesQueryOptions,
  locationsQueryOptions,
  resetEmployeePassword,
  updateEmployee,
} from "@/api";
import type { CurrentUser } from "@/bindings/CurrentUser";
import type { DivisionResponse } from "@/bindings/DivisionResponse";
import type { EmployeeResponse } from "@/bindings/EmployeeResponse";
import type { EmployeeRole } from "@/bindings/EmployeeRole";
import type { LocationResponse } from "@/bindings/LocationResponse";
import { PageHeading } from "@/components/page-heading";
import { ErrorAlert, QueryMessage } from "@/components/query-message";
import { Alert, AlertDescription } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import {
  Form,
  FormControl,
  FormDescription,
  FormItem,
  FormLabel,
  FormMessage,
  FormField as RHFField,
} from "@/components/ui/form";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import {
  CREATABLE_ROLES,
  EMPLOYMENT_TYPES,
  MANAGER_ROLES,
  NONE_OPTION,
  ROLE_LABELS,
} from "@/features/employees/constants";
import { derbeKeys } from "@/query-keys";
import { ROUTES } from "@/routes";
import { ProfilePictureEditor } from "./profile-picture-editor";

const employeeFormSchema = z.object({
  first_name: z.string().trim().min(1, "First name is required."),
  last_name: z.string().trim().min(1, "Last name is required."),
  job_title: z.string().trim().min(1, "Job title is required."),
  division_id: z.number().int().positive("Choose a division."),
  employment_type: z.enum(EMPLOYMENT_TYPES),
  location_id: z.number().int().positive("Choose a location."),
  manager_unid: z.string().trim().nullable(),
  email: z.email("Enter a valid email address."),
  role: z.enum(CREATABLE_ROLES),
});

type EmployeeFormValues = z.infer<typeof employeeFormSchema>;

/** Loads everything the form needs, then mounts it with the employee's values. */
export function EmployeeForm({ employee_unid }: { employee_unid?: string }) {
  const currentUserQuery = useQuery(currentUserQueryOptions());
  const employeeQuery = useQuery(employeeQueryOptions(employee_unid));
  const employeesQuery = useQuery(employeesQueryOptions());
  const divisionsQuery = useQuery(divisionsQueryOptions());
  const locationsQuery = useQuery(locationsQueryOptions());

  const error =
    currentUserQuery.error ??
    employeeQuery.error ??
    employeesQuery.error ??
    divisionsQuery.error ??
    locationsQuery.error;
  if (error) return <QueryMessage error={error} />;
  if (
    !currentUserQuery.data ||
    (employee_unid !== undefined && !employeeQuery.data) ||
    !employeesQuery.data ||
    !divisionsQuery.data ||
    !locationsQuery.data
  ) {
    return <QueryMessage />;
  }

  return (
    <EmployeeFormFields
      key={employee_unid ?? "new"}
      employee={employee_unid === undefined ? undefined : employeeQuery.data}
      currentUser={currentUserQuery.data}
      employees={employeesQuery.data}
      divisions={divisionsQuery.data}
      locations={locationsQuery.data}
    />
  );
}

function defaultValuesFor(
  employee: EmployeeResponse | undefined,
  currentUser: CurrentUser,
): EmployeeFormValues {
  if (employee) {
    return {
      first_name: employee.first_name,
      last_name: employee.last_name,
      job_title: employee.job_title,
      division_id: employee.division_id,
      employment_type: employee.employment_type,
      location_id: employee.location_id,
      manager_unid: employee.manager_unid,
      email: employee.email,
      // Not sent on update. The Role field shows `employee.role` instead.
      role: "RegularUser",
    };
  }
  return {
    first_name: "",
    last_name: "",
    job_title: "",
    division_id: 0,
    employment_type: "Permanent",
    location_id: 0,
    // A manager's new hire always reports to them.
    manager_unid: currentUser.role === "Manager" ? currentUser.unid : null,
    email: "",
    role: "RegularUser",
  };
}

function EmployeeFormFields({
  employee,
  currentUser,
  employees,
  divisions,
  locations,
}: {
  employee: EmployeeResponse | undefined;
  currentUser: CurrentUser;
  employees: EmployeeResponse[];
  divisions: DivisionResponse[];
  locations: LocationResponse[];
}) {
  const isAdmin = currentUser.role === "Admin";
  const isManager = currentUser.role === "Manager";
  const isEditing = employee !== undefined;

  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const form = useForm<EmployeeFormValues>({
    resolver: zodResolver(employeeFormSchema),
    defaultValues: defaultValuesFor(employee, currentUser),
  });

  const saveMutation = useMutation({
    mutationFn: (values: EmployeeFormValues) => {
      if (employee === undefined) return createEmployee(values);
      const { role: _role, ...update } = values;
      return updateEmployee(employee.employee_unid, update);
    },
    onSuccess: async (saved) => {
      await queryClient.invalidateQueries({ queryKey: derbeKeys.employees() });
      await queryClient.invalidateQueries({ queryKey: derbeKeys.employeeDetails() });
      const message = isEditing
        ? `${saved.first_name} ${saved.last_name} has been updated.`
        : `${saved.first_name} ${saved.last_name} has been created. An invitation has been sent to ${saved.email}.`;
      navigate(ROUTES.organisation, { state: { message } });
    },
  });

  // Keep the current manager in the list even if they're no longer an admin or
  // manager, so the dropdown doesn't go blank for older data.
  const currentManagerUnid = employee?.manager_unid ?? null;
  const managerOptions = employees.filter(
    (option) =>
      option.employee_unid !== employee?.employee_unid &&
      ((MANAGER_ROLES as readonly string[]).includes(option.role) ||
        option.employee_unid === currentManagerUnid),
  );

  return (
    <>
      <PageHeading title={isEditing ? "Employee Details" : "New Employee Details"} />
      <Card>
        <CardContent className="pt-6">
          {employee && (
            <div className="mb-6 max-w-2xl border-b pb-6">
              <ProfilePictureEditor
                employeeUnid={employee.employee_unid}
                firstName={employee.first_name}
                lastName={employee.last_name}
                pictureId={employee.profile_picture_id}
              />
            </div>
          )}
          <Form {...form}>
            <form
              className="grid max-w-2xl gap-5"
              autoComplete="off"
              onSubmit={form.handleSubmit((values) => saveMutation.mutate(values))}
            >
              <RHFField
                control={form.control}
                name="first_name"
                render={({ field }) => (
                  <FormItem>
                    <FormLabel>First Name</FormLabel>
                    <FormControl>
                      <Input autoComplete="off" {...field} />
                    </FormControl>
                    <FormMessage />
                  </FormItem>
                )}
              />
              <RHFField
                control={form.control}
                name="last_name"
                render={({ field }) => (
                  <FormItem>
                    <FormLabel>Last Name</FormLabel>
                    <FormControl>
                      <Input autoComplete="off" {...field} />
                    </FormControl>
                    <FormMessage />
                  </FormItem>
                )}
              />
              <RHFField
                control={form.control}
                name="email"
                render={({ field }) => (
                  <FormItem>
                    <FormLabel>Email</FormLabel>
                    <FormControl>
                      <Input type="email" autoComplete="off" {...field} />
                    </FormControl>
                    <FormMessage />
                  </FormItem>
                )}
              />
              <RHFField
                control={form.control}
                name="job_title"
                render={({ field }) => (
                  <FormItem>
                    <FormLabel>Job Title</FormLabel>
                    <FormControl>
                      <Input autoComplete="off" {...field} />
                    </FormControl>
                    <FormMessage />
                  </FormItem>
                )}
              />
              <RHFField
                control={form.control}
                name="manager_unid"
                render={({ field }) => (
                  <FormItem>
                    <FormLabel>Manager</FormLabel>
                    <Select
                      value={field.value === null ? NONE_OPTION : field.value}
                      onValueChange={(value) => {
                        // Radix can report "" when the value changes before the options exist.
                        if (!value) return;
                        field.onChange(value === NONE_OPTION ? null : value);
                      }}
                      disabled={!isAdmin}
                    >
                      <FormControl>
                        <SelectTrigger>
                          <SelectValue placeholder="No manager" />
                        </SelectTrigger>
                      </FormControl>
                      <SelectContent>
                        <SelectItem value={NONE_OPTION}>No manager</SelectItem>
                        {managerOptions.map((option) => (
                          <SelectItem
                            key={option.employee_unid}
                            value={option.employee_unid}
                          >
                            {option.first_name} {option.last_name}
                          </SelectItem>
                        ))}
                      </SelectContent>
                    </Select>
                    {isManager && (
                      <FormDescription>
                        {isEditing
                          ? "Only an admin can change someone's manager."
                          : "New employees report to you."}
                      </FormDescription>
                    )}
                    <FormMessage />
                  </FormItem>
                )}
              />
              {isEditing ? (
                <RoleDisplay role={employee.role} />
              ) : (
                <RHFField
                  control={form.control}
                  name="role"
                  render={({ field }) => (
                    <FormItem>
                      <FormLabel>Role</FormLabel>
                      <Select
                        value={field.value}
                        onValueChange={(value) => value && field.onChange(value)}
                        disabled={!isAdmin}
                      >
                        <FormControl>
                          <SelectTrigger>
                            <SelectValue />
                          </SelectTrigger>
                        </FormControl>
                        <SelectContent>
                          {CREATABLE_ROLES.map((role) => (
                            <SelectItem key={role} value={role}>
                              {ROLE_LABELS[role]}
                            </SelectItem>
                          ))}
                        </SelectContent>
                      </Select>
                      {isManager && (
                        <FormDescription>
                          Managers can only create employees.
                        </FormDescription>
                      )}
                      <FormMessage />
                    </FormItem>
                  )}
                />
              )}
              <RHFField
                control={form.control}
                name="division_id"
                render={({ field }) => (
                  <FormItem>
                    <FormLabel>Division</FormLabel>
                    <Select
                      value={field.value > 0 ? String(field.value) : undefined}
                      onValueChange={(value) => value && field.onChange(Number(value))}
                    >
                      <FormControl>
                        <SelectTrigger>
                          <SelectValue placeholder="Select a division" />
                        </SelectTrigger>
                      </FormControl>
                      <SelectContent>
                        {divisions.map((division) => (
                          <SelectItem key={division.id} value={String(division.id)}>
                            {division.name}
                          </SelectItem>
                        ))}
                      </SelectContent>
                    </Select>
                    <FormMessage />
                  </FormItem>
                )}
              />
              <RHFField
                control={form.control}
                name="employment_type"
                render={({ field }) => (
                  <FormItem>
                    <FormLabel>Employment Type</FormLabel>
                    <Select
                      value={field.value}
                      onValueChange={(value) => value && field.onChange(value)}
                    >
                      <FormControl>
                        <SelectTrigger>
                          <SelectValue />
                        </SelectTrigger>
                      </FormControl>
                      <SelectContent>
                        {EMPLOYMENT_TYPES.map((type) => (
                          <SelectItem key={type} value={type}>
                            {type}
                          </SelectItem>
                        ))}
                      </SelectContent>
                    </Select>
                    <FormMessage />
                  </FormItem>
                )}
              />
              <RHFField
                control={form.control}
                name="location_id"
                render={({ field }) => (
                  <FormItem>
                    <FormLabel>Location</FormLabel>
                    <Select
                      value={field.value > 0 ? String(field.value) : undefined}
                      onValueChange={(value) => value && field.onChange(Number(value))}
                    >
                      <FormControl>
                        <SelectTrigger>
                          <SelectValue placeholder="Select a location" />
                        </SelectTrigger>
                      </FormControl>
                      <SelectContent>
                        {locations.map((location) => (
                          <SelectItem key={location.id} value={String(location.id)}>
                            {location.name}
                          </SelectItem>
                        ))}
                      </SelectContent>
                    </Select>
                    <FormMessage />
                  </FormItem>
                )}
              />
              {saveMutation.error && <ErrorAlert error={saveMutation.error} />}
              <div className="flex gap-2">
                <Button
                  type="button"
                  variant="secondary"
                  onClick={() => navigate(ROUTES.organisation)}
                >
                  Cancel
                </Button>
                <Button type="submit" disabled={saveMutation.isPending}>
                  {saveMutation.isPending ? "Saving…" : "Submit"}
                </Button>
              </div>
            </form>
          </Form>
          {employee && <ResetPassword employee={employee} />}
        </CardContent>
      </Card>
    </>
  );
}

/** An existing employee's role, shown like the other fields but not editable or sent. */
function RoleDisplay({ role }: { role: EmployeeRole }) {
  return (
    <div className="grid gap-2">
      <Label htmlFor="employee-role">Role</Label>
      <Select value={role} disabled>
        <SelectTrigger id="employee-role" className="w-full">
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          <SelectItem value={role}>{ROLE_LABELS[role]}</SelectItem>
        </SelectContent>
      </Select>
    </div>
  );
}

/** Emails the employee a link to the set-password page. */
function ResetPassword({ employee }: { employee: EmployeeResponse }) {
  const [confirming, setConfirming] = useState(false);
  const mutation = useMutation({
    mutationFn: () => resetEmployeePassword(employee.employee_unid),
    onSuccess: () => setConfirming(false),
  });

  return (
    <div className="mt-6 grid max-w-2xl gap-3 border-t pt-5">
      <div className="grid gap-1">
        <h2 className="text-sm font-medium">Password</h2>
        <p className="text-sm text-muted-foreground">
          Email {employee.first_name} a link to set a new password. Their current password
          keeps working until they do.
        </p>
      </div>
      {mutation.isSuccess && (
        <Alert role="status">
          <AlertDescription>
            A password reset link has been sent to {employee.email}. It expires in 24
            hours.
          </AlertDescription>
        </Alert>
      )}
      {mutation.error && <ErrorAlert error={mutation.error} />}
      <div className="flex flex-wrap items-center gap-2">
        {confirming ? (
          <>
            <span className="text-sm">
              Send a password reset email to {employee.email}?
            </span>
            <Button
              type="button"
              disabled={mutation.isPending}
              onClick={() => mutation.mutate()}
            >
              {mutation.isPending ? "Sending…" : "Send email"}
            </Button>
            <Button
              type="button"
              variant="outline"
              disabled={mutation.isPending}
              onClick={() => setConfirming(false)}
            >
              Don't send
            </Button>
          </>
        ) : (
          <Button
            type="button"
            variant="outline"
            onClick={() => {
              mutation.reset();
              setConfirming(true);
            }}
          >
            Reset Password
          </Button>
        )}
      </div>
    </div>
  );
}
