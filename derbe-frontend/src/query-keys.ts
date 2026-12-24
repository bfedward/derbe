import type { EmployeePageQuery } from "./bindings/EmployeePageQuery";
import type { PageQuery } from "./bindings/PageQuery";

export const derbeKeys = {
  all: ["derbe"] as const,
  currentUser: () => [...derbeKeys.all, "current-user"] as const,
  employeesPage: (query: EmployeePageQuery) =>
    [...derbeKeys.employees(), "page", query] as const,
  employees: () => [...derbeKeys.all, "employees"] as const,
  employee: (employee_unid: string) => [...derbeKeys.employees(), employee_unid] as const,
  myProfile: () => [...derbeKeys.employees(), "me"] as const,
  divisionsPage: (query: PageQuery) => [...derbeKeys.divisions(), "page", query] as const,
  locationsPage: (query: PageQuery) => [...derbeKeys.locations(), "page", query] as const,
  leaveTypesPage: (query: PageQuery) =>
    [...derbeKeys.leaveTypes(), "page", query] as const,
  divisions: () => [...derbeKeys.all, "divisions"] as const,
  locations: () => [...derbeKeys.all, "locations"] as const,
  leaveTypes: () => [...derbeKeys.all, "leave-types"] as const,
  leaveType: (id: number) => [...derbeKeys.leaveTypes(), id] as const,
  myLeaveAll: () => [...derbeKeys.all, "my-leave"] as const,
  myLeave: (year: number) => [...derbeKeys.all, "my-leave", year] as const,
  teamLeave: () => [...derbeKeys.all, "team-leave"] as const,
  allLeaveAll: () => [...derbeKeys.all, "all-leave"] as const,
  allLeave: (year: number, month: number) =>
    [...derbeKeys.all, "all-leave", year, month] as const,
  leaveRequest: (id: number) => [...derbeKeys.all, "leave-request", id] as const,
};
