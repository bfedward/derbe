import type { CurrentUser } from "@/bindings/CurrentUser";
import type { EmployeeResponse } from "@/bindings/EmployeeResponse";

/**
 * Whether the user may open and edit this employee, matching the backend's scope:
 * an admin everyone, a manager themselves and their direct reports.
 */
export function canOpenEmployee(
  user: CurrentUser | undefined,
  employee: Pick<EmployeeResponse, "employee_unid" | "manager_unid">,
) {
  switch (user?.role) {
    case "Admin":
      return true;
    case "Manager":
      return employee.employee_unid === user.unid || employee.manager_unid === user.unid;
    default:
      return false;
  }
}
