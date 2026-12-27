# PFM — Personal Finance Manager

[Italiano](README.md) · **English**

A self-hosted personal finance ledger written in Rust. A single binary serves
both the API and the frontend (SPA/PWA), backed by SQLite or MariaDB.

The interface is available in **Italian** and **English**.

## Features

- **Accounts and categories**: multiple accounts, per-user categories and tags, custom ordering.
- **Transactions and transfers** between accounts, with a register and computed balances.
- **Recurrences** (RRULE rules) that handle weekends and public holidays through
  configurable holiday calendars.
- **Credit cards**: statement closing and automatic charge of the cycle to the backing account.
- **Interest** on deposit accounts and, when a rate is set, on current accounts: daily calculation with 26% withholding tax. The net interest of deposits goes to the backing account.
- **Account fee rules**: account fees, stamp duty and commissions, with conditions and annual caps.
- **Budgets** with progress per period.
- **CSV import** with saved profiles and deduplication; **CSV export**.
- **Account sharing** between users with permission levels.
- **Multi-user with roles** (`admin` / `user`), impersonation and audit log.
- **PWA** with an offline queue for entering transactions.
- Built-in **scheduler** that realigns rules and cards at startup and then at regular intervals.

## Security

Argon2id password hashing, signed sessions, CSRF protection (double submit),
rate limiting on login and password change, security headers and a restrictive
CSP, trusted reverse proxy handling. See
[docs/security-checklist.md](docs/security-checklist.md) for the details.

## Architecture

A Cargo workspace made of layered crates:

| Crate | Role |
|-------|------|
| `pfm-domain` | Pure types and calculation engines (recurrences, cards, interest, fees, budgets, permissions), no I/O |
| `pfm-config` | Configuration loading (TOML file + environment variables) |
| `pfm-i18n` | Server-side translation catalogs (`en`, `it`) |
| `pfm-repo` | Database access (sqlx, SQLite and MariaDB) |
| `pfm-service` | Application logic |
| `pfm-http` | axum router, middleware (session, CSRF, rate limit, headers) and API routes |
| `pfm-app` | Executable: startup, migrations, setup wizard, graceful shutdown |

The frontend lives in [`web/`](web/) (vanilla JavaScript, with Bootstrap and
Chart.js bundled in `web/vendor/`). The SQL migrations are in
[`migrations/`](migrations/) and run at startup.

## Requirements

- Stable Rust toolchain (set in `rust-toolchain.toml`, MSRV 1.94)
- Optional, for `build.sh`: `node` (frontend checks and tests) and `python`
  (checks on DOM ids and i18n catalog parity)

## Quick start

```bash
git clone <repository-url> pfm
cd pfm
cargo run --release -p pfm-app
```

Then open <http://127.0.0.1:9999>.

On first start, with an empty database, the application shows a "setup
required" page. Start the setup wizard:

```bash
cargo run --release -p pfm-app -- --setup
```

The wizard is protected by a **one-time token** printed in the terminal: open
`http://127.0.0.1:9999/#t=<TOKEN>` (the fragment after `#` never travels over
the network) and create the administrator.

## Build

```bash
./build.sh        # Linux / macOS
./build.ps1       # Windows (PowerShell)
```

`build.sh` runs the static asset checks, `cargo fmt --check`,
`cargo clippy -- -D warnings` and the release build; the resulting executable is
`target/release/pfm-app`.

## Tests

```bash
cargo test --workspace
node scripts/frontend_test.js
```

## Command line options

| Option | Description |
|--------|-------------|
| `--config <PATH>` | Use a specific configuration file |
| `--host <ADDR>` | Override the listen address |
| `--port <PORT>` | Override the port |
| `--log-level <LEVEL>` | Override the log filter (e.g. `debug`, `warn`) |
| `--migrate` | Run the migrations and exit |
| `--setup` | Start the first-time setup wizard |
| `--help`, `--version` | Help and version |

## Configuration

Copy [`config.example.toml`](config.example.toml) (every entry is commented) to
`config.toml`, which git ignores because it holds the session secret:

```bash
cp config.example.toml config.toml
```

Precedence (highest first): **environment variables** › file › defaults.
Use `PFM_CONFIG` to point to a different file.

Environment variables use the `PFM_` prefix and `__` as separator:

```bash
PFM_SERVER__PORT=9000
PFM_DATABASE__ENGINE=mariadb
PFM_DATABASE__MARIADB_URL="mysql://user:pass@localhost:3306/pfm"
```

Main sections: `[server]`, `[database]` (SQLite or MariaDB), `[i18n]`,
`[static]` (files from disk or embedded in the binary), `[security]`,
`[logging]`, `[scheduler]`.

> **Important:** set a random `session_secret` of *your own* and do not commit
> it. Generate it with `openssl rand -hex 32` and put it in `config.toml`, or
> pass it as `PFM_SECURITY__SESSION_SECRET`. If it is left empty, an ephemeral
> key is generated and sessions do not survive a restart.

### MariaDB

You need MariaDB (tested with 11.4; MySQL is not supported) and an empty
database:

```sql
CREATE DATABASE pfm;
```

The tables are created on first start. There is no automatic data migration from
SQLite to MariaDB.

The two engines have separate migrations: `migrations/` (SQLite) and
`migrations/mariadb/`. Every new migration must be added to both, under the same
number. To run the same tests on a **disposable** MariaDB server (each test
creates a `pfm_test_…` database and leaves it there):

```bash
PFM_TEST_MARIADB_URL="mysql://root@127.0.0.1:3307" cargo test --workspace
```

## Behind a reverse proxy

With nginx or similar (see [`deploy/alpine/nginx-pfm.conf`](deploy/alpine/nginx-pfm.conf)):

```toml
[security]
trust_proxy     = true
trusted_proxies = ["<proxy ip>"]   # do not leave it empty in production
secure_cookies  = true              # Secure cookies + HSTS
```

Block direct access to the application port with a firewall: the backend speaks
plain HTTP.

## Deploying on Alpine Linux (LXC)

[`deploy/alpine/`](deploy/alpine/) contains a static musl build script, the
packaging, the installer, the OpenRC service, automatic backup to Google Drive
through rclone, and restore instructions. Read
[`deploy/alpine/README.txt`](deploy/alpine/README.txt) (in Italian) before
installing or upgrading: some migrations cannot be undone, so take a backup
first.

## Data

With the default configuration the SQLite database is `data/pfm.db` (WAL mode:
to copy it use `sqlite3 data/pfm.db ".backup '/path/to/copy.db'"`, do not copy
the `.db` file alone). The `data/` folder is ignored by git.

## License

[GNU Affero General Public License v3.0](LICENSE) (`AGPL-3.0-only`).

If you offer a modified version of the program to users over a network, section
13 of the AGPL requires you to make the corresponding source code available to
them.
