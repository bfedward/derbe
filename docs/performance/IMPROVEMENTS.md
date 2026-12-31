# Performance improvements: brainstorming

This file is a list of ideas. No idea is done. The numbers come from a short smoke test (1 pass of 3 s, on a busy laptop), so they show only where to look. Run the full benchmark before and after each change.

## Order to try

| # | Idea | Expected effect | Effort | Evidence today |
|---|---|---|---|---|
| 1 | Move bcrypt off the async threads | High | Small | Code and smoke test |
| 2 | Limit the logins that run at the same time | High | Small | Code |
| 3 | Add indexes for leave requests | Medium to high, grows with the data | Small | Code, no query plan yet |
| 4 | Tune the database pool | Unknown | Small | Code |
| 5 | Remove the role query from each request | Medium | Medium | Code |
| 6 | Measure p99 in production | No speed gain, but shows real users | Medium | None |

## 1. Move bcrypt off the async threads

- **Now:** `login` in `crates/derbe-auth/src/service.rs` calls `pwhash::unix::verify` directly. `set_password` calls `pwhash::bcrypt::hash` directly. Each call keeps a Tokio thread busy, so other requests wait.
- **Smoke test:** with 50 logins/s, the p99 of the other requests went from 30 ms to 2,326 ms. 50 logins/s is much more than a normal company needs.
- **Idea:** use `tokio::task::spawn_blocking`. `derbe-media` already uses it for images.
- **Keep:** the check against `PLACEHOLDER_HASH`. It hides which emails exist.
- **Do not:** decrease the bcrypt cost to get a better number. The cost protects the passwords.

```rust
// Before
let matches = pwhash::unix::verify(&password, &hash);

// After
let matches = tokio::task::spawn_blocking(move || pwhash::unix::verify(&password, &hash)).await?;
```

## 2. Limit the logins that run at the same time

- **Why:** `spawn_blocking` alone does not decrease the CPU work. Many logins can still use all the cores.
- **Idea:** put a `tokio::sync::Semaphore` around the bcrypt call, with fewer permits than cores.
- **Also:** add a rate limit on `POST /login` for each IP address and each email. It also makes password guessing harder.

## 3. Add indexes for leave requests

- **Now:** the migrations create no index on `leave_requests` except the primary key. There is also no index on `employees.manager_unid`.
- **Smoke test:** `/myLeave` and `/allLeave` had a p99 near 50 ms, with 45,000 requests in the table.
- **First step:** run `EXPLAIN (ANALYZE, BUFFERS)` on each query. Keep only the indexes that PostgreSQL uses.

```sql
-- GET /myLeave: one employee, newest first
CREATE INDEX leave_requests_employee_date_idx
    ON leave_requests (employee_unid, date_from DESC, id DESC);

-- GET /teamLeave: only the pending requests, soonest first
CREATE INDEX leave_requests_pending_idx
    ON leave_requests (date_from, id) WHERE leave_status = 'Pending';

-- POST /allLeave: accepted requests that overlap a period
CREATE INDEX leave_requests_accepted_period_idx
    ON leave_requests USING gist (daterange(date_from, date_to, '[]'))
    WHERE leave_status = 'Accepted';

-- The team of a manager
CREATE INDEX employees_manager_idx ON employees (manager_unid);
```

- **The calendar index needs a query change:** the query must use `daterange(date_from, date_to, '[]') && daterange($1, $2, '[]')`.
- **Cost:** each index makes writes a little slower. Compare `POST /leaveRequests` before and after.

## 4. Tune the database pool

- **Now:** `src/http.rs` sets `max_connections(5)`. When 5 queries run, the next request waits.
- **Idea:** read the value from the configuration, then test 5, 10 and 20 with the capacity test.
- **Do not guess:** too many connections can make PostgreSQL slower. Keep the total of all backends under the PostgreSQL `max_connections`.
- **Also:** set a short `acquire_timeout`, so an overloaded server answers with a fast error.

## 5. Remove the role query from each request

- **Now:** `require_auth` in `crates/derbe-auth/src/middleware.rs` reads the role from the database for each request.
- **Idea:** keep the role in memory for a short time, for example 30 s, and delete it when the role changes.
- **Risk:** a removed employee or an old role stays valid until the entry expires. With more than one backend, each one has its own copy. Decide if this is acceptable before the work starts.
- **Order:** do this after ideas 1, 3 and 4. It uses a primary key, so the gain can be small.

## 6. Measure p99 in production

- The benchmark shows a laptop with no network. It does not show what users get.
- **Idea:** record the time of each route with `metrics` and `metrics-exporter-prometheus`, and show p50, p95 and p99.
- **Also:** enable `pg_stat_statements` to find the slowest queries.

## Smaller ideas

- **Build profile:** `Cargo.toml` has no `[profile.release]`. Test `lto = "thin"` and `codegen-units = 1`. The build becomes slower, and the gain is probably small for an API that waits for its database.
- **Compression:** compare Brotli and gzip on the largest answer, `/allLeave`. Test the CPU time and the size.
- **Reference data:** leave types, divisions and locations change rarely. `Cache-Control` or an in-memory copy can remove these queries.
- **Employee search:** `ILIKE` on the full name reads all the employees. A `pg_trgm` index helps only with many thousands of employees.

## Better benchmarks

- Run k6 on a different machine, so it does not use the CPU of the API.
- Test with more data, for example 10,000 employees, to see which queries become slow.
- Run a 30 minute test to find memory growth.
- Run a short test in CI and compare it with `main`. CI machines are noisy, so use large limits.
- Use Criterion only if Derbe gets heavy CPU code. It measures one function, not the p99 of an API.

## How to check an idea

1. Run the full benchmark on `main`.
2. Change one thing only.
3. Run the same benchmark again on the same machine.
4. Compare the p99 of each pass. If the ranges overlap, the change has no proved effect.
