import { keepPreviousData, queryOptions, skipToken } from "@tanstack/react-query";
import type { AgentChatRequest } from "@/bindings/AgentChatRequest";
import type { AgentChatResponse } from "@/bindings/AgentChatResponse";
import type { AllLeaveRequest } from "@/bindings/AllLeaveRequest";
import type { AllLeaveResponse } from "@/bindings/AllLeaveResponse";
import type { DivisionResponse } from "@/bindings/DivisionResponse";
import type { EmployeeCreate } from "@/bindings/EmployeeCreate";
import type { EmployeeProfileResponse } from "@/bindings/EmployeeProfileResponse";
import type { EmployeeResponse } from "@/bindings/EmployeeResponse";
import type { EmployeeUpdate } from "@/bindings/EmployeeUpdate";
import type { LeaveRequestCreate } from "@/bindings/LeaveRequestCreate";
import type { LeaveRequestResponse } from "@/bindings/LeaveRequestResponse";
import type { LeaveRequestStatusUpdate } from "@/bindings/LeaveRequestStatusUpdate";
import type { LeaveRequestUpdate } from "@/bindings/LeaveRequestUpdate";
import type { LeaveTypeCreate } from "@/bindings/LeaveTypeCreate";
import type { LeaveTypeResponse } from "@/bindings/LeaveTypeResponse";
import type { LocationResponse } from "@/bindings/LocationResponse";
import type { MyLeaveResponse } from "@/bindings/MyLeaveResponse";
import type { Page } from "@/bindings/Page";
import type { PageQuery } from "@/bindings/PageQuery";
import { dateRangeIso } from "@/lib/dates";
import { derbeKeys } from "@/query-keys";
import type { AttachmentResponse } from "./bindings/AttachmentResponse";
import type { CurrentUser } from "./bindings/CurrentUser";
import type { DivisionCreate } from "./bindings/DivisionCreate";
import type { EmployeePage } from "./bindings/EmployeePage";
import type { EmployeePageQuery } from "./bindings/EmployeePageQuery";
import type { EmployeeSummary } from "./bindings/EmployeeSummary";
import type { LeaveRequestDetailsResponse } from "./bindings/LeaveRequestDetailsResponse";
import type { LocationCreate } from "./bindings/LocationCreate";
import type { MyLeavePageQuery } from "./bindings/MyLeavePageQuery";
import type { SetPasswordRequest } from "./bindings/SetPasswordRequest";
import type { TeamLeavePageQuery } from "./bindings/TeamLeavePageQuery";
import type { TeamLeaveResponse } from "./bindings/TeamLeaveResponse";

const API_DEFAULT_BASE_URL = "http://localhost:8001";
const API_BASE_URL = (import.meta.env.VITE_API_BASE_URL ?? API_DEFAULT_BASE_URL).replace(
  /\/$/,
  "",
);

interface LoginRequest {
  email: string;
  password: string;
}

const API_PATHS = {
  agentMessages: "/agent/messages",
  login: "/login",
  myProfile: "/employees/me",
  setPassword: "/setPassword",
  logout: "/logout",
  me: "/me",
  divisions: "/divisions",
  employees: "/employees",
  leaveRequests: "/leaveRequests",
  myLeave: "/myLeave",
  teamLeave: "/teamLeave",
  allLeave: "/allLeave",
  leaveTypes: "/leaveTypes",
  locations: "/locations",
} as const;

export class ApiError extends Error {
  constructor(
    message: string,
    readonly status: number,
  ) {
    super(message);
    this.name = "ApiError";
  }
}

async function request<T>(path: string, init?: RequestInit): Promise<T> {
  const headers = new Headers(init?.headers);
  headers.set("Accept", "application/json");
  if (init?.body && !(init.body instanceof FormData) && !headers.has("Content-Type")) {
    headers.set("Content-Type", "application/json");
  }
  const response = await fetch(`${API_BASE_URL}${path}`, {
    ...init,
    headers,
    credentials: "include",
  });

  if (!response.ok) {
    throw new ApiError(await errorMessage(response), response.status);
  }

  if (response.status === 204) return undefined as T;
  return (await response.json()) as T;
}

/** `path?after=…&limit=…&search=…`, leaving out what isn't set. */
function withPageQuery(path: string, query: PageQuery) {
  const params = new URLSearchParams();
  if (query.after !== undefined) params.set("after", String(query.after));
  if (query.limit !== undefined) params.set("limit", String(query.limit));
  if (query.search) params.set("search", query.search);
  const queryString = params.toString();
  return queryString ? `${path}?${queryString}` : path;
}

