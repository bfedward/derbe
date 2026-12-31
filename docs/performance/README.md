# Performance of the Derbe API

This folder measures the latency (p50, p95, p99, p99.9) and the capacity of the API.

**Status:** the tools work. The full benchmark has not run yet, so this folder has no published numbers.

| File | Purpose |
|---|---|
| `run.sh` | Runs the full benchmark |
| `load.js` | The k6 requests |
| `seed.sql` | The test data: 1,000 employees and 45,000 leave requests |
| `report.mjs`, `charts.mjs`, `latency-page.mjs` | Make the report, the graphs and the p99 page |
| [IMPROVEMENTS.md](IMPROVEMENTS.md) | Ideas to make the API faster |

## Run it

You need k6, Node, Rust and PostgreSQL 17.

```bash
docs/performance/run.sh
```

The run takes about 15 to 20 minutes and uses much CPU. For a short test:

```bash
PASSES=1 DURATION_SECONDS=3 CAPACITY_RATES="250 1000" RESULT_NAME=smoke docs/performance/run.sh
```

The script starts its own temporary PostgreSQL on port 55432 and the API on port 18001. It does not read `.env`, does not use your database and sends no email.

## Results

Each run makes a folder `results/<date>/`:

- `README.md`: the tables and the graphs.
- `latency.html`: one curve from p50 to p99.9 for each endpoint. Open it in a browser.
- `raw/`: the k6 numbers.

## Method

- **Endpoints:** k6 tests each endpoint alone, at a fixed rate. The result is the median of 3 passes.
- **Capacity:** mixed traffic, with more requests at each step. The target is a p99 of 100 ms or less, 0.1 % errors or less, and no dropped iterations. The test stops at the first miss.
- **Logins:** the same mixed traffic, without and with logins.
- **Fixed schedule:** k6 sends requests on time, also when the API is slow. A stall is therefore visible in the p99.

## Limits

- k6, the API and PostgreSQL share one machine. There is no network and no TLS.
- Other programs on the machine change the p99. The report records the load average.
- The data is generated. Real data can have a different shape.
