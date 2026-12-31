// Makes latency.html: one latency-by-percentile chart and one table for each group.
// The page is a single file. It needs no network and no dependency.

const TABLE_PERCENTILES = [50, 90, 95, 99, 99.9];

// The position on the tail axis: p90 = 1, p99 = 2, p99.9 = 3.
const tail = (percentile) => -Math.log10(1 - percentile / 100);
// A percentile needs at least one sample above it. If not, it is only the maximum.
const isMeasured = (percentile, samples) => samples * (1 - percentile / 100) >= 1 - 1e-6;

// runs: one { count, duration } for each pass. Each value is the median of the passes.
export function curveOf(name, runs, median) {
  const samples = Math.min(...runs.map((run) => run.count));
  const at = (key) => median(runs.map((run) => run.duration[key]));
  const percentiles = Object.keys(runs[0].duration)
    .map((key) => [key, key === "med" ? 50 : Number(key.match(/^p\((.+)\)$/)?.[1])])
    .filter(([, percentile]) => percentile > 0 && isMeasured(percentile, samples))
    .map(([key, percentile]) => [percentile, at(key)])
    .sort((a, b) => a[0] - b[0]);
  const values = new Map(percentiles);
  return {
    name,
    curve: [[0, at("min")], ...values].map(([percentile, value]) => [tail(percentile), value, percentile]),
    table: TABLE_PERCENTILES.map((percentile) => values.get(percentile) ?? null),
    max: Math.max(...runs.map((run) => run.duration.max)),
    samples: runs.reduce((sum, run) => sum + run.count, 0),
  };
}

