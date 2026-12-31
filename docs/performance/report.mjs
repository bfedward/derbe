// Turns the raw k6 summaries into a Markdown report and SVG charts.
//   node report.mjs <result folder>             prints the report, writes the charts and latency.html in the folder
//   node report.mjs --step-passed <raw file>    exits 1 if a capacity step missed the target
import { readFileSync, readdirSync, writeFileSync } from "node:fs";
import { basename, join } from "node:path";
import { dotChart, loadChart } from "./charts.mjs";
import { curveOf, latencyPage } from "./latency-page.mjs";

const TARGET_P99_MS = 100;
const TARGET_ERROR_RATE = 0.001;
// A shorter test gets a warning in latency.html.
const MIN_PASSES = 3;
const MIN_SECONDS = 10;

const ENDPOINTS = [
  ["health", "`GET /health`", "No database, no login check"],
  ["me", "`GET /me`", "Session check"],
  ["profile", "`GET /employees/me`", "My profile"],
  ["employees", "`GET /employees`", "Employee list, 20 rows"],
  ["search", "`GET /employees?search=`", "Employee search by name"],
  ["myLeave", "`GET /myLeave`", "My leave, 20 rows"],
  ["teamLeave", "`GET /teamLeave`", "Pending requests of a team"],
  ["allLeave", "`POST /allLeave`", "Calendar of the company, 30 days"],
  ["leaveDetails", "`GET /leaveRequests/{id}`", "One request"],
  ["write,name:POST /leaveRequests", "`POST /leaveRequests`", "Create a request (write)"],
  ["write,name:PUT /leaveRequests/{id}/status", "`PUT /leaveRequests/{id}/status`", "Reject a request (write)"],
  ["login", "`POST /login`", "bcrypt password check, cost 10"],
];

// The groups of latency.html: 3 curves maximum in each chart.
const GROUPS = [
  ["Session and profile", "Small requests that each page needs.", ["health", "me", "profile"]],
  ["Employees", "The list has 20 rows. The search is by name.", ["employees", "search"]],
  ["Leave lists", "My leave, the pending requests of a team, and the calendar of the company.", ["myLeave", "teamLeave", "allLeave"]],
  [
    "One leave request",
    "Read, create and reject.",
    ["leaveDetails", "write,name:POST /leaveRequests", "write,name:PUT /leaveRequests/{id}/status"],
  ],
  ["Login", "Each login checks the password with bcrypt, cost 10.", ["login"]],
];

const read = (path) => JSON.parse(readFileSync(path, "utf8"));
const median = (values) => {
  const sorted = [...values].sort((a, b) => a - b);
  const middle = sorted.length >> 1;
  return sorted.length % 2 ? sorted[middle] : (sorted[middle - 1] + sorted[middle]) / 2;
};
const ms = (value) => (value < 10 ? value.toFixed(2) : value.toFixed(1));
const metric = (raw, name, scenario) => raw[`${name}{scenario:${scenario}}`]?.values ?? {};

function step(raw, scenario = "mixed") {
  const duration = metric(raw, "http_req_duration", scenario);
  return {
    duration,
    count: metric(raw, "http_reqs", scenario).count ?? 0,
    errorRate: metric(raw, "http_req_failed", scenario).rate ?? 0,
    dropped: metric(raw, "dropped_iterations", scenario).count ?? 0,
  };
}
const passed = ({ duration, count, errorRate, dropped }) =>
  count > 0 && duration["p(99)"] <= TARGET_P99_MS && errorRate <= TARGET_ERROR_RATE && dropped === 0;

if (process.argv[2] === "--step-passed") {
  process.exit(passed(step(read(process.argv[3]))) ? 0 : 1);
}

const out = process.argv[2];
const rawFolder = join(out, "raw");
const files = readdirSync(rawFolder);
const passes = (prefix) =>
  files.filter((file) => new RegExp(`^${prefix}-\\d+\\.json$`).test(file)).map((file) => read(join(rawFolder, file)));
const environment = Object.fromEntries(
  readFileSync(join(rawFolder, "environment.txt"), "utf8")
    .trim()
    .split("\n")
    .map((line) => [line.slice(0, line.indexOf("=")), line.slice(line.indexOf("=") + 1)]),
);
const lines = [];
const print = (text = "") => lines.push(text);
const chart = (file, alt, svg) => {
  writeFileSync(join(out, file), svg);
  print(`![${alt}](${file})`);
  print();
};

