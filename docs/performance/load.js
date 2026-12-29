// k6 load test for the Derbe API. run.sh starts it: see README.md.
//
// All scenarios use an open model (constant arrival rate). k6 starts requests on a fixed
// schedule, also when the server is slow, so a stall is not hidden (no coordinated omission).
import http from "k6/http";
import crypto from "k6/crypto";
import encoding from "k6/encoding";
import exec from "k6/execution";
import { check } from "k6";

const BASE_URL = __ENV.BASE_URL;
const JWT_SECRET = __ENV.JWT_SECRET;
const PASSWORD = __ENV.PASSWORD;
const OUTPUT = __ENV.OUTPUT;
const MODE = __ENV.MODE; // endpoints | mixed
const RATE = Number(__ENV.RATE || 200);
const LOGIN_RATE = Number(__ENV.LOGIN_RATE || 0);
const DURATION_SECONDS = Number(__ENV.DURATION_SECONDS || 20);

const WARMUP_SECONDS = 5;
const PAUSE_SECONDS = 2;
const WRITE_RATE = 50;
const LOGIN_ENDPOINT_RATE = 10;
const MAX_VUS = 400;
const TOKEN_LIFETIME_SECONDS = 24 * 3600;

// { admin, managers: [unid], employees: [unid], leaveTypeId, maxLeaveRequestId }
const DATA = JSON.parse(open(__ENV.DATA));

const pick = (list) => list[Math.floor(Math.random() * list.length)];
const isoDay = (offset) =>
  new Date(Date.now() + offset * 86400000).toISOString().slice(0, 10);

const tokens = {};
function cookieFor(unid) {
  if (!tokens[unid]) {
    const part = (value) => encoding.b64encode(JSON.stringify(value), "rawurl");
    const exp = Math.floor(Date.now() / 1000) + TOKEN_LIFETIME_SECONDS;
    const body = `${part({ alg: "HS256", typ: "JWT" })}.${part({ sub: unid, exp })}`;
    tokens[unid] = `${body}.${crypto.hmac("sha256", JWT_SECRET, body, "base64rawurl")}`;
  }
  return `session=${tokens[unid]}`;
}

function send(name, method, path, unid, body, expected = 200, responseType = "none") {
  const headers = { "Accept-Encoding": "br" }; // what a browser gets
  if (unid) headers.Cookie = cookieFor(unid);
  if (body) headers["Content-Type"] = "application/json";
  const response = http.request(method, BASE_URL + path, body ? JSON.stringify(body) : null, {
    headers,
    responseType,
    tags: { name },
    responseCallback: http.expectedStatuses(expected),
  });
  check(response, { "expected status": (r) => r.status === expected }, { name });
  return response;
}

const READS = {
  health: () => send("GET /health", "GET", "/health"),
  me: () => send("GET /me", "GET", "/me", pick(DATA.employees)),
  profile: () => send("GET /employees/me", "GET", "/employees/me", pick(DATA.employees)),
  employees: () => send("GET /employees", "GET", "/employees", DATA.admin),
  search: () =>
    send("GET /employees?search", "GET", `/employees?search=${pick(["patel", "kim", "chen", "alex"])}`, DATA.admin),
  myLeave: () => send("GET /myLeave", "GET", "/myLeave", pick(DATA.employees)),
  teamLeave: () => send("GET /teamLeave", "GET", "/teamLeave", pick(DATA.managers)),
  allLeave: () =>
    send("POST /allLeave (30 days)", "POST", "/allLeave", pick(DATA.employees), {
      date_from: isoDay(-15),
      date_to: isoDay(15),
    }),
  leaveDetails: () =>
    send(
      "GET /leaveRequests/{id}",
      "GET",
      `/leaveRequests/${1 + Math.floor(Math.random() * DATA.maxLeaveRequestId)}`,
      DATA.admin,
    ),
};

// One iteration = an employee sends a request, then the admin rejects it.
function write() {
  const employee = pick(DATA.employees);
  // 14 days always contain working days.
  const created = send(
    "POST /leaveRequests",
    "POST",
    "/leaveRequests",
    employee,
    {
      employee_unid: employee,
      leave_type_id: DATA.leaveTypeId,
      leave_status: "Pending",
      values: { date_from: isoDay(30), date_to: isoDay(43), first_day_half: false, last_day_half: false },
      date_requested: new Date().toISOString(),
      date_finalised: null,
      notes: null,
    },
    201,
    "text",
  );
  if (created.status !== 201) return;
  send("PUT /leaveRequests/{id}/status", "PUT", `/leaveRequests/${created.json("id")}/status`, DATA.admin, {
    leave_status: "Rejected",
    notes: "Benchmark",
  });
}

