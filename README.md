# Derbe

Derbe is an employee leave management application. The backend uses Rust, Axum and PostgreSQL. The frontend uses React, TypeScript, Vite, TanStack Query and shadcn/ui.

## Prerequisites

The following tools are required for local development:

| Tool | Version / purpose |
|---|---|
| Rust | Stable toolchain |
| Node.js | 26 LTS |
| pnpm | 12.5.1 |
| Docker Desktop | Local PostgreSQL database |
| cargo-watch | Automatically rebuilds and restarts the Rust backend |
| SQLx CLI | Runs database migrations |

### 1. Install Rust

Install Rust using [rustup](https://rustup.rs/).

Verify the installation:

```sh
rustc --version
cargo --version
```

Ensure you are using the stable toolchain:

```sh
rustup default stable
```

### 2. Install Node.js using nvm

Using [nvm](https://github.com/nvm-sh/nvm) is recommended to install and manage Node.js versions.

On macOS or Linux, install nvm:

```sh
curl -o- https://raw.githubusercontent.com/nvm-sh/nvm/v0.40.8/install.sh | bash
```

Load nvm into your current terminal session (or restart your terminal):

```sh
. "$HOME/.nvm/nvm.sh"
```

Install Node.js 26 LTS:

```sh
nvm install 26
```

Verify the installation:

```sh
node -v
npm -v
```

### 3. Install pnpm

Derbe uses pnpm 12.5.1, specified in the root `package.json`.

Install Corepack:

```sh
npm install -g corepack
```

Enable pnpm:

```sh
corepack enable pnpm
```

Activate the version required by Derbe:

```sh
corepack prepare pnpm@12.5.1 --activate
```

Verify:

```sh
pnpm -v
```

The expected version is `12.5.1`.

### 4. Install Rust development utilities

Install `cargo-watch` and the SQLx CLI:

```sh
cargo install cargo-watch
cargo install sqlx-cli
```

`cargo-watch` monitors Rust source files and automatically rebuilds and restarts the backend when changes are detected.

The SQLx CLI is used to apply database migrations.

### 5. Install Docker Desktop

Install [Docker Desktop](https://www.docker.com/products/docker-desktop/) and start it.

Verify Docker is running:

```sh
docker --version
docker ps
```

## Local development setup

### 1. Clone the repository

```sh
git clone https://github.com/bfedward/derbe.git
cd derbe
git checkout main
```

### 2. Start PostgreSQL

Derbe uses PostgreSQL for persistent storage. The following command creates a local development database using Docker:

```sh
docker run -d --name derbe-postgres \
  -e POSTGRES_USER=postgres \
  -e POSTGRES_PASSWORD=password \
  -e POSTGRES_DB=derbe \
  -p 5432:5432 postgres
```

This creates a database with the following connection details:

| Setting | Value |
|---|---|
| Host | 127.0.0.1 |
| Port | 5432 |
| Database | derbe |
| Username | postgres |
| Password | password |

These are local development credentials only. Do not use them in production.

**Note:** You only need to create the container once. On subsequent runs, start the existing container with:

```sh
docker start derbe-postgres
```

If it is already running, no action is necessary.

### 3. Create the RustFS container for local media uploads

```sh
docker run -d --name derbe-storage \
  -p 9000:9000 -p 9001:9001 \
  -e RUSTFS_ACCESS_KEY=derbe-dev \
  -e RUSTFS_SECRET_KEY=derbe-dev-secret \
  -e RUSTFS_CONSOLE_ENABLE=true \
  -v derbe-storage:/data \
  rustfs/rustfs:latest /data
```

### 3. Apply database migrations

Navigate to the backend directory:

```sh
cd derbe-backend
```

Create your local environment file (it is git ignored; the defaults match the database above):

```sh
cp .env.example .env
```

Run the SQLx migrations:

```sh
sqlx migrate run
```

This applies any outstanding migrations and creates the database tables.

To start again from an empty database (local only), run `bash reset_db.sh --yes` from the repository root. It drops the database, recreates it and runs all migrations. Use it after pulling changes to existing migration files.

The backend reads its configuration from environment variables only (`DATABASE_URL`, `JWT_SECRET`, `APP_ENV`, `APP_HOST`, `APP_PORT`, `CORS_ORIGINS`, `RESEND_API_KEY`, `EMAIL_FROM`, `APP_BASE_URL`, `S3_ENDPOINT`, `S3_REGION`, `S3_BUCKET`, `S3_ACCESS_KEY`, `S3_SECRET_KEY`). Locally they come from `derbe-backend/.env` (copied from `.env.example`, each variable is documented there).

If Rust Analyzer reports SQLx errors indicating that tables do not exist after running migrations, try restarting Rust Analyzer so it picks up the updated database schema.

Return to the repository root:

```sh
cd ..
```

### 4. Install frontend dependencies

From the repository root:

```sh
pnpm install
```

This installs the JavaScript and TypeScript dependencies for the frontend and development tooling.

### 5. Start Derbe

Make sure Docker is running and PostgreSQL is available, then run:

```sh
pnpm dev
```

This starts the development environment:

- Waits for PostgreSQL to become available on port 5432.
- Starts the Axum backend using `cargo-watch`.
- Waits for the backend to become available on port 8001.
- Starts the Vite frontend.

Open the application in your browser:

**http://localhost:4200**

After `./reset_db.sh`, sign in with either local demo account (every seeded account's password is password):

| Role | Email | Password |
|---|---|---|
| Admin | admin@example.com | password |
| Regular user | employee@example.com | password |

These accounts are for local development only.

### Leave assistant (optional)

The assistant (round button, bottom right) answers who is off and prepares a leave request or a cancellation for you to confirm. Admins and managers can also accept, reject or ask for more information on the requests waiting for them. Nothing changes until you press Confirm, which goes through the same endpoints as the rest of the app.

It calls the Claude API with an API key from the [Claude Console](https://platform.claude.com/), billed to the Console organisation under Anthropic's Commercial Terms. To try it locally, add `ANTHROPIC_API_KEY=…` to `derbe-backend/.env`. Use a key from a workspace with a small spend limit. For production, see step 6 of [DEPLOYMENT.md](DEPLOYMENT.md). Without a key, the rest of the app works and the assistant reports that it is unavailable.

Each employee can send 30 messages a day. The `agent_usage` table counts each employee's messages and tokens per day. The cost is on the Console's usage page.

The backend API listens on:

**http://127.0.0.1:8001**

### Running the services independently

You can also start the frontend and backend separately.

| Command | Description |
|---|---|
| `pnpm dev` | Starts the full application |
| `pnpm dev:backend` | Starts the Rust backend |
| `pnpm dev:frontend` | Starts the Vite frontend |

The frontend requires the backend to be running for API functionality.

### Frontend configuration

The frontend uses `VITE_API_BASE_URL` to configure the backend API address.

By default, the local backend listens on port 8001.

To use a different backend address, configure:

```sh
VITE_API_BASE_URL=http://127.0.0.1:8001
```

The backend port can be changed using `APP_PORT`.

## Frontend development

Run these commands from the repository root.

| Command | Description |
|---|---|
| `pnpm typecheck` | Checks TypeScript types |
| `pnpm lint` | Runs Biome checks |
| `pnpm knip` | Finds unused files and dependencies |
| `pnpm build` | Builds the production frontend |
| `pnpm check:quality` | Runs typecheck, lint and knip |

Run the quality checks before submitting frontend changes:

```sh
pnpm lint:fix
pnpm check:quality
pnpm build
git status
git diff
git add .
git commit -m "Your commit message"
git push
```

### Exporting TypeScript bindings

Rust DTOs and enums are the source of truth for API contracts.

After changing Rust DTOs or enums, regenerate the TypeScript bindings:

```sh
cd derbe-backend
cargo run --bin export_bindings
```

Generated TypeScript declarations live in:

```text
derbe-frontend/src/bindings
```

Do not edit generated binding files manually.

## Deployment

Production runs on a Hetzner VPS with Docker Compose, nginx and certbot. See [DEPLOYMENT.md](DEPLOYMENT.md).

## Architecture

Backend is a Cargo workspace. `derbe-backend` assembles HTTP routes and runtime; `derbe-core` owns shared state, errors, configuration, session identity, and shared domain types. Each backend feature lives in its own crate under `derbe-backend/crates/` (`derbe-auth`, `derbe-divisions`, `derbe-email`, `derbe-employees`, `derbe-leave_requests`, `derbe-leave_types`, and `derbe-locations`). All workspace packages use Rust edition 2024.

```text
React pages
    |
TanStack Query
    |
TypeScript API client
    |
Axum API
    |
PostgreSQL

Rust DTOs and enums
    |
    ts-rs
    |
Generated TypeScript bindings
```
