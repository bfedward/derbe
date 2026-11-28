import { zodResolver } from "@hookform/resolvers/zod";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect } from "react";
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
  updateEmployee,
} from "@/api";
import { PageHeading } from "@/components/page-heading";
import { ErrorAlert, QueryMessage } from "@/components/query-message";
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

const EMPTY_EMPLOYEE: EmployeeFormValues = {
  first_name: "",
  last_name: "",
  job_title: "",
  division_id: 0,
  employment_type: "Permanent",
  location_id: 0,
  manager_unid: null,
  email: "",
  role: "RegularUser",
};

export function EmployeeForm({ employee_unid }: { employee_unid?: string }) {
  const { data: currentUser } = useQuery(currentUserQueryOptions());
  const isAdmin = currentUser?.role === "Admin";
  const isManager = currentUser?.role === "Manager";
  const isEditing = employee_unid !== undefined;

  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const form = useForm<EmployeeFormValues>({
    resolver: zodResolver(employeeFormSchema),
    defaultValues: EMPTY_EMPLOYEE,
  });
  const { reset } = form;
  const employeeQuery = useQuery(employeeQueryOptions(employee_unid));
  const employeesQuery = useQuery(employeesQueryOptions());
  const divisionsQuery = useQuery(divisionsQueryOptions());
  const locationsQuery = useQuery(locationsQueryOptions());

  // A manager's new hire always reports to them
  useEffect(() => {
    if (isEditing || !isManager || !currentUser) return;
    form.setValue("manager_unid", currentUser.unid);
  }, [isEditing, isManager, currentUser, form]);

  useEffect(() => {
    if (!employeeQuery.data) return;
    const employee = employeeQuery.data;
    reset({
      first_name: employee.first_name,
      last_name: employee.last_name,
      job_title: employee.job_title,
      division_id: employee.division_id,
      employment_type: employee.employment_type,
      location_id: employee.location_id,
      manager_unid: employee.manager_unid,
      email: employee.email,
      role: employee.role === "Manager" ? "Manager" : "RegularUser",
    });
  }, [employeeQuery.data, reset]);

  const saveMutation = useMutation({
    mutationFn: (values: EmployeeFormValues) => {
      if (employee_unid === undefined) return createEmployee(values);
      const { role: _role, ...update } = values;
      return updateEmployee(employee_unid, update);
    },
    onSuccess: async (employee) => {
      await queryClient.invalidateQueries({ queryKey: derbeKeys.employees() });
      await queryClient.invalidateQueries({ queryKey: derbeKeys.employeeDetails() });
      const message = isEditing
        ? `${employee.first_name} ${employee.last_name} has been updated.`
        : `${employee.first_name} ${employee.last_name} has been created. An invitation has been sent to ${employee.email}.`;
      navigate(ROUTES.organisation, { state: { message } });
    },
  });

  if (
    (employee_unid !== undefined && employeeQuery.isPending) ||
    employeesQuery.isPending ||
    divisionsQuery.isPending ||
    locationsQuery.isPending
  )
    return <QueryMessage />;
  const error =
    employeeQuery.error ??
    employeesQuery.error ??
    divisionsQuery.error ??
    locationsQuery.error;
  if (error) return <QueryMessage error={error} />;
  const employees = employeesQuery.data ?? [];
  // When editing, keep the current manager in the list even if they're no longer
  // an admin or manager, so the dropdown doesn't go blank for older data.
  const currentManagerUnid = employeeQuery.data?.manager_unid ?? null;
  const managerOptions = employees.filter(
    (employee) =>
      employee.employee_unid !== employee_unid &&
      ((MANAGER_ROLES as readonly string[]).includes(employee.role) ||
        employee.employee_unid === currentManagerUnid),
  );

  const divisions = divisionsQuery.data ?? [];
  const locations = locationsQuery.data ?? [];

  return (
    <>
      <PageHeading
        title={employee_unid === undefined ? "New Employee Details" : "Employee Details"}
      />
      <Card>
        <CardContent className="pt-6">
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
                      onValueChange={(value) =>
                        field.onChange(value === NONE_OPTION ? null : value)
                      }
                      disabled={isManager && !isEditing}
                    >
                      <FormControl>
                        <SelectTrigger>
                          <SelectValue placeholder="No manager" />
                        </SelectTrigger>
                      </FormControl>
                      <SelectContent>
                        <SelectItem value={NONE_OPTION}>No manager</SelectItem>
                        {managerOptions.map((employee) => (
                          <SelectItem
                            key={employee.employee_unid}
                            value={employee.employee_unid}
                          >
                            {employee.first_name} {employee.last_name}
                          </SelectItem>
                        ))}
                      </SelectContent>
                    </Select>
                    {isManager && !isEditing && (
                      <FormDescription>New employees report to you.</FormDescription>
                    )}
                    <FormMessage />
                  </FormItem>
                )}
              />
              <RHFField
                control={form.control}
                name="role"
                render={({ field }) => (
                  <FormItem>
                    <FormLabel>Role</FormLabel>
                    {isEditing && employeeQuery.data ? (
                      <p className="text-sm">{ROLE_LABELS[employeeQuery.data.role]}</p>
                    ) : (
                      <Select
                        value={field.value}
                        onValueChange={field.onChange}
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
                    )}
                    {isManager && !isEditing && (
                      <FormDescription>
                        Managers can only create employees.
                      </FormDescription>
                    )}
                    <FormMessage />
                  </FormItem>
                )}
              />
              <RHFField
                control={form.control}
                name="division_id"
                render={({ field }) => (
                  <FormItem>
                    <FormLabel>Division</FormLabel>
                    <Select
                      value={field.value > 0 ? String(field.value) : undefined}
                      onValueChange={(value) => field.onChange(Number(value))}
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
                    <Select value={field.value} onValueChange={field.onChange}>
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
                      onValueChange={(value) => field.onChange(Number(value))}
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
        </CardContent>
      </Card>
    </>
  );
}
