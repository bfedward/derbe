#!/usr/bin/env bash
# Measures the latency and the capacity of the Derbe API. See README.md.
# It uses its own temporary PostgreSQL cluster. It does not read .env and it sends no email.
set -euo pipefail

HERE="$(cd "$(dirname "$0")" && pwd)"
BACKEND="$HERE/../../derbe-backend"
PG_BIN="${PG_BIN:-/opt/homebrew/opt/postgresql@17/bin}"
PG_PORT="${PG_PORT:-55432}"
APP_PORT="${BENCH_APP_PORT:-18001}"
PASSES="${PASSES:-3}"
DURATION_SECONDS="${DURATION_SECONDS:-20}"
CAPACITY_RATES="${CAPACITY_RATES:-250 500 1000 1500 2000 3000 4000 6000}"
LOGIN_TEST_RATE="${LOGIN_TEST_RATE:-250}"
LOGINS_PER_SECOND="${LOGINS_PER_SECOND:-50}"
RESULT_NAME="${RESULT_NAME:-$(date +%Y-%m-%d)}"

# The public demo hash from derbe-backend/seeds/local_demo.sql (bcrypt, cost 10).
PASSWORD="password"
PASSWORD_HASH='$2y$10$4OohdVIAfsgqV3gooc3MRuwpzUS9srljrEr16immEyqaQVWckoi5C'

for tool in k6 node cargo curl "$PG_BIN/initdb"; do
  command -v "$tool" >/dev/null || { echo "Missing tool: $tool" >&2; exit 1; }
done
for port in "$PG_PORT" "$APP_PORT"; do
  if lsof -nP -iTCP:"$port" -sTCP:LISTEN >/dev/null; then
    echo "Port $port is in use." >&2; exit 1
  fi
done

OUT="$HERE/results/$RESULT_NAME"
RAW="$OUT/raw"
if [ -e "$OUT" ]; then
  echo "$OUT exists. Remove it, or set RESULT_NAME." >&2; exit 1
fi

(cd "$BACKEND" && SQLX_OFFLINE=true cargo build --release --locked --quiet --bin derbe-backend)

WORK="$(mktemp -d)"
APP_PID=""
cleanup() {
  if [ -n "$APP_PID" ]; then kill "$APP_PID" 2>/dev/null || true; fi
  "$PG_BIN/pg_ctl" -D "$WORK/pg" -m immediate stop >/dev/null 2>&1 || true
  rm -rf "$WORK"
}
trap cleanup EXIT
mkdir -p "$RAW"

"$PG_BIN/initdb" -D "$WORK/pg" -U postgres -A trust --locale=C -E UTF8 >/dev/null
"$PG_BIN/pg_ctl" -D "$WORK/pg" -l "$WORK/pg.log" -w \
  -o "-p $PG_PORT -c listen_addresses=127.0.0.1 -c unix_socket_directories=''" start >/dev/null
DATABASE_URL="postgres://postgres@127.0.0.1:$PG_PORT/derbe_bench"
"$PG_BIN/createdb" -h 127.0.0.1 -p "$PG_PORT" -U postgres derbe_bench
JWT_SECRET="benchmark-only-secret-not-used-anywhere-else"

# The working directory is outside the repository, so dotenvy finds no .env.
cp "$BACKEND/target/release/derbe-backend" "$WORK/"
cd "$WORK"
env DATABASE_URL="$DATABASE_URL" JWT_SECRET="$JWT_SECRET" APP_ENV=Production \
  APP_HOST=127.0.0.1 APP_PORT="$APP_PORT" CORS_ORIGINS=http://localhost:4200 \
  APP_BASE_URL=http://localhost:4200 RESEND_API_KEY= ANTHROPIC_API_KEY= \
  S3_ENDPOINT=http://127.0.0.1:1 S3_REGION=us-east-1 S3_BUCKET=bench \
  S3_ACCESS_KEY=bench S3_SECRET_KEY=bench RUST_LOG=info \
  ./derbe-backend >"$WORK/app.log" 2>&1 &
APP_PID=$!

export BASE_URL="http://127.0.0.1:$APP_PORT"
ready=0
for _ in $(seq 1 100); do
  if curl -fs "$BASE_URL/health" >/dev/null 2>&1; then ready=1; break; fi
  sleep 0.1
done
if [ "$ready" = 0 ]; then echo "The backend did not start:" >&2; cat "$WORK/app.log" >&2; exit 1; fi

psql_bench() { "$PG_BIN/psql" "$DATABASE_URL" -X -q -v ON_ERROR_STOP=1 "$@"; }
psql_bench -v password_hash="$PASSWORD_HASH" -f "$HERE/seed.sql" >/dev/null
psql_bench -At -c "
  SELECT json_build_object(
    'admin', (SELECT unid FROM employees WHERE role = 'Admin'),
    'managers', (SELECT json_agg(unid) FROM employees WHERE role = 'Manager'),
    'employees', (SELECT json_agg(unid) FROM employees WHERE role = 'RegularUser'),
    'leaveTypeId', (SELECT min(id) FROM leave_types),
    'maxLeaveRequestId', (SELECT max(id) FROM leave_requests))" >"$WORK/data.json"

export DATA="$WORK/data.json" JWT_SECRET PASSWORD DURATION_SECONDS
load() { # name, then extra VAR=value
  local name="$1"; shift
  echo "$(date +%H:%M:%S) $name (load average:$(uptime | sed 's/.*averages*://'))"
  env "$@" OUTPUT="$RAW/$name.json" k6 run --quiet --no-usage-report "$HERE/load.js"
}

{
  echo "commit=$(git -C "$HERE" rev-parse --short HEAD)"
  echo "cpu=$(sysctl -n machdep.cpu.brand_string 2>/dev/null || uname -m)"
  echo "cores=$(sysctl -n hw.ncpu 2>/dev/null || nproc)"
  echo "os=$(uname -sr)"
  echo "power=$(pmset -g batt 2>/dev/null | head -1 | sed "s/.*'\(.*\)'.*/\1/")"
  echo "load_before=$(uptime | sed 's/.*averages*: *//')"
  echo "rust=$(cd "$BACKEND" && rustc --version | cut -d' ' -f2)"
  echo "postgres=$("$PG_BIN/postgres" --version | awk '{print $3}')"
  echo "k6=$(k6 version | awk '{print $2}')"
  echo "passes=$PASSES"
  echo "duration=$DURATION_SECONDS"
  echo "login_test_rate=$LOGIN_TEST_RATE"
  echo "logins_per_second=$LOGINS_PER_SECOND"
} >"$RAW/environment.txt"

for pass in $(seq 1 "$PASSES"); do load "endpoints-$pass" MODE=endpoints; done
for pass in $(seq 1 "$PASSES"); do
  load "without-logins-$pass" MODE=mixed RATE="$LOGIN_TEST_RATE"
  load "with-logins-$pass" MODE=mixed RATE="$LOGIN_TEST_RATE" LOGIN_RATE="$LOGINS_PER_SECOND"
done
for rate in $CAPACITY_RATES; do
  load "capacity-$rate" MODE=mixed RATE="$rate"
  node "$HERE/report.mjs" --step-passed "$RAW/capacity-$rate.json" || break
done

echo "load_after=$(uptime | sed 's/.*averages*: *//')" >>"$RAW/environment.txt"
node "$HERE/report.mjs" "$OUT" >"$OUT/README.md"
echo "Report: $OUT/README.md"