const endpointRuns = passes("endpoints");
const seconds = Number(environment.duration);
const rows = ENDPOINTS.map(([scenario, label, description]) => {
  const runs = endpointRuns.map((raw) => step(raw, scenario));
  const stat = (key) => median(runs.map((run) => run.duration[key]));
  return {
    label,
    description,
    rate: Math.round(median(runs.map((run) => run.count)) / seconds),
    count: runs.reduce((sum, run) => sum + run.count, 0),
    p50: stat("med"),
    p95: stat("p(95)"),
    p99: stat("p(99)"),
    p999: stat("p(99.9)"),
    p99Range: runs.map((run) => run.duration["p(99)"]),
    max: Math.max(...runs.map((run) => run.duration.max)),
  };
});
const totals = Object.values(
  Object.fromEntries(
    [...new Set(ENDPOINTS.map(([scenario]) => scenario.split(",")[0]))].map((scenario) => [
      scenario,
      endpointRuns.map((raw) => step(raw, scenario)),
    ]),
  ),
).flat();
const failed = totals.reduce((sum, run) => sum + Math.round(run.errorRate * run.count), 0);
const dropped = totals.reduce((sum, run) => sum + run.dropped, 0);

print(`# Results, ${basename(out)}`);
print();
print("`report.mjs` writes this file. The method is in [../../README.md](../../README.md).");
print();
print("## Setup");
print();
print("| Item | Value |");
print("|---|---|");
print(`| Machine | ${environment.cpu}, ${environment.cores} cores, ${environment.os}, ${environment.power} |`);
print(`| Versions | commit \`${environment.commit}\`, Rust ${environment.rust}, PostgreSQL ${environment.postgres}, k6 ${environment.k6} |`);
print("| Data | 1,000 employees, 45,000 leave requests |");
print(`| Load average | ${environment.load_before} before, ${environment.load_after} after |`);
print();
print("The load generator, the API and PostgreSQL run on the same machine. There is no network and no TLS.");
print();
print("## Latency for each endpoint");
print();
print(`Median of ${environment.passes} passes of ${seconds} s. Times in ms. Max is the worst request of all passes.`);
print();
chart(
  "latency.svg",
  "p50, p95 and p99 of each endpoint",
  dotChart({
    title: "Latency for each endpoint",
    subtitle: "The number is the p99, in ms",
    series: ["p50", "p95", "p99"],
    labelWidth: 260,
    rows: rows.map((row) => ({ label: row.label.replaceAll("`", ""), values: [row.p50, row.p95, row.p99] })),
  }),
);
print("| Endpoint | What it does | Requests/s | Samples | p50 | p95 | p99 | p99.9 | Max | p99 of each pass |");
print("|---|---|---:|---:|---:|---:|---:|---:|---:|---|");
for (const row of rows) {
  // Under 1,000 samples in a pass, p99.9 is only the maximum.
  const p999 = row.count / endpointRuns.length >= 1000 ? ms(row.p999) : "n/a";
  print(
    `| ${row.label} | ${row.description} | ${row.rate} | ${row.count.toLocaleString("en-US")} | ${ms(row.p50)} | ${ms(row.p95)} | **${ms(row.p99)}** | ${p999} | ${ms(row.max)} | ${row.p99Range.map(ms).join(" / ")} |`,
  );
}
print();
print(`Failed requests: ${failed}. Dropped iterations: ${dropped}.`);
print();

const steps = files
  .map((file) => file.match(/^capacity-(\d+)\.json$/))
  .filter(Boolean)
  .map(([file, rate]) => ({ rate: Number(rate), ...step(read(join(rawFolder, file))) }))
  .sort((a, b) => a.rate - b.rate);
const best = steps.filter(passed).at(-1);
print("## Capacity with mixed traffic");
print();
print(`Target: p99 of ${TARGET_P99_MS} ms or less, 0.1 % errors or less, no dropped iterations. The test stops at the first step that misses the target.`);
print();
print(best ? `**Highest step that met the target: ${best.rate} iterations/s (${Math.round(best.count / seconds)} requests/s), p99 ${ms(best.duration["p(99)"])} ms.**` : "**No step met the target.**");
print();
if (steps.length) {
  chart(
    "capacity.svg",
    "p50 and p99 against load",
    loadChart({
      title: "Latency against load, mixed traffic",
      subtitle: "Each point is one step of the capacity test",
      series: ["p50", "p99"],
      target: TARGET_P99_MS,
      points: steps.map((s) => ({ load: s.rate, values: [s.duration.med, s.duration["p(99)"]] })),
    }),
  );
}
print("| Iterations/s | Requests/s | p50 | p95 | p99 | p99.9 | Max | Errors | Dropped | Target |");
print("|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|");
for (const s of steps) {
  const d = s.duration;
  print(
    `| ${s.rate} | ${Math.round(s.count / seconds)} | ${ms(d.med)} | ${ms(d["p(95)"])} | **${ms(d["p(99)"])}** | ${ms(d["p(99.9)"])} | ${ms(d.max)} | ${(s.errorRate * 100).toFixed(2)} % | ${s.dropped} | ${passed(s) ? "met" : "missed"} |`,
  );
}
print();