/** Shown when the response isn't one of Derbe's own `{ "error": "..." }` messages. */
const STATUS_MESSAGES: Record<number, string> = {
  400: "The request wasn't valid.",
  401: "Your session has expired. Sign in again.",
  404: "That couldn't be found.",
  413: "That file is too large.",
  415: "That type of file isn't accepted.",
  429: "Too many requests. Wait a moment and try again.",
  502: "Derbe is unavailable right now. Try again in a minute.",
  503: "Derbe is unavailable right now. Try again in a minute.",
  504: "Derbe took too long to respond. Try again.",
};

/**
 * A message that's safe to show. Derbe's own `{ "error": "..." }` text is shown as it is.
 * Anything else (an nginx error page, a plain-text rejection from a library) gets a message
 * for its status instead, so raw HTML and server details never reach the screen.
 */
async function errorMessage(response: Response): Promise<string> {
  if (response.status === 403) return "You don't have permission to view this.";

  try {
    const parsed: unknown = await response.json();
    if (
      parsed &&
      typeof parsed === "object" &&
      "error" in parsed &&
      typeof parsed.error === "string"
    ) {
      return parsed.error;
    }
  } catch {
    // Not JSON: use the message for its status below.
  }
  return (
    STATUS_MESSAGES[response.status] ??
    `Something went wrong (error ${response.status}). Try again.`
  );
}

function postJson<T>(path: string, body?: unknown, signal?: AbortSignal): Promise<T> {
  return request<T>(path, {
    method: "POST",
    ...(body === undefined ? {} : { body: JSON.stringify(body) }),
    signal,
  });
}

type QueryValue = string | number | null | undefined | readonly (string | number)[];

/** `path?key=value&…`, leaving out empty values and repeating a key for each array item. */
function pathWithQuery(path: string, values: Record<string, QueryValue>) {
  const params = new URLSearchParams();
  for (const [key, value] of Object.entries(values)) {
    if (Array.isArray(value)) {
      for (const item of value) params.append(key, String(item));
    } else if (value !== null && value !== undefined && value !== "") {
      params.set(key, String(value));
    }
  }
  const queryString = params.toString();
  return queryString ? `${path}?${queryString}` : path;
}

function putJson<T>(path: string, body: unknown, signal?: AbortSignal): Promise<T> {
  return request<T>(path, { method: "PUT", body: JSON.stringify(body), signal });
}

export function login(input: LoginRequest) {
  return postJson<{ ok: boolean }>(API_PATHS.login, input);
}

export function getMyProfile(signal?: AbortSignal) {
  return request<EmployeeProfileResponse>(API_PATHS.myProfile, { signal });
}

export const setPassword = (body: SetPasswordRequest) =>
  postJson<void>(API_PATHS.setPassword, body);

export const resetEmployeePassword = (employee_unid: string) =>
  postJson<void>(`${API_PATHS.employees}/${employee_unid}/resetPassword`);

export type ProfilePictureSize = "small" | "large";

/** A fixed address per picture, so the browser can cache it. A new picture gets a new id. */
export const profilePictureUrl = (pictureId: string, size: ProfilePictureSize) =>
  `${API_BASE_URL}/profilePictures/${pictureId}/${size}`;

export function setProfilePicture(employee_unid: string, file: File) {
  const body = new FormData();
  body.append("file", file);
  return request<void>(`${API_PATHS.employees}/${employee_unid}/profilePicture`, {
    method: "PUT",
    body,
  });
}

export function removeProfilePicture(employee_unid: string) {
  return request<void>(`${API_PATHS.employees}/${employee_unid}/profilePicture`, {
    method: "DELETE",
  });
}

export function logout() {
  return postJson<{ ok: boolean }>(API_PATHS.logout);
}

export function getCurrentUser() {
  return request<CurrentUser>(API_PATHS.me);
}

export function getEmployeesPage(query: EmployeePageQuery, signal?: AbortSignal) {
  return request<EmployeePage>(employeesPagePath(query), { signal });
}

/** A filter with several values repeats its parameter: `location_id=7&location_id=9`. */
function employeesPagePath(query: EmployeePageQuery) {
  const params = new URLSearchParams();
  if (query.after !== null) params.set("after", query.after);
  if (query.limit !== null) params.set("limit", String(query.limit));
  if (query.search) params.set("search", query.search);
  for (const id of query.division_id) params.append("division_id", String(id));
  for (const id of query.location_id) params.append("location_id", String(id));
  for (const unid of query.manager_unid) params.append("manager_unid", unid);
  const queryString = params.toString();
  return queryString ? `${API_PATHS.employees}?${queryString}` : API_PATHS.employees;
}

