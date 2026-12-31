// Static SVG charts for the report. No dependency.
const COLORS = ["#257de0", "#f47230", "#00b894"];
const SURFACE = "#ffffff";
const TEXT = "#191919";
const MUTED = "#666666";
const GRID = "#e6e6e6";
const WIDTH = 860;
const RIGHT = 70;
const TOP = 86;
const DOT_RADIUS = 5;

const escape = (text) => String(text).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
const number = (value) => (value < 10 ? value.toFixed(1) : Math.round(value).toLocaleString("en-US"));
const text = (x, y, content, { size = 12, fill = MUTED, anchor = "start", weight = 400 } = {}) =>
  `<text x="${x}" y="${y}" font-size="${size}" fill="${fill}" text-anchor="${anchor}" font-weight="${weight}">${escape(content)}</text>`;
const line = (x1, y1, x2, y2, stroke, extra = "") =>
  `<line x1="${x1}" y1="${y1}" x2="${x2}" y2="${y2}" stroke="${stroke}" ${extra}/>`;
const dot = (x, y, color) =>
  `<circle cx="${x}" cy="${y}" r="${DOT_RADIUS}" fill="${color}" stroke="${SURFACE}" stroke-width="2" paint-order="stroke"/>`;

// A log axis that covers the values with full powers of ten.
function logScale(values, from, to) {
  const low = Math.floor(Math.log10(Math.min(...values)));
  const high = Math.max(low + 1, Math.ceil(Math.log10(Math.max(...values))));
  return {
    at: (value) => from + ((Math.log10(value) - low) / (high - low)) * (to - from),
    ticks: Array.from({ length: high - low + 1 }, (_, index) => 10 ** (low + index)),
  };
}
const tick = (value) => (value < 1 ? String(Number(value.toPrecision(1))) : value.toLocaleString("en-US"));

function frame(height, title, subtitle, series, body) {
  let x = 20;
  const legend = series.map((name, index) => {
    const item = dot(x + DOT_RADIUS, 62, COLORS[index]) + text(x + 16, 66, name);
    x += 40 + name.length * 7;
    return item;
  });
  return [
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${WIDTH} ${height}" width="${WIDTH}" height="${height}" role="img" aria-label="${escape(title)}" font-family="system-ui, -apple-system, 'Segoe UI', sans-serif">`,
    `<rect width="${WIDTH}" height="${height}" fill="${SURFACE}"/>`,
    text(20, 26, title, { size: 16, fill: TEXT, weight: 600 }),
    text(20, 45, subtitle),
    ...legend,
    ...body,
    "</svg>",
    "",
  ].join("\n");
}

// One row for each item, one dot for each series, on a log axis.
// labelFirst also writes the value of the first series, on the left of its dot.
export function dotChart({ title, subtitle, series, rows, labelWidth, labelFirst = false }) {
  const ROW = 32;
  const bottom = TOP + rows.length * ROW;
  const x = logScale(rows.flatMap((row) => row.values), labelWidth, WIDTH - RIGHT);
  const body = x.ticks.flatMap((value) => [
    line(x.at(value), TOP, x.at(value), bottom, GRID),
    text(x.at(value), bottom + 18, tick(value), { anchor: "middle" }),
  ]);
  body.push(text(WIDTH - RIGHT, bottom + 36, "ms, log scale", { anchor: "end" }));
  rows.forEach(({ label, values }, index) => {
    const y = TOP + index * ROW + ROW / 2;
    const low = Math.min(...values);
    const high = Math.max(...values);
    body.push(text(labelWidth - 16, y + 4, label, { anchor: "end", fill: TEXT }));
    body.push(line(x.at(low), y, x.at(high), y, "#cccccc", 'stroke-width="2"'));
    values.forEach((value, i) => body.push(dot(x.at(value), y, COLORS[i])));
    if (labelFirst) body.push(text(x.at(low) - 10, y + 4, number(low), { anchor: "end" }));
    body.push(text(x.at(high) + 10, y + 4, number(high), { fill: TEXT, weight: 600 }));
  });
  return frame(bottom + 48, title, subtitle, series, body);
}

// Latency against load, on a log axis, with the target as a dashed line.
export function loadChart({ title, subtitle, series, points, target }) {
  const LEFT = 64;
  const bottom = TOP + 270;
  const y = logScale([...points.flatMap((point) => point.values), target], bottom, TOP);
  const most = points.at(-1).load;
  const x = (load) => LEFT + (load / most) * (WIDTH - RIGHT - LEFT);
  const body = y.ticks.flatMap((value) => [
    line(LEFT, y.at(value), WIDTH - RIGHT, y.at(value), GRID),
    text(LEFT - 10, y.at(value) + 4, tick(value), { anchor: "end" }),
  ]);
  for (const { load } of points) body.push(text(x(load), bottom + 20, tick(load), { anchor: "middle" }));
  body.push(text(WIDTH - RIGHT, bottom + 38, "iterations/s sent (latency in ms, log scale)", { anchor: "end" }));
  body.push(line(LEFT, y.at(target), WIDTH - RIGHT, y.at(target), MUTED, 'stroke-dasharray="5 4"'));
  body.push(text(LEFT + 6, y.at(target) - 7, `Target: p99 of ${target} ms`));
  series.forEach((name, i) => {
    const path = points.map((point) => `${x(point.load)},${y.at(point.values[i])}`).join(" ");
    body.push(`<polyline points="${path}" fill="none" stroke="${COLORS[i]}" stroke-width="2" stroke-linejoin="round"/>`);
    for (const point of points) body.push(dot(x(point.load), y.at(point.values[i]), COLORS[i]));
    const last = points.at(-1).values[i];
    body.push(text(WIDTH - RIGHT + 10, y.at(last) + 4, `${name} ${number(last)}`, { fill: TEXT, weight: 600 }));
  });
  return frame(bottom + 50, title, subtitle, series, body);
}
