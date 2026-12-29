-- Benchmark data: 1,000 employees and 45,000 leave requests over 3 years.
-- run.sh loads it into a temporary PostgreSQL cluster. It is not for the development database.
-- The random seed is fixed, so each run on the same day gets the same data.
-- psql variable: password_hash.
SELECT setseed(0.42);

INSERT INTO divisions (name) SELECT 'Division ' || n FROM generate_series(1, 10) AS n;
INSERT INTO locations (name) SELECT 'Location ' || n FROM generate_series(1, 5) AS n;

INSERT INTO leave_types (name, colour, can_book_in_future, others_days_visibility,
                         default_in_leave_request, show_in_approve_days)
VALUES ('Bench Annual', '#4F46E5', true, 'ShownByDefault', true, true),
       ('Bench Sick', '#DC2626', true, 'Shown', false, true),
       ('Bench Unpaid', '#CA8A04', true, 'Hidden', false, true)
ON CONFLICT DO NOTHING;

-- Employee 1 is the admin, 2 to 51 are managers, the others report to one manager.
INSERT INTO employees (unid, first_name, last_name, job_title, email, password, role,
                       division_id, employment_type, location_id, manager_unid)
SELECT md5('employee-' || n)::uuid,
       (ARRAY['Alex','Sam','Jordan','Casey','Morgan','Taylor','Riley','Avery','Quinn','Jamie'])[1 + n % 10],
       (ARRAY['Smith','Jones','Patel','Kim','Garcia','Chen','Brown','Singh','Lopez','Reed'])[1 + (n / 10) % 10] || n,
       'Engineer',
       'user' || n || '@bench.example.com',
       :'password_hash',
       CASE WHEN n = 1 THEN 'Admin' WHEN n <= 51 THEN 'Manager' ELSE 'RegularUser' END,
       (SELECT min(id) FROM divisions) + n % 10,
       'Permanent',
       (SELECT min(id) FROM locations) + n % 5,
       CASE WHEN n = 1 THEN NULL
            WHEN n <= 51 THEN md5('employee-1')::uuid
            ELSE md5('employee-' || (2 + n % 50))::uuid END
FROM generate_series(1, 1000) AS n;

-- 45 requests for each employee, from 2 years ago to 1 year ahead.
-- Past requests are decided. 10 % of the future requests are pending.
INSERT INTO leave_requests (employee_unid, leave_type_id, leave_status, date_from, date_to,
                            total_duration, date_requested)
SELECT md5('employee-' || n)::uuid,
       (SELECT min(id) FROM leave_types WHERE name LIKE 'Bench %') + (dice * 3)::int % 3,
       (CASE WHEN start_day >= current_date AND dice < 0.10 THEN 'Pending'
             WHEN dice < 0.85 THEN 'Accepted'
             WHEN dice < 0.95 THEN 'Rejected'
             ELSE 'Cancelled' END)::valid_leave_statuses,
       start_day,
       start_day + (dice * 4)::int,
       1 + (dice * 4)::int,
       start_day - interval '30 days'
FROM (SELECT n, random() AS dice, current_date - 730 + (random() * 1095)::int AS start_day
      FROM generate_series(1, 1000) AS n, generate_series(1, 45)) AS generated;

VACUUM ANALYZE;
