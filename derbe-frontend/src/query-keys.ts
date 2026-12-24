import type { EmployeePageQuery } from "@/bindings/EmployeePageQuery";
import type { MyLeavePageQuery } from "@/bindings/MyLeavePageQuery";
import type { PageQuery } from "@/bindings/PageQuery";
import type { TeamLeavePageQuery } from "@/bindings/TeamLeavePageQuery";
import type { AllLeaveFilters } from "./api";

export const derbeKeys = {
  all: ["derbe"] as const,
  currentUser: () => [...derbeKeys.all, "current-user"] as const,
  employees: () => [...derbeKeys.all, "employees"] as const,
  employeesPage: (query: EmployeePageQuery) =>
    [...derbeKeys.employees(), "page", query] as const,
  employee: (employee_unid: string) => [...derbeKeys.employees(), employee_unid] as const,
  myProfile: () => [...derbeKeys.employees(), "me"] as const,
  divisions: () => [...derbeKeys.all, "divisions"] as const,
  divisionsPage: (query: PageQuery) => [...derbeKeys.divisions(), "page", query] as const,
  locations: () => [...derbeKeys.all, "locations"] as const,
  locationsPage: (query: PageQuery) => [...derbeKeys.locations(), "page", query] as const,
  leaveTypes: () => [...derbeKeys.all, "leave-types"] as const,
  leaveTypesPage: (query: PageQuery) =>
    [...derbeKeys.leaveTypes(), "page", query] as const,
  leaveType: (id: number) => [...derbeKeys.leaveTypes(), id] as const,
  myLeaveAll: () => [...derbeKeys.all, "my-leave"] as const,
  myLeavePage: (query: MyLeavePageQuery) =>
    [...derbeKeys.myLeaveAll(), "page", query] as const,
  teamLeave: () => [...derbeKeys.all, "team-leave"] as const,
  teamLeavePage: (query: TeamLeavePageQuery) =>
    [...derbeKeys.teamLeave(), "page", query] as const,
  allLeaveAll: () => [...derbeKeys.all, "all-leave"] as const,
  allLeave: (year: number, month: number, filters: AllLeaveFilters) =>
    [...derbeKeys.allLeaveAll(), year, month, filters] as const,
  leaveRequest: (id: number) => [...derbeKeys.all, "leave-request", id] as const,
};