export function getEmployees(signal?: AbortSignal) {
  return request<EmployeeSummary[]>(`${API_PATHS.employees}/all`, { signal });
}

export function getEmployee(employee_unid: string, signal?: AbortSignal) {
  return request<EmployeeResponse>(`${API_PATHS.employees}/${employee_unid}`, { signal });
}

export function createEmployee(input: EmployeeCreate) {
  return postJson<EmployeeResponse>(API_PATHS.employees, input);
}

export function updateEmployee(employee_unid: string, input: EmployeeUpdate) {
  return putJson<EmployeeResponse>(`${API_PATHS.employees}/${employee_unid}`, input);
}

/** Every division, by name: for pickers and for showing names. */
export function getDivisions(signal?: AbortSignal) {
  return request<DivisionResponse[]>(`${API_PATHS.divisions}/all`, { signal });
}

export function getDivisionsPage(query: PageQuery, signal?: AbortSignal) {
  return request<Page<DivisionResponse>>(withPageQuery(API_PATHS.divisions, query), {
    signal,
  });
}

export function createDivision(input: DivisionCreate) {
  return postJson<DivisionResponse>(API_PATHS.divisions, input);
}

/** Every location, by name: for pickers and for showing names. */
export function getLocations(signal?: AbortSignal) {
  return request<LocationResponse[]>(`${API_PATHS.locations}/all`, { signal });
}

export function getLocationsPage(query: PageQuery, signal?: AbortSignal) {
  return request<Page<LocationResponse>>(withPageQuery(API_PATHS.locations, query), {
    signal,
  });
}

export function createLocation(input: LocationCreate) {
  return postJson<LocationResponse>(API_PATHS.locations, input);
}

/** Every leave type, by name: for pickers and for showing names. */
export function getLeaveTypes(signal?: AbortSignal) {
  return request<LeaveTypeResponse[]>(`${API_PATHS.leaveTypes}/all`, { signal });
}

export function getLeaveTypesPage(query: PageQuery, signal?: AbortSignal) {
  return request<Page<LeaveTypeResponse>>(withPageQuery(API_PATHS.leaveTypes, query), {
    signal,
  });
}

export function getLeaveType(id: number, signal?: AbortSignal) {
  return request<LeaveTypeResponse>(`${API_PATHS.leaveTypes}/${id}`, { signal });
}

export function createLeaveType(input: LeaveTypeCreate) {
  return postJson<LeaveTypeResponse>(API_PATHS.leaveTypes, input);
}

export function getMyLeavePage(query: MyLeavePageQuery, signal?: AbortSignal) {
  return request<Page<MyLeaveResponse>>(pathWithQuery(API_PATHS.myLeave, query), {
    signal,
  });
}

export function getAllLeave(input: AllLeaveRequest, signal?: AbortSignal) {
  return postJson<AllLeaveResponse[]>(API_PATHS.allLeave, input, signal);
}

export function getTeamLeavePage(query: TeamLeavePageQuery, signal?: AbortSignal) {
  return request<Page<TeamLeaveResponse>>(pathWithQuery(API_PATHS.teamLeave, query), {
    signal,
  });
}

export function getLeaveRequest(id: number, signal?: AbortSignal) {
  return request<LeaveRequestDetailsResponse>(`${API_PATHS.leaveRequests}/${id}`, {
    signal,
  });
}

export function sendAgentMessage(input: AgentChatRequest) {
  return postJson<AgentChatResponse>(API_PATHS.agentMessages, input);
}

export function createLeaveRequest(input: LeaveRequestCreate) {
  return postJson<LeaveRequestResponse>(API_PATHS.leaveRequests, input);
}

export function updateLeaveRequest(id: number, input: LeaveRequestUpdate) {
  return putJson<LeaveRequestResponse>(`${API_PATHS.leaveRequests}/${id}`, input);
}

export function updateLeaveRequestStatus(id: number, input: LeaveRequestStatusUpdate) {
  return putJson<LeaveRequestResponse>(`${API_PATHS.leaveRequests}/${id}/status`, input);
}

/**
 * Where a link opens an attachment. The backend checks the user may see it, then
 * redirects to a short-lived link on the storage server.
 */
export const leaveAttachmentUrl = (requestId: number, attachmentId: string) =>
  `${API_BASE_URL}${API_PATHS.leaveRequests}/${requestId}/attachments/${attachmentId}`;

export function addLeaveAttachment(requestId: number, file: File) {
  const body = new FormData();
  body.append("file", file);
  return request<AttachmentResponse>(
    `${API_PATHS.leaveRequests}/${requestId}/attachments`,
    {
      method: "POST",
      body,
    },
  );
}