const without = passes("without-logins").map((raw) => step(raw).duration);
const withLogins = passes("with-logins");
if (without.length && withLogins.length) {
  const during = withLogins.map((raw) => step(raw).duration);
  const logins = withLogins.map((raw) => step(raw, "logins").duration);
  const row = (label, runs) =>
    `| ${label} | ${["med", "p(95)", "p(99)", "p(99.9)"].map((key) => ms(median(runs.map((run) => run[key])))).join(" | ")} |`;
  print("## Effect of logins on the other requests");
  print();
  print(`Mixed traffic at ${environment.login_test_rate} iterations/s, without and with ${environment.logins_per_second} logins/s. Median of ${environment.passes} passes, in ms.`);
  print();
  const PERCENTILES = [["p50", "med"], ["p95", "p(95)"], ["p99", "p(99)"]];
  chart(
    "logins.svg",
    "Latency of mixed traffic without and with logins",
    dotChart({
      title: "Effect of logins on the other requests",
      subtitle: `Mixed traffic at ${environment.login_test_rate} iterations/s, in ms`,
      series: ["No logins", `With ${environment.logins_per_second} logins/s`],
      labelWidth: 120,
      labelFirst: true,
      rows: PERCENTILES.map(([label, key]) => ({
        label,
        values: [without, during].map((runs) => median(runs.map((run) => run[key]))),
      })),
    }),
  );
  print("| Requests | p50 | p95 | p99 | p99.9 |");
  print("|---|---:|---:|---:|---:|");
  print(row("Mixed traffic, no logins", without));
  print(row("Mixed traffic, with logins", during));
  print(row("The logins", logins));
}

const labels = Object.fromEntries(ENDPOINTS.map(([scenario, label]) => [scenario, label.replaceAll("`", "")]));
const curve = (name, runs) => curveOf(name, runs, median);
const groups = GROUPS.map(([title, note, scenarios]) => ({
  title,
  note,
  series: scenarios.map((scenario) => curve(labels[scenario], endpointRuns.map((raw) => step(raw, scenario)))),
}));
// The first step, the best step, and the step that missed the target.
const shownSteps = [...new Set([steps[0], best, steps.find((s) => !passed(s))])].filter(Boolean);
if (shownSteps.length) {
  groups.push({
    title: "Mixed traffic, by load",
    note: `The target is a p99 of ${TARGET_P99_MS} ms or less.`,
    series: shownSteps.map((s) => curve(`${s.rate} iterations/s (${passed(s) ? "met" : "missed"})`, [s])),
  });
}
if (without.length && withLogins.length) {
  groups.push({
    title: "Mixed traffic, without and with logins",
    note: `${environment.login_test_rate} iterations/s. The curves show only the other requests, not the logins.`,
    series: [
      curve("No logins", passes("without-logins").map((raw) => step(raw))),
      curve(`With ${environment.logins_per_second} logins/s`, withLogins.map((raw) => step(raw))),
    ],
  });
}
const isShort = Number(environment.passes) < MIN_PASSES || seconds < MIN_SECONDS;
writeFileSync(
  join(out, "latency.html"),
  latencyPage({
    warning: isShort ? `Short test: ${environment.passes} pass of ${seconds} s. Do not publish these numbers.` : "",
    notes: [
      `${environment.cpu}, ${environment.cores} cores. PostgreSQL ${environment.postgres}, commit ${environment.commit}. 1,000 employees and 45,000 leave requests.`,
      "The load generator, the API and PostgreSQL run on the same machine. There is no network and no TLS.",
      `Endpoints and logins: median of ${environment.passes} pass(es) of ${seconds} s. Load steps: one pass. A curve stops where the samples are too few.`,
    ],
    groups,
  }),
);
console.log(lines.join("\n"));
