# Deployment

Derbe runs on one Hetzner VPS with Docker Compose behind the host nginx, with TLS from certbot.
Deploys are triggered by hand (GitHub Actions `Deploy` workflow) and always run the quality checks first.

```
internet
   |
   v
host nginx :443 (certbot TLS)
   |-- /      -> 127.0.0.1:8080  frontend container (static SPA, nginx-unprivileged)
   '-- /api/  -> 127.0.0.1:8001  backend container (axum, /api prefix stripped)
                                    |
                                    |
                                    |--> db container (postgres 18, named volume)
                                    '--> Hetzner Object Storage, bucket derbe-media-prod (nbg1, private)
```

The SPA and the API share one origin, so the session cookie (`Secure`, `SameSite=Lax`) needs no CORS tricks.
The backend applies SQL migrations itself at startup.

## One-time setup

### 1. Buy the server and the domain

- Hetzner Cloud VPS, Ubuntu 24.04, at least 2 vCPU / 4 GB RAM.
- DNS: an `A` record from your domain to the server IP.

### 2. Create a deploy SSH key (on your laptop)

```bash
ssh-keygen -t ed25519 -f derbe_deploy -C github-actions -N ""
```

`derbe_deploy.pub` goes to the server, `derbe_deploy` (private) goes to GitHub as a secret.

### 3. Prepare the server (as root)

```bash
scp scripts/setup_server.sh root@SERVER_IP:/root/
ssh root@SERVER_IP 'DEPLOY_PUBLIC_KEY="$(cat)" bash /root/setup_server.sh' < derbe_deploy.pub
```

This installs Docker, nginx and certbot, creates the `deploy` user (limited sudo), opens only SSH and web ports in `ufw`, and schedules the nightly database backup.

### 4. GitHub settings

Settings > Environments > create `production` (optionally add yourself as required reviewer). 

| Kind     | Name                    | Value                                             |
|----------|-------------------------|---------------------------------------------------|
| secret   | `SSH_PRIVATE_KEY`       | content of `derbe_deploy`                         |
| secret   | `PROD_DOCKER_USERNAME`  | Docker Hub username                               |
| secret   | `PROD_DOCKER_PASSWORD`  | Docker Hub access token (read/write)              |
| secret   | `POSTGRES_USER`         | e.g. `postgres`                                   |
| secret   | `POSTGRES_DATABASE`     | e.g. `derbe`                                      |
| secret   | `POSTGRES_PASSWORD`     | long random string (`openssl rand -hex 32`)       |
| secret   | `JWT_SECRET`            | long random string (`openssl rand -hex 48`)       |
| secret   | `RESEND_API_KEY`        | content of `derbe-production`                     |
| secret   | `CLAUDE_CODE_OAUTH_TOKEN` | optional, for the leave assistant (see step 6)   |
| secret   | `S3_ACCESS_KEY`         | Object Storage access key (see step 5)                |
| secret   | `S3_SECRET_KEY`         | Object Storage secret key (see step 5)    
| variable | `SERVER_IP`             | server IPv4                                       |
| variable | `PROD_DOCKER_REPOSITORY`| Docker Hub repository name, e.g. `derbe`          |
| variable | `DERBE_DOMAIN`          | e.g. `derbe.example.com`                          |
| variable | `LETSENCRYPT_EMAIL`     | email for certificate expiry notices              |
| variable | `SERVER_USER`           | optional, defaults to `deploy`                    |
| variable | `S3_ENDPOINT`           | `https://nbg1.your-objectstorage.com`             |
| variable | `S3_REGION`             | `nbg1`                                            |
| variable | `S3_BUCKET`             | `derbe-media-prod`                                |

The Docker Hub repository can be private. Both images live in it, tagged `backend-<sha>` and `frontend-<sha>`.

### 5. Object storage (profile pictures and leave request attachments)

Files are kept in Hetzner Object Storage. Postgres only holds a record of each file and its key in the bucket.

In the Hetzner Console, in the same project and location as the server:

- **Object Storage > Create Bucket:** name `derbe-media-prod`, location Nuremberg (`nbg1`), visibility **Private**, Object Lock off, versioning off. Files must be deletable: attachments are removed from requests, and personal data must be erasable.
- **Security > S3 Credentials > Generate credentials:** description `derbe-backend-prod`. The secret key is shown once, so copy both keys into the GitHub secrets straight away.