export function removeLeaveAttachment(requestId: number, attachmentId: string) {
  return request<void>(
    `${API_PATHS.leaveRequests}/${requestId}/attachments/${attachmentId}`,
    { method: "DELETE" },
  );
}

export const currentUserQueryOptions = () =>
  queryOptions({
    queryKey: derbeKeys.currentUser(),
    queryFn: getCurrentUser,
    retry: false,
  });

export const myProfileQueryOptions = () =>
  queryOptions({
    queryKey: derbeKeys.myProfile(),
    queryFn: ({ signal }) => getMyProfile(signal),
  });

export const employeesPageQueryOptions = (query: EmployeePageQuery) =>
  queryOptions({
    queryKey: derbeKeys.employeesPage(query),
    queryFn: ({ signal }) => getEmployeesPage(query, signal),
    placeholderData: keepPreviousData,
  });

export const employeesQueryOptions = () =>
  queryOptions({
    queryKey: derbeKeys.employees(),
    queryFn: ({ signal }) => getEmployees(signal),
  });

export const employeeQueryOptions = (employee_unid: string | undefined) =>
  queryOptions({
    queryKey: derbeKeys.employee(employee_unid ?? ""),
    queryFn:
      employee_unid === undefined
        ? skipToken
        : ({ signal }) => getEmployee(employee_unid, signal),
  });

export const divisionsQueryOptions = () =>
  queryOptions({
    queryKey: derbeKeys.divisions(),
    queryFn: ({ signal }) => getDivisions(signal),
  });

export const locationsQueryOptions = () =>
  queryOptions({
    queryKey: derbeKeys.locations(),
    queryFn: ({ signal }) => getLocations(signal),
  });

export const leaveTypesQueryOptions = () =>
  queryOptions({
    queryKey: derbeKeys.leaveTypes(),
    queryFn: ({ signal }) => getLeaveTypes(signal),
  });

// `keepPreviousData` keeps the current page on screen while the next one loads.
export const divisionsPageQueryOptions = (query: PageQuery) =>
  queryOptions({
    queryKey: derbeKeys.divisionsPage(query),
    queryFn: ({ signal }) => getDivisionsPage(query, signal),
    placeholderData: keepPreviousData,
  });

export const locationsPageQueryOptions = (query: PageQuery) =>
  queryOptions({
    queryKey: derbeKeys.locationsPage(query),
    queryFn: ({ signal }) => getLocationsPage(query, signal),
    placeholderData: keepPreviousData,
  });

export const leaveTypesPageQueryOptions = (query: PageQuery) =>
  queryOptions({
    queryKey: derbeKeys.leaveTypesPage(query),
    queryFn: ({ signal }) => getLeaveTypesPage(query, signal),
    placeholderData: keepPreviousData,
  });

export const leaveTypeQueryOptions = (id: number) =>
  queryOptions({
    queryKey: derbeKeys.leaveType(id),
    queryFn: ({ signal }) => getLeaveType(id, signal),
  });

export const myLeavePageQueryOptions = (query: MyLeavePageQuery) =>
  queryOptions({
    queryKey: derbeKeys.myLeavePage(query),
    queryFn: ({ signal }) => getMyLeavePage(query, signal),
    placeholderData: keepPreviousData,
  });

export interface AllLeaveFilters {
  divisionIds: number[];
  locationIds: number[];
}

export const NO_ALL_LEAVE_FILTERS: AllLeaveFilters = { divisionIds: [], locationIds: [] };

export const allLeaveQueryOptions = (
  year: number,
  month: number,
  filters: AllLeaveFilters,
) => {
  const input: AllLeaveRequest = {
    ...dateRangeIso(year, month),
    division_ids: filters.divisionIds,
    location_ids: filters.locationIds,
  };
  return queryOptions({
    queryKey: derbeKeys.allLeave(year, month, filters),
    queryFn: ({ signal }) => getAllLeave(input, signal),
    placeholderData: keepPreviousData,
  });
};

export const teamLeavePageQueryOptions = (query: TeamLeavePageQuery) =>
  queryOptions({
    queryKey: derbeKeys.teamLeavePage(query),
    queryFn: ({ signal }) => getTeamLeavePage(query, signal),
    placeholderData: keepPreviousData,
  });

export const leaveRequestQueryOptions = (id: number) =>
  queryOptions({
    queryKey: derbeKeys.leaveRequest(id),
    queryFn: ({ signal }) => getLeaveRequest(id, signal),
  });
