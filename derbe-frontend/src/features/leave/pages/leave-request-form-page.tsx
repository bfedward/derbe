import { useQuery } from "@tanstack/react-query";
import {
  currentUserQueryOptions,
  employeesQueryOptions,
  leaveTypesQueryOptions,
} from "@/api";
import type { CurrentUser } from "@/bindings/CurrentUser";
import type { EmployeeResponse } from "@/bindings/EmployeeResponse";
import { EmployeeRole } from "@/bindings/EmployeeRole";
import { QueryMessage } from "@/components/query-message";
import { type EmployeeOption, LeaveRequestForm } from "../components/leave-request-form";

/**
 * Who the current user may request leave for, themselves first. Mirrors the
 * backend's scope for LeaveRequestPermission::Create: admins for anyone,
 * managers for themselves and their direct reports, everyone else only for
 * themselves.
 */
function requestableEmployees(
  user: CurrentUser,
  employees: EmployeeResponse[],
): EmployeeOption[] {
  const others = (() => {
    switch (user.role) {
      case EmployeeRole.Admin:
        return employees.filter((e) => e.employee_unid !== user.unid);
      case EmployeeRole.Manager:
        return employees.filter((e) => e.manager_unid === user.unid);
      case EmployeeRole.RegularUser:
      case EmployeeRole.Demo:
        return [];
    }
  })();
  return [
    { unid: user.unid, name: `${user.first_name} ${user.last_name}` },
    ...others.map((e) => ({
      unid: e.employee_unid,
      name: `${e.first_name} ${e.last_name}`,
    })),
  ];
}

/** Loads what the form needs, then mounts it with its default values. */
export function LeaveRequestFormPage() {
  const { data: currentUser } = useQuery(currentUserQueryOptions());
  const canChooseOthers =
    currentUser?.role === EmployeeRole.Admin ||
    currentUser?.role === EmployeeRole.Manager;
  // Regular users only ever request leave for themselves, so they don't need the list.
  const employeesQuery = useQuery({
    ...employeesQueryOptions(),
    enabled: canChooseOthers,
  });
  const leaveTypesQuery = useQuery(leaveTypesQueryOptions());

  const loadError = employeesQuery.error ?? leaveTypesQuery.error;
  if (loadError) return <QueryMessage error={loadError} />;
  if (
    !currentUser ||
    !leaveTypesQuery.data ||
    (canChooseOthers && employeesQuery.isPending)
  ) {
    return <QueryMessage />;
  }

  return (
    <LeaveRequestForm
      currentUser={currentUser}
      employees={requestableEmployees(currentUser, employeesQuery.data ?? [])}
      leaveTypes={leaveTypesQuery.data}
    />
  );
}
