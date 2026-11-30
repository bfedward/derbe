# Suggestions, week 5

Reviewed: `main` at `3e4551e`. `cargo clippy --workspace --all-targets --locked` passes. The database tests were **not** run for this review (no Postgres available), so every behaviour described below comes from reading the code, not from reproducing it. Writing each test first will confirm it. None of these suggestions block CI.

Earlier reviews: [SUGGESTIONS_W3.md](SUGGESTIONS_W3.md), [SUGGESTIONS_W4.md](SUGGESTIONS_W4.md).

## Time box

- This week: items 1, 2 and 3. They are small and they protect the leave data.
- If there is time: items 4 and 5.
- Next: items 6 and 7.

## Summary

| # | Priority | Where | What |
|---|----------|-------|------|
| 1 | high | `derbe-leave_requests/src/repository.rs:337` | Overlapping accepted leave is only detected in one case |
| 2 | high | `derbe-leave_requests/src/repository.rs:146` | Updating a request can move it to another employee |
| 3 | high | `derbe-leave_requests/src/dto/request.rs:64` | A single half day is refused, and the server trusts the browser's duration |
| 4 | medium | `derbe-leave_requests/src/service.rs` | Two overlapping requests can be accepted at the same moment |
| 5 | medium | `derbe-leave_requests/src/repository.rs:368` | All Leave merges employees with the same name and loses the order |
| 6 | low | `derbe-employees` | `/employees/detailsTable` has no consumer |
| 7 | next | Team Leave | Keyset (cursor) pagination |

## 1. Overlapping accepted leave is only detected in one case

The query asks "is there an accepted leave **entirely inside** the new one?".

```text
accepted:             |---- 10 June to 14 June ----|

new  3 to 21 June  |------------------------------------|  detected
new 12 to 18 June                    |--------------|      accepted anyway
new 11 to 12 June           |----|                         accepted anyway
```

**Where:** `derbe-backend/crates/derbe-leave_requests/src/repository.rs:337`

**Test first** (new file `tests/leave_conflict_it.rs`; move `leave_request` and `accepted_leave` from `all_leave_it.rs` into `test_helpers.rs` so both files can use them). It should fail today:

```rust
#[tokio::test]
async fn a_partly_overlapping_request_cannot_be_accepted() {
    let app = spawn_app().await;
    let (_admin, admin) = login_as(&app, Admin).await;
    let leave_type = create_leave_type("Annual", &admin, &app).await;
    let owner = seed_employee(&app, "Emma", RegularUser, None).await;

    accepted_leave(&app, &admin, owner.unid, &leave_type["id"], "2030-06-10", "2030-06-14").await;
    let second =
        leave_request(&app, &admin, owner.unid, &leave_type["id"], "2030-06-12", "2030-06-18").await;

    let response = put_status(&admin, &app, &second["id"], "Accepted").await;

    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    cleanup_test_app(app).await;
}
```

**Before**

```rust
    let exists = sqlx::query_scalar!(
        "SELECT EXISTS(SELECT 1 
                FROM leave_requests 
                WHERE employee_unid = $1 
                AND leave_status = $2
                AND date_from BETWEEN $3 AND $4 
                AND date_to BETWEEN $3 AND $4)",
        employee_unid,
        LeaveStatus::Accepted as LeaveStatus,
        date_from,
        date_to
    )
```

**After**

```rust
    // Two date ranges overlap when each one starts before the other one ends.
    let exists = sqlx::query_scalar!(
        "SELECT EXISTS(SELECT 1
                FROM leave_requests
                WHERE employee_unid = $1
                AND leave_status = $2
                AND date_from <= $4
                AND date_to >= $3)",
        employee_unid,
        LeaveStatus::Accepted as LeaveStatus,
        date_from,
        date_to
    )
```

`get_my_leave` and `get_all_leave` already use this form. Add a second test for a new request that sits inside an accepted one. Regenerate `.sqlx`.

**Question:** can someone book two half days on the same date? With this query the second one is refused.

## 2. Updating a request can move it to another employee

The permission check looks at the **current** owner. The write uses the owner **sent by the client**.