function login() {
  const user = 1 + Math.floor(Math.random() * 1000);
  send("POST /login", "POST", "/login", null, { email: `user${user}@bench.example.com`, password: PASSWORD });
}

// Share of each operation in the mixed traffic, in percent.
const MIX = [
  ["me", 20],
  ["profile", 5],
  ["employees", 15],
  ["search", 5],
  ["myLeave", 20],
  ["teamLeave", 10],
  ["allLeave", 10],
  ["leaveDetails", 12],
  ["write", 3],
];

export function endpoint() {
  const operation = exec.scenario.name;
  if (operation === "write") write();
  else if (operation === "login") login();
  else READS[operation]();
}

export function mixed() {
  let dice = Math.random() * 100;
  for (const [operation, share] of MIX) {
    dice -= share;
    if (dice < 0) return operation === "write" ? write() : READS[operation]();
  }
}

export function warmup() {
  READS[pick(Object.keys(READS))]();
}

export function logins() {
  login();
}

const arrival = (execName, rate, startSeconds, seconds) => ({
  executor: "constant-arrival-rate",
  exec: execName,
  rate,
  timeUnit: "1s",
  duration: `${seconds}s`,
  startTime: `${startSeconds}s`,
  preAllocatedVUs: 50,
  maxVUs: MAX_VUS,
  gracefulStop: "5s",
});

function buildScenarios() {
  const scenarios = { warmup: arrival("warmup", 100, 0, WARMUP_SECONDS) };
  let start = WARMUP_SECONDS + PAUSE_SECONDS;
  if (MODE === "mixed") {
    scenarios.mixed = arrival("mixed", RATE, start, DURATION_SECONDS);
    if (LOGIN_RATE > 0) scenarios.logins = arrival("logins", LOGIN_RATE, start, DURATION_SECONDS);
    return scenarios;
  }
  const rates = { write: WRITE_RATE, login: LOGIN_ENDPOINT_RATE };
  for (const name of [...Object.keys(READS), "write", "login"]) {
    scenarios[name] = arrival("endpoint", rates[name] || RATE, start, DURATION_SECONDS);
    start += DURATION_SECONDS + PAUSE_SECONDS;
  }
  return scenarios;
}

const scenarios = buildScenarios();

// k6 only reports a sub-metric that has a threshold. These thresholds never fail.
const thresholds = {};
for (const name of Object.keys(scenarios)) {
  thresholds[`http_req_duration{scenario:${name}}`] = ["max>=0"];
  thresholds[`http_req_failed{scenario:${name}}`] = ["rate>=0"];
  thresholds[`http_reqs{scenario:${name}}`] = ["count>=0"];
  thresholds[`dropped_iterations{scenario:${name}}`] = ["count>=0"];
}
for (const name of ["POST /leaveRequests", "PUT /leaveRequests/{id}/status"]) {
  if (MODE !== "endpoints") break;
  thresholds[`http_req_duration{scenario:write,name:${name}}`] = ["max>=0"];
  thresholds[`http_reqs{scenario:write,name:${name}}`] = ["count>=0"];
}

// Many percentiles, at equal steps on the tail axis (p90, p99, p99.9), for the curves of latency.html.
const TAIL_STEPS_PER_DECADE = 20;
const TAIL_DECADES = 3;
const percentiles = new Set([95]);
for (let i = 1; i <= TAIL_STEPS_PER_DECADE * TAIL_DECADES; i++) {
  percentiles.add(Number((100 * (1 - 10 ** (-i / TAIL_STEPS_PER_DECADE))).toFixed(3)));
}

export const options = {
  scenarios,
  thresholds,
  summaryTrendStats: ["min", "med", ...[...percentiles].map((value) => `p(${value})`), "max"],
  userAgent: "derbe-bench",
};

export function handleSummary(data) {
  return { [OUTPUT]: JSON.stringify(data.metrics, null, 1) };
}