S3 keys work for every bucket in their project. Don't add test or development buckets to this project. Local development uses its own storage server instead.

The bucket is not included in the database backups (see Backups).

To check the bucket and keys from a laptop (AWS CLI, profile set up with `aws configure --profile derbe-prod` and region `nbg1`):

```bash
ENDPOINT=https://nbg1.your-objectstorage.com
BUCKET=derbe-media-prod
echo hello > hello.txt
aws s3 cp hello.txt "s3://$BUCKET/test/hello.txt" --profile derbe-prod --endpoint-url "$ENDPOINT"
curl -i "https://$BUCKET.nbg1.your-objectstorage.com/test/hello.txt"   # 403: the bucket is private
curl -i "$(aws s3 presign "s3://$BUCKET/test/hello.txt" --expires-in 300 --profile derbe-prod --endpoint-url "$ENDPOINT")"   # 200
aws s3 rm "s3://$BUCKET/test/hello.txt" --profile derbe-prod --endpoint-url "$ENDPOINT"
```

**Replacing the keys** (if they leak, or for routine rotation): generate a new pair, update `S3_ACCESS_KEY` and `S3_SECRET_KEY` in GitHub, deploy, check uploads work, then delete the old pair in the Console. Deleting the old pair first would break uploads until the deploy finishes.

### 6. Leave assistant (optional)

The backend image contains the `claude` CLI, which signs in with a Claude subscription. There is no Anthropic API key and no per token bill.

1. On your laptop, signed in to the subscription that will pay for it, run `claude setup-token`. It prints a long lived token.
2. Add it as the `CLAUDE_CODE_OAUTH_TOKEN` secret of the `production` environment, then deploy.
3. Open the assistant on the site and ask "who is off this week?". If it says it is unavailable, read the backend logs for `assistant model call failed`.

Without the secret the rest of the app works and the assistant reports that it is unavailable.

- The quota is shared with the owner of the subscription. When it runs out, the assistant is unavailable until it resets.
- A subscription is meant for its owner. Check Anthropic's terms before opening the assistant to other people.
- The token is a password: it only lives in GitHub secrets and in the server's `.env`. To replace it, run `claude setup-token` again, update the secret and deploy.
- Each call starts a CLI process of a few hundred MB, and at most 2 run at once.

## Deploy

```bash
./deploy_prod.sh
```

It checks you are on `main`, then runs the same gates as `quality.yml` on your machine so a broken commit fails in seconds instead of after a CI round trip: rustfmt (auto-committed if the tree is clean), SQLx offline data, TypeScript bindings, then frontend (pnpm install, biome, knip, build) and Rust (clippy, tests) in parallel with fail-fast, plus typos. Parts unchanged since the last `deploy_prod_*` tag skip their checks. It needs PostgreSQL on `127.0.0.1:5432` for the SQLx check and tests. Then it checks local `main` equals `origin/main`, asks for confirmation, pushes a `deploy_prod_YYYY/MM/DD_HHhMMmSSs` tag, runs the `Deploy` workflow with `confirm_deploy=true` and watches that run. CI runs the gates again as the authoritative check. A timing table and a sound (`scripts/deploy_sounds/`) close the run.

Flags: `--skip-preflight` (allow a dirty tree), `--skip-all`, `--skip-audit`, `--skip-clippy`, `--skip-sqlx`, `--force-checks` (ignore the last-tag shortcuts), `--strict-audit` (machete, cargo audit and pnpm audit block; advisory by default).

Git hooks live in `.githooks/` and are enabled by `pnpm install` (`prepare` sets `core.hooksPath`). `pre-commit` runs rustfmt and typos on staged files, `pre-push` runs typecheck, biome, knip, rustfmt and clippy for what changed.
Or use GitHub: Actions > Deploy > Run workflow.

Pipeline:

```
quality (fmt, clippy, tests, bindings, biome, knip, build)
   -> build + push backend and frontend images (parallel, layer cache)
   -> copy compose + nginx files, write ~/derbe/.env from secrets
   -> pull images, swap backend and frontend only (db untouched)
   -> first run only: certbot issues the certificate
   -> smoke test https://DOMAIN/health and https://DOMAIN/ (retries, logs on failure)
```

The first deploy takes a few minutes longer (cold build, certificate).

## Rollback