```text
Alex's request (MoreInfoReq)
   |
   |  PUT /leaveRequests/7  { "employee_unid": <Sam>, ... }
   v
authorize_on(Alex, owner = Alex)   ok
UPDATE ... SET employee_unid = Sam   the request now belongs to Sam
```

`date_requested` can be rewritten the same way. The React app does not call this endpoint, but anyone with a session can.

**Where:** `repository.rs:146`, `service.rs` (`validate_update`), `dto/request.rs:139`

**Test first** (in `permissions_it.rs`):

```rust
#[tokio::test]
async fn an_update_cannot_move_a_request_to_another_employee() {
    let app = spawn_app().await;
    let (_admin, admin_client) = login_as(&app, Admin).await;
    let leave_type = create_leave_type("Annual", &admin_client, &app).await;
    let (user, client) = login_as(&app, RegularUser).await;
    let other = seed_employee(&app, "Sam", RegularUser, None).await;

    let leave = pending_leave_request(&app, &admin_client, user.unid, &leave_type["id"]).await;
    set_status(&app, &admin_client, &leave["id"], "MoreInfoReq").await;

    let response = client
        .put(format!("{}/leaveRequests/{}", app.address, leave["id"]))
        .json(&json!({
            "employee_unid": other.unid,
            "leave_type_id": leave_type["id"],
            "values": {
                "date_from": "2030-05-20",
                "date_to": "2030-05-21",
                "first_day_half": false,
                "last_day_half": false,
                "total_duration": 2.0,
            },
            "date_requested": "2030-05-11T13:48:48.739+00:00",
            "notes": null,
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);

    let owner: Uuid = sqlx::query_scalar("SELECT employee_unid FROM leave_requests WHERE id = $1")
        .bind(leave["id"].as_i64().unwrap() as i32)
        .fetch_one(&app.ctx.pool)
        .await
        .unwrap();
    assert_eq!(owner, user.unid);
    cleanup_test_app(app).await;
}
```

**Before**

```rust
pub struct LeaveRequestUpdate {
    #[ts(type = "string")]
    pub employee_unid: Uuid,
    pub leave_type_id: i32,
    #[validate(nested)]
    pub values: LeaveRequestValues,
    pub date_requested: DateTime<Utc>,
    pub notes: Option<String>,
}
```

**After** (`LeaveRequestUpdateRaw` and its `TryFrom` are then not needed)

```rust
#[derive(Validate, Debug, Clone, Deserialize, TS)]
#[ts(export)]
pub struct LeaveRequestUpdate {
    pub leave_type_id: i32,
    #[validate(nested)]
    pub values: LeaveRequestValues,
    pub notes: Option<String>,
}
```

```rust
pub async fn update(
    id: i32,
    dto: LeaveRequestUpdate,
    ctx: &AppState,
) -> Result<LeaveRequest, AppError> {
    sqlx::query_as!(
        LeaveRequest,
        r#"
            UPDATE leave_requests
            SET leave_type_id = $1,
                date_from = $2,
                date_to = $3,
                first_day_half = $4,
                last_day_half = $5,
                total_duration = $6,
                notes = $7
            WHERE id = $8
            RETURNING id, 
                employee_unid, 
                leave_type_id, 
                leave_status AS "leave_status!: LeaveStatus", 
                date_from, 
                date_to,
                first_day_half, 
                last_day_half, 
                total_duration,
                date_requested,
                date_finalised,
                notes
            "#,
        dto.leave_type_id,
        dto.values.date_from,
        dto.values.date_to,
        dto.values.first_day_half,
        dto.values.last_day_half,
        dto.values.total_duration,
        dto.notes,
        id
    )
    .fetch_optional(&ctx.pool)
    .await?
    .ok_or_else(|| AppError::EntityNotFound(id, ENTITY.to_owned()))
}
```

**Also change:** `validate_update` only needs `leave_types::service::ensure_exists(dto.leave_type_id, ctx)`. Export the TypeScript bindings again.

## 3. A single half day is refused, and the server trusts the browser's duration

