import type { CurrentUser } from "@/bindings/CurrentUser";
import type { EmployeeResponse } from "@/bindings/EmployeeResponse";
import { EmployeeRole } from "@/bindings/EmployeeRole";

/**
 * Whether the user may open and edit this employee, matching the backend's scope:
 * an admin everyone, a manager themselves and their direct reports.
 */
export function canOpenEmployee(
  user: CurrentUser | undefined,
  employee: EmployeeResponse,
) {
  switch (user?.role) {
    case EmployeeRole.Admin:
      return true;
    case EmployeeRole.Manager:
      return employee.employee_unid === user.unid || employee.manager_unid === user.unid;
    default:
      return false;
  }
}