Every deploy keeps the previous `.env` (it holds the previous image tags) and never prunes tagged images.

```bash
ssh deploy@SERVER_IP
cd ~/derbe
cp .env.previous .env
docker compose -f docker-compose.prod.yml --env-file .env up -d --no-deps backend frontend
```

Migrations are not reverted. Write migrations so the previous version still works against the new schema (additive first, destructive later).

## Backups

`~/derbe/backup-db.sh` runs nightly at 03:00 and keeps the last 14 gzipped dumps in `~/derbe/backups`. Copy them off the server regularly (Hetzner snapshots or `rsync`). Restore:

```bash
gunzip -c backups/derbe-YYYYMMDD-HHMMSS.sql.gz | docker compose -f docker-compose.prod.yml --env-file .env exec -T db psql -U derbe derbe
```

The nightly backup covers the database only, not the files in Object Storage. A restored database can refer to files that have since been deleted from the bucket.

## Useful commands (on the server)

```bash
cd ~/derbe
docker compose -f docker-compose.prod.yml --env-file .env ps
docker compose -f docker-compose.prod.yml --env-file .env logs -f backend
sudo nginx -t && sudo systemctl reload nginx
```

Each email in `email_outbox` is in one of three states:

- **Sent:** `sent_at` is set. Deleted automatically 30 days after sending (`SENT_RETENTION_DAYS` in `derbe-email/src/retention.rs`).
- **Failed:** `failed_at` is set. The worker gave up because of a permanent error, because it ran out of retries, or because the email was queued more than 23 hours ago. It won't be tried again unless you reset it. Failed rows are never deleted automatically.
- **Pending:** neither is set. The row is waiting for its first send or its next retry.

This shows every email that hasn't been sent, failed ones first:
```sql
SELECT id, event_key, recipient, template, attempt_count, created_at,
       next_attempt_at, failed_at, last_error
FROM email_outbox
WHERE sent_at IS NULL
ORDER BY failed_at IS NULL, id;
```

A count of each state:
```sql
SELECT count(*) FILTER (WHERE sent_at IS NOT NULL) AS sent,
       count(*) FILTER (WHERE failed_at IS NOT NULL) AS failed,
       count(*) FILTER (WHERE sent_at IS NULL AND failed_at IS NULL) AS pending
FROM email_outbox;
```

After fixing the cause, this makes a failed row retry on the worker's next run, within 30 seconds:
```sql
UPDATE email_outbox
SET failed_at = NULL, attempt_count = 0, next_attempt_at = now(), last_error = NULL
WHERE id = 1;
```

The worker gives up on any email queued more than 23 hours ago, because Resend only remembers an idempotency key for 24 hours. After that, a retry could send a second copy. So a row older than that fails again straight away. Only if you're sure Resend never accepted it (`last_error` shows a 4xx such as 422, or a render error), also reset its age:
```sql
UPDATE email_outbox
SET failed_at = NULL, attempt_count = 0, next_attempt_at = now(), last_error = NULL,
    created_at = now()
WHERE id = 1;
```

Don't do this after a timeout or a 5xx. Resend may have sent the email already, and the recipient would get it twice.

Invitation and password reset links expire 24 hours after they're created, so resetting an old invitation or reset email sends a link that no longer works. Use the Reset Password button on the employee's page instead: it sends a new link.

## Changing SQL queries

The Docker and CI builds compile with `SQLX_OFFLINE=true`. After changing a `query_as!` query or a migration, run `pnpm sqlx:prepare` (or `cd derbe-backend && cargo sqlx prepare --workspace -- --all-targets`) and commit `derbe-backend/.sqlx`. The pre-push hook checks this when Postgres is running.

## CI overview

| Workflow             | Trigger                       | What it does                                              |
|----------------------|-------------------------------|-----------------------------------------------------------|
| `quality.yml`        | PR, push to main, reused      | rustfmt, clippy, tests (Postgres), bindings, biome, knip, build, Docker build check |
| `deploy.yml`         | manual                        | quality, build and push images, deploy, smoke test        |
| `audit.yml`          | weekly, lockfile PRs          | `cargo audit`, `pnpm audit`                               |
| `cleanup-caches.yml` | PR closed                     | frees that PR's Actions caches                            |
| `dependabot.yml`     | weekly                        | cargo, npm, Actions and Docker updates                    |