```text
React form: 1 day, "first half"  ->  total_duration = 0.5
Rust:       range(min = 1.0)     ->  400

React form: 2 days               ->  total_duration = 2.0
Any client: 2 days               ->  total_duration = 100.0   stored as sent
```

`calculate_requested_days` already exists, but only the setters call it and nothing calls the setters on this path. This answers the comment in `validate_new_request`.

**Where:** `dto/request.rs:64`, `dto/request.rs:112`, `service.rs` (`create`, `update`)

**Test first.** Both should fail today:

```rust
#[tokio::test]
async fn the_server_computes_the_duration() {
    let app = spawn_app().await;
    let (_admin, admin) = login_as(&app, Admin).await;
    let leave_type = create_leave_type("Annual", &admin, &app).await;
    let owner = seed_employee(&app, "Emma", RegularUser, None).await;

    // (date_to, first_day_half, sent by the client, expected)
    for (date_to, half, sent, expected) in [
        ("2030-06-03", true, 0.5, 0.5),
        ("2030-06-04", false, 100.0, 2.0),
    ] {
        let response = admin
            .post(format!("{}/leaveRequests", app.address))
            .json(&json!({
                "employee_unid": owner.unid,
                "leave_type_id": leave_type["id"],
                "leave_status": "Pending",
                "values": {
                    "date_from": "2030-06-03",
                    "date_to": date_to,
                    "first_day_half": half,
                    "last_day_half": false,
                    "total_duration": sent,
                },
                "date_requested": "2030-01-10T09:00:00+00:00",
                "date_finalised": null,
                "notes": null,
            }))
            .send()
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::CREATED);
        let body = get_response_body_as_json(response).await;
        let stored: f64 = sqlx::query_scalar("SELECT total_duration FROM leave_requests WHERE id = $1")
            .bind(body["id"].as_i64().unwrap() as i32)
            .fetch_one(&app.ctx.pool)
            .await
            .unwrap();
        assert_eq!(stored, expected);
    }
    cleanup_test_app(app).await;
}
```

**Before**

```rust
    #[validate(range(min = 1.0))]
    pub total_duration: f64,
```

**After** (`dto/request.rs`)

```rust
    /// Ignored on input: the server computes it from the dates and half days.
    pub total_duration: f64,
```

`service.rs`:

```rust
fn set_duration(values: &mut LeaveRequestValues) -> Result<(), AppError> {
    values.calculate_requested_days();
    if values.total_duration <= 0.0 {
        return Err(AppError::ValidationFailed(
            "The request does not cover any working day".to_owned(),
        ));
    }
    Ok(())
}

pub async fn create(
    mut dto: LeaveRequestCreate,
    created_by: Uuid,
    ctx: &AppState,
) -> Result<LeaveRequest, AppError> {
    validate_create(&dto, ctx).await?;
    set_duration(&mut dto.values)?;
    // rest unchanged
```

```rust
pub async fn update(
    id: i32,
    mut dto: LeaveRequestUpdate,
    ctx: &AppState,
) -> Result<LeaveRequest, AppError> {
    validate_update(id, &dto, ctx).await?;
    set_duration(&mut dto.values)?;
    repository::update(id, dto, ctx).await
}
```

Run the whole suite afterwards: some tests send `total_duration: 5.0` whatever the dates are.

## 4. Two overlapping requests can be accepted at the same moment

This is the item in your `TODO.md`. The check runs on the pool, before the transaction starts.

```text
accept A:  check (nothing) ............ update  commit
accept B:       check (nothing) ............ update  commit     both accepted

with a lock on the employee row:
accept A:  lock  check  update  commit
accept B:  lock ......(waits)......  check (sees A)  400
```

**Where:** `service.rs` (`update_leave_request_status`, `validate_status_update_rules`), `repository.rs:337`

**Test first.** It can pass by luck before the fix, so run it a few times:

```rust
#[tokio::test]
async fn only_one_of_two_overlapping_requests_can_be_accepted() {
    let app = spawn_app().await;
    let (_admin, admin) = login_as(&app, Admin).await;
    let leave_type = create_leave_type("Annual", &admin, &app).await;
    let owner = seed_employee(&app, "Emma", RegularUser, None).await;
    let first =
        leave_request(&app, &admin, owner.unid, &leave_type["id"], "2030-06-10", "2030-06-14").await;
    let second =
        leave_request(&app, &admin, owner.unid, &leave_type["id"], "2030-06-12", "2030-06-18").await;

    let (a, b) = tokio::join!(
        put_status(&admin, &app, &first["id"], "Accepted"),
        put_status(&admin, &app, &second["id"], "Accepted"),
    );

    let accepted = [a.status(), b.status()]
        .iter()
        .filter(|status| **status == StatusCode::OK)
        .count();
    assert_eq!(accepted, 1);
    cleanup_test_app(app).await;
}
```

**Before**

```rust
    let existing = validate_status_update_rules(id, &request, ctx).await?;
    let old_status = existing.leave_status;

    let mut tx = ctx.pool.begin().await?;
    let updated = repository::update_status(&mut tx, id, old_status, request).await?;
```

**After** (`service.rs`)

```rust
    let existing = validate_status_update_rules(id, &request, ctx).await?;
    let old_status = existing.leave_status;

    let mut tx = ctx.pool.begin().await?;
    if request.leave_status == LeaveStatus::Accepted {
        // The lock is held until commit, so decisions for one employee run one at a time.
        repository::lock_employee(&mut tx, existing.employee_unid).await?;
        repository::ensure_no_accepted_leave_conflict(
            &mut tx,
            existing.employee_unid,
            existing.date_from,
            existing.date_to,
        )
        .await?;
    }
    let updated = repository::update_status(&mut tx, id, old_status, request).await?;
```

`repository.rs`:

```rust
pub async fn lock_employee(conn: &mut PgConnection, unid: Uuid) -> Result<(), AppError> {
    sqlx::query_scalar!(
        "SELECT unid FROM employees WHERE unid = $1 FOR NO KEY UPDATE",
        unid
    )
    .fetch_one(&mut *conn)
    .await?;
    Ok(())
}
```

**Also change:** `ensure_no_accepted_leave_conflict` takes `conn: &mut PgConnection` and runs on `&mut *conn`. Remove the conflict check and the employee lookup from `validate_status_update_rules`.

## 5. All Leave merges employees with the same name and loses the order

```text
rows (sorted by SQL)      HashMap keyed by name        response
John Smith (unid A)  -\
John Smith (unid B)  --+-> "John Smith": [A..., B...]  one line for two people
Zoe Adams            ----> "Zoe Adams": [...]          random line order
```

**Where:** `repository.rs:368`, `dto/response.rs`, `all-leave-page.tsx` (`key={employee.employee_name}`)

**Test first:** seed two employees called "Emma" with different emails (`seed_employee` builds the email from the first name, so update the second name with SQL), accept one leave each, and assert that All Leave returns two entries.

**Before**

```rust
    let mut employee_map: HashMap<String, Vec<AllLeaveInnerResponse>> = HashMap::new();

    for row in leave_requests {
        if let Some(employee_name) = row.employee_name {
            let entry = employee_map.entry(employee_name).or_default();
```

**After.** In the query, select `e.unid AS employee_unid` and `e.first_name || ' ' || e.last_name AS "employee_name!"`, and order by `e.last_name, e.first_name, e.unid, lr.date_from DESC`:

```rust
    let mut responses: Vec<AllLeaveResponse> = Vec::new();

    // Rows arrive sorted by employee, so each employee's rows are next to each other.
    for row in leave_requests {
        if responses.last().map(|group| group.employee_unid) != Some(row.employee_unid) {
            responses.push(AllLeaveResponse {
                employee_unid: row.employee_unid,
                employee_name: row.employee_name,
                leaves: Vec::new(),
            });
        }
        if let Some(group) = responses.last_mut() {
            group.leaves.push(AllLeaveInnerResponse {
                date_from: row.date_from,
                date_to: row.date_to,
                first_day_half: row.first_day_half,
                last_day_half: row.last_day_half,
                colour: row.colour,
            });
        }
    }

    Ok(responses)
```

**Also change:** add `employee_unid: Uuid` to `AllLeaveRow` and `AllLeaveResponse`, use it as the React `key`.