export function latencyPage({ notes, warning, groups }) {
  const data = JSON.stringify({ percentiles: TABLE_PERCENTILES, groups }).replace(/</g, "\\u003c");
  const paragraph = (note) => `<div>${note}</div>`;
  return `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Derbe API tail latency</title>
<style>
:root {
  color-scheme: light dark;
  --bg: #fbfaf8; --card: #ffffff; --text: #1d1b19; --muted: #6b665f; --grid: #e6e2db; --border: #ddd8cf;
  --s0: #257de0; --s1: #f47230; --s2: #00b894; --hot: #c62828;
}
@media (prefers-color-scheme: dark) {
  :root {
    --bg: #161514; --card: #1f1d1b; --text: #efece6; --muted: #a09a90; --grid: #34312d; --border: #3a3733;
    --s0: #338ced; --s1: #e76624; --s2: #00a888; --hot: #ff6b5e;
  }
}
* { box-sizing: border-box; }
body { margin: 0; background: var(--bg); color: var(--text); font: 15px/1.5 -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif; }
main { max-width: 980px; margin: 0 auto; padding: 24px 16px 64px; }
h1 { font-size: 26px; margin: 0 0 4px; }
h2 { font-size: 18px; margin: 36px 0 4px; }
.sub { margin: 0 0 12px; color: var(--muted); }
.note, .card { position: relative; background: var(--card); border: 1px solid var(--border); border-radius: 10px; margin: 12px 0; }
.note { padding: 12px 16px; }
.warning { border-color: var(--hot); font-weight: 600; }
.card { padding: 12px 12px 8px; }
svg { width: 100%; height: auto; display: block; }
svg text { fill: var(--muted); font-size: 11px; }
.legend { display: flex; flex-wrap: wrap; gap: 4px 16px; margin: 6px 4px 4px; font-size: 12px; color: var(--muted); }
i { display: inline-block; width: 18px; height: 3px; border-radius: 2px; vertical-align: middle; margin-right: 6px; }
.scroll { overflow-x: auto; }
table { width: 100%; border-collapse: collapse; margin: 8px 0 4px; font-size: 13px; font-variant-numeric: tabular-nums; }
th, td { text-align: right; padding: 4px 8px; border-bottom: 1px solid var(--grid); white-space: nowrap; }
th:first-child, td:first-child { text-align: left; }
th { color: var(--muted); font-weight: 600; }
td.hot { color: var(--hot); font-weight: 600; }
.tip { position: absolute; top: 14px; pointer-events: none; background: var(--card); border: 1px solid var(--border); border-radius: 6px; padding: 6px 10px; font-size: 12px; white-space: nowrap; }
</style>
</head>
<body>
<main>
  <h1>Derbe API tail latency</h1>
  <p class="sub">k6 times each HTTP request. Lower is faster. The right side of each curve shows the slowest requests.</p>
  ${warning ? `<div class="note warning">${warning}</div>` : ""}
  <div class="note">${notes.map(paragraph).join("")}</div>
  <div id="charts"></div>
</main>
<script>
const { percentiles, groups } = ${data};
const W = 940, H = 290, LEFT = 66, RIGHT = 20, TOP = 12, BOTTOM = 28;
const TICKS = [[50, "p50"], [90, "p90"], [99, "p99"], [99.9, "p99.9"]].map(([p, name]) => [-Math.log10(1 - p / 100), name]);
const END = TICKS.at(-1)[0];
const ms = (v) => v === null ? "n/a" : (v < 10 ? v.toFixed(2) : v < 100 ? v.toFixed(1) : Math.round(v).toLocaleString("en-US")) + " ms";
const el = (tag, className, html = "") => Object.assign(document.createElement(tag), { className, innerHTML: html });
const x = (t) => LEFT + (t / END) * (W - LEFT - RIGHT);
const root = document.getElementById("charts");

for (const { title, note, series } of groups) {
  const values = series.flatMap((s) => s.curve.map((point) => point[1]));
  const low = Math.floor(Math.log10(Math.min(...values)));
  const high = Math.max(low + 1, Math.ceil(Math.log10(Math.max(...values))));
  const y = (v) => TOP + ((high - Math.log10(v)) / (high - low)) * (H - TOP - BOTTOM);
  let svg = "";
  for (let power = low; power <= high; power++) {
    const at = y(10 ** power);
    svg += \`<line x1="\${LEFT}" x2="\${W - RIGHT}" y1="\${at}" y2="\${at}" stroke="var(--grid)"/><text x="\${LEFT - 8}" y="\${at + 4}" text-anchor="end">\${Number((10 ** power).toPrecision(1)).toLocaleString("en-US")} ms</text>\`;
  }
  for (const [t, name] of TICKS) {
    svg += \`<line x1="\${x(t)}" x2="\${x(t)}" y1="\${TOP}" y2="\${H - BOTTOM}" stroke="var(--grid)"/><text x="\${x(t)}" y="\${H - 8}" text-anchor="\${t === END ? "end" : "middle"}">\${name}</text>\`;
  }
  series.forEach((s, i) => {
    svg += \`<polyline fill="none" stroke="var(--s\${i})" stroke-width="2" stroke-linejoin="round" points="\${s.curve.map(([t, v]) => x(t) + "," + y(v)).join(" ")}"/>\`;
  });
  svg += \`<line class="cross" y1="\${TOP}" y2="\${H - BOTTOM}" stroke="var(--muted)" visibility="hidden"/>\`;

  const key = (i) => \`<i style="background:var(--s\${i})"></i>\`;
  root.append(el("h2", "", title), el("p", "sub", note));
  const card = el("div", "card", \`<svg viewBox="0 0 \${W} \${H}" role="img" aria-label="\${title}: latency by percentile">\${svg}</svg>
    <div class="legend">\${series.map((s, i) => \`<span>\${key(i)}\${s.name}</span>\`).join("")}</div>
    <div class="scroll"><table><tr><th>Latency</th>\${percentiles.map((p) => \`<th>p\${p}</th>\`).join("")}<th>max</th><th>samples</th></tr>
    \${series.map((s) => \`<tr><td>\${s.name}</td>\${s.table.map((v, i) => \`<td class="\${percentiles[i] === 99 ? "hot" : ""}">\${ms(v)}</td>\`).join("")}<td>\${ms(s.max)}</td><td>\${s.samples.toLocaleString("en-US")}</td></tr>\`).join("")}</table></div>\`);
  root.append(card);

  // Hover: a vertical line and the nearest measured percentile of each curve.
  const chart = card.querySelector("svg"), cross = card.querySelector(".cross");
  const tip = el("div", "tip"); tip.hidden = true; card.append(tip);
  const all = series.flatMap((s) => s.curve);
  const nearest = (points, t) => points.reduce((best, p) => Math.abs(p[0] - t) < Math.abs(best[0] - t) ? p : best);
  chart.addEventListener("pointermove", (event) => {
    const box = chart.getBoundingClientRect();
    const t = (((event.clientX - box.left) / box.width) * W - LEFT) / (W - LEFT - RIGHT) * END;
    const [at, , percentile] = nearest(all, t);
    cross.setAttribute("x1", x(at)); cross.setAttribute("x2", x(at)); cross.setAttribute("visibility", "visible");
    tip.innerHTML = \`<b>\${percentile === 0 ? "min" : "p" + percentile}</b>\` + series.map((s, i) => {
      const point = s.curve.find((p) => p[2] === percentile);
      return \`<div>\${key(i)}\${s.name}: <b>\${ms(point ? point[1] : null)}</b></div>\`;
    }).join("");
    tip.hidden = false;
    const left = (x(at) / W) * box.width + 24;
    tip.style.left = (left + tip.offsetWidth > box.width ? left - tip.offsetWidth - 24 : left) + "px";
  });
  chart.addEventListener("pointerleave", () => { tip.hidden = true; cross.setAttribute("visibility", "hidden"); });
}
</script>
</body>
</html>
`;
}