**Question:** should deleted employees appear here? Team Leave filters on `e.deleted_at IS NULL`, this query does not.

## 6. `/employees/detailsTable` has no consumer

`getEmployeeDetails` and `employeeDetailsQueryOptions` are defined in `api.ts`, but no page uses them, and no backend test calls the route. The query also returns `' '` instead of `null` when there is no manager (`CONCAT` ignores nulls).

**Where:** `derbe-employees/src/repository.rs:238`, `src/routes.rs:33`, `derbe-frontend/src/api.ts`

Delete the route, handler, service function, query, `EmployeeDetailsResponse`, and the frontend function, options, query key and invalidation.

**Question:** is it planned for a grid? If so, keep it and use `m.first_name || ' ' || m.last_name AS "manager?"`.

## 7. Next: keyset pagination, starting with Team Leave

For your question on cursors and GraphQL: stay on REST. Team Leave is a good first grid: it grows with the company and is already sorted by a unique pair `(date_from, id)`.

```text
GET /teamLeave?limit=2             rows 1, 2   next_cursor = id of row 2
GET /teamLeave?limit=2&after=<id>  rows 3, 4   next_cursor = id of row 4
GET /teamLeave?limit=2&after=<id>  row  5      next_cursor = null
```

Unlike `OFFSET`, a request decided between two pages does not shift the next page.

**Where:** `repository.rs:306`, `service.rs:154`, `handlers.rs:41`, `team-leave-page.tsx`

**Test first:** in `team_leave_it.rs`, submit three requests, read with `limit=2`, follow `next_cursor`, and assert that the two pages hold three different ids. The existing helper `team_leave_rows` must then read `["rows"]`.

**Before**

```rust
            WHERE lr.leave_status = 'Pending'
              AND e.deleted_at IS NULL
              AND ($1::uuid IS NULL OR e.manager_unid = $1)
            ORDER BY lr.date_from, lr.id
        "#,
        manager_unid
```

**After** (`repository.rs`, same `SELECT` list; ask for one extra row to know whether another page exists)

```rust
            WHERE lr.leave_status = 'Pending'
              AND e.deleted_at IS NULL
              AND ($1::uuid IS NULL OR e.manager_unid = $1)
              AND ($2::int IS NULL OR (lr.date_from, lr.id) >
                   (SELECT date_from, id FROM leave_requests WHERE id = $2))
            ORDER BY lr.date_from, lr.id
            LIMIT $3
        "#,
        manager_unid,
        after,
        limit + 1
```

`service.rs`:

```rust
const TEAM_LEAVE_DEFAULT_PAGE_SIZE: i64 = 50;
const TEAM_LEAVE_MAX_PAGE_SIZE: i64 = 100;

// inside get_team_leave, after computing manager_unid
let limit = query
    .limit
    .unwrap_or(TEAM_LEAVE_DEFAULT_PAGE_SIZE)
    .clamp(1, TEAM_LEAVE_MAX_PAGE_SIZE);
let page_size = usize::try_from(limit).unwrap_or(usize::MAX);

let mut rows = repository::get_team_leave(manager_unid, query.after, limit, ctx).await?;
let has_more = rows.len() > page_size;
rows.truncate(page_size);
let next_cursor = rows
    .last()
    .filter(|_| has_more)
    .map(|row| row.leave_request_id);

Ok(TeamLeavePage { rows, next_cursor })
```

New types:

```rust
#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub struct TeamLeaveQuery {
    pub after: Option<i32>,
    pub limit: Option<i64>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct TeamLeavePage {
    pub rows: Vec<TeamLeaveResponse>,
    pub next_cursor: Option<i32>,
}
```

**Also change:** the handler takes `Query(query): Query<TeamLeaveQuery>`, register both types in `export_bindings.rs`, and switch the page to TanStack Query's `useInfiniteQuery` with a "Load more" button.

## Order of work

```text
1 overlap query ──> 4 lock (reuses the fixed query)
2 update owner  ──> 3 server duration (both touch update)
5 All Leave     ──> 6 dead endpoint ──> 7 pagination
```
