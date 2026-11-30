# Protein Calculator and Counter

Track protein, hit your daily goal, and see your progress add up. A React app
with on-device barcode and food-photo scanning, and nutrition lookups from Open
Food Facts and TheMealDB.

The app talks to **its own server and nothing else**. The server proxies and
caches those two nutrition services, so there is no third-party credential
anywhere in the project, and the browser's Content-Security-Policy stays at
`connect-src 'self'`.

## Stack

| Layer    | Tech |
| -------- | ---- |
| Client   | React 18, TypeScript, Vite, Capacitor 8 (Android + iOS), TensorFlow.js (mobilenet), html5-qrcode |
| Server   | Rust, Axum, SQLx (MySQL/SQLite), Tokio |
| Auth     | Email sign-in codes, device codes (RFC 8628), optional passwords. Argon2id hashing, opaque revocable bearer sessions, per-endpoint rate limits, per-account lockout |
| Email    | Any standard SMTP server. No provider SDK |
| Storage  | MySQL 8.4 in production (InnoDB, utf8mb4); SQLite locally and in tests |
| Edge     | Docker Compose, Caddy (automatic HTTPS) |
| CI/CD    | GitHub Actions |

There is no Firebase, no MongoDB, and no paid API key. The only secrets are two
random values you generate yourself.

## Repository layout

```
client/    React app (Vite build). android/ and ios/ are Capacitor projects.
server/    Rust API (Axum + SQLx) and tests. Also serves the built client from
           server/static. src/db/ holds the storage layer: one contract, two
           backends (MySQL and SQLite). Copy server/.env.example to server/.env
           to configure it.
docker-compose.yml   Production stack: Caddy + server + MySQL
Caddyfile            HTTPS reverse proxy config
.env.prod.example    Template for production secrets (copy to .env)
```

## Local development

```bash
# Terminal 1 -- API (Rust)
cd server
cargo run                         # http://localhost:5000

# Terminal 2 -- client (proxies /api to :5000)
cd client
npm install
npm run dev                       # http://localhost:5173
```

With no SMTP configured the sign-in code is written to the server log instead of
being emailed, so you can copy it from the terminal. `EXPOSE_DEV_CODES=true` also
returns it in the API response, which is convenient for tests and never active in
production.

Storage defaults to a SQLite file at `server/data/protein.db`. To develop against
MySQL instead, set `DATABASE_URL` in `server/.env` and start only the database:

```bash
docker compose up -d db          # from the project root
```

The Vite proxy follows the server's `PORT`. If you move the API off 5000, set
`API_PROXY_TARGET` to match or the client's requests will go nowhere.

### Tests

```bash
cd server
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test                        # unit, DSN, DB smoke, and HTTP smoke tests

cd ../client
npx tsc --noEmit && npm run build
```

The server tests run on SQLite in memory and use a stub transport for Open Food
Facts and TheMealDB, so they need no network, no credentials, and no database
server. That is deliberate: the suite has to be runnable on a laptop and in CI
without standing anything up. `tests/db_smoke.rs` exercises the storage layer,
`tests/dsn.rs` the MySQL DSN parser, and `tests/http_smoke.rs` boots the whole
Axum app and asserts the JSON contract of every route.

## Building the apps

The browser build calls the API on its own origin, so it needs no configuration.

The Android and iOS builds are loaded from disk and have no origin of their own,
so they need the absolute https address of the deployed server. They also need
the operator details that appear in the in-app legal pages and on the store
listings:

```bash
cd client
cat > .env.production <<'EOF'
VITE_API_URL=https://your-domain.example/api
VITE_LEGAL_NAME=Your Company Ltd
VITE_LEGAL_SHORT_NAME=Your Company
VITE_LEGAL_DOMAIN=your-domain.example
VITE_LEGAL_EMAIL=support@your-domain.example
VITE_LEGAL_COUNTRY=Ireland
VITE_LEGAL_ADDRESS=1 Example Street, Dublin, D01, Ireland
VITE_LEGAL_VAT=IE1234567X
EOF
npm run cap:sync:native              # build + copy into both native projects
npm run cap:android                   # then open Android Studio
```

`client/src/api.ts` refuses to start on a device if `VITE_API_URL` is missing or
not `https`, rather than letting every request fail silently.

| Command | What it does |
| ------- | ------------ |
| `npm run build` | Build the web assets into `client/dist` |
| `npm run cap:sync` | Build the web assets and copy them into both native projects |
| `npm run build:native` | Build the web assets for a device: refuses to build unless `VITE_API_URL` and the legal details are present |
| `npm run cap:sync:native` | `build:native` followed by `npx cap copy` into both native projects |
| `npm run cap:android` | Sync, then open Android Studio |
| `npm run cap:ios` | Sync, then open Xcode (macOS only) |
| `npm run android:apk` | Sync, then assemble a debug APK from the command line |
| `npm run android:apk:native` | `cap:sync:native`, then assemble the debug APK |

The client reads its configuration at build time, so `.env.production` has to
exist before the build that goes into the store.

### Where the operator details end up

| Variable | Where it shows up |
| -------- | ----------------- |
| `VITE_LEGAL_NAME` | The legal pages, the privacy manifest, the store listing privacy policy |
| `VITE_LEGAL_SHORT_NAME` | The imprint and the short form in the privacy page |
| `VITE_LEGAL_DOMAIN` | Links in the legal pages and the address of the deployed site |
| `VITE_LEGAL_EMAIL` | The contact address for support and security reports |
| `VITE_LEGAL_COUNTRY` | Which country's law the privacy page says applies |
| `VITE_LEGAL_ADDRESS` | The postal address that both stores require |
| `VITE_LEGAL_VAT` | The VAT number, when there is one. Left out of the pages when empty |

Both stores read the privacy policy from a public URL, so
`https://your-domain.example/privacy` has to resolve. The server serves that
route from the built client, and `client/src/main.tsx` routes it to the legal
page both in the browser and in the app.

Signing is not set up. Before publishing you need an Android upload keystore and
an Apple team, bundle id, and provisioning profile. The ids are already
`com.proteincounter.app` in `client/capacitor.config.ts`.

Apple may reject a thin wrapper of an existing site under App Store guideline
4.2. To keep the review simple, point it at a domain that serves this app and
fill in the legal details above first.

## Store submission

Both stores reject an app whose reviewer cannot get past the sign-in screen, so
there is a seeded demo account:

| Field | Value |
| ----- | ----- |
| Email | `demo@protein.app` |
| Password | `ProteinDemo2026!` |

It is created by the `seed_demo_user` binary, which is safe to re-run and
replaces the password each time.

```bash
# On the production host, against the MySQL the server uses:
docker compose exec server ./seed_demo_user

# Locally, with the SQLite file the dev server uses:
cd server
cargo run --bin seed_demo_user
```

Give those credentials in the "Notes for review" field of both listings, and
keep the account alive for as long as the app is listed.

### What the stores will ask

| Question | Answer |
| -------- | ------ |
| Privacy policy URL | `https://your-domain.example/privacy` |
| Account deletion | In-app, from Settings -> Privacy -> Delete account. There is no web form, so answer "in-app" and not "by email" |
| Sign-in required | Yes. Give the demo account above |
| Tracking | No. There is no analytics, no advertising SDK, and no third-party tracker in the bundle |
| Ads | No |
| In-app purchases | Optional paid plans (Pro $4.99/mo, Team $9.99/mo). This build does not process payments; plan selection is stored locally, and real billing would run through the stores |

App Privacy (iOS) and Data safety (Android) should match
`client/ios/App/App/PrivacyInfo.xcprivacy`, which already declares:

- **Data collected**: email address, name, health and fitness data, and a user
  id. All of it is linked to the user, used only for app functionality, and not
  used for tracking.
- **Tracking**: off, with an empty list of tracking domains.
- **Required reason APIs**: none, so the manifest declares an empty list.

That is correct as long as nothing is added later that phones home. Adding an
analytics SDK means updating the manifest, the App Privacy answers, and the Data
safety form together.

The app asks for the camera (barcode scanning) and the photo library (meal
photos). Both are optional and the app works without them; the camera is
declared `required="false"` in `client/android/app/src/main/AndroidManifest.xml`
so the listing is not hidden from devices without one.

Export compliance is already answered: `ITSAppUsesNonExemptEncryption` is `false`
in `client/ios/App/App/Info.plist`, because the app only uses the system's
HTTPS.

`/.well-known/security.txt` is generated by the server from
`SECURITY_CONTACT_EMAIL`, so it cannot drift from the store listings. Set that
variable rather than editing a file.

## Configuration

See `.env.prod.example` for the server. The client's variables, `VITE_API_URL`
and the `VITE_LEGAL_*` set, are described in `client/.env.example`.

| Variable | Notes |
| -------- | ----- |
| `JWT_SECRET` | Long random string. The server **refuses to start** in production while it is unset or too short. `openssl rand -base64 48` |
| `ENCRYPTION_KEY` | Base64 32-byte key. Profile numbers are AES-256-GCM encrypted at rest; required in production. `openssl rand -base64 32`. Rotating it makes existing profile data unreadable |
| `MYSQL_PASSWORD` / `MYSQL_ROOT_PASSWORD` | Credentials for the `db` service. Required; the `db` service will not initialise without them |
| `DATABASE_URL` | Set by Compose from the above. **Required in production**; the server refuses to start on SQLite there |
| `DATABASE_POOL_SIZE` | Connections the app may hold open. Default 10, against MySQL's own 200 |
| `PUBLIC_URL` / `CLIENT_URL` | The site's https origin. Used for device-code links and CORS |
| `SMTP_*` | Any SMTP server. A Gmail address needs an app password, not the account password |
| `MAILER_TRANSPORT` | `smtp`, `log`, or `auto` |
| `FOOD_CACHE_TTL_SECONDS` | How long an upstream answer is reused. Default 24h |
| `TRUST_PROXY_HOPS` | Number of proxies setting `X-Forwarded-For`. Caddy is one. Raising it wrongly lets a client spoof its address and dodge the rate limits |
| `RATE_LIMIT_ENABLED` | Load-bearing for the verification endpoints. Leave it on |
| `SECURITY_CONTACT_EMAIL` | The contact address in `/.well-known/security.txt` |

## Sign-in

There are three ways in, and no third-party identity provider.

1. **Email code.** Enter an email; a six-digit code arrives. Exchanging it for a
   session is the verification event, so the account is verified by proof of
   inbox access rather than by a clickable link.
2. **Password**, if the account has one. Optional, and addable later.
3. **Device code.** The app shows a short code and a URL; open it in any browser,
   sign in there, and approve. This is the path for a device with no mail client.

Signup answers the same way whether or not the address already has an account, so
the endpoint cannot be used to discover who has signed up.

## Production deployment (single VPS, Docker Compose + Caddy)

Everything runs on one server; Caddy issues and renews Let's Encrypt
certificates automatically. The image builds the client and the Rust server
serves it, so there is one origin and one CSP.

### 1. Server setup

- Any VPS with Docker + Compose v2 (Ubuntu 22/24 recommended).
- A DNS **A record** pointing your domain at the VPS public IP.
- Firewall open on ports **80** and **443** only.

```bash
sudo apt update && sudo apt install -y docker.io docker-compose-v2
sudo systemctl enable --now docker
```

### 2. Get the code

```bash
mkdir -p ~/apps && cd ~/apps
git clone <your-repo-url> protein-counter && cd protein-counter
```

### 3. Configure environment

```bash
cp .env.prod.example .env
openssl rand -base64 48   # JWT_SECRET
openssl rand -base64 32   # ENCRYPTION_KEY
openssl rand -hex 32      # MYSQL_PASSWORD
openssl rand -hex 32      # MYSQL_ROOT_PASSWORD
nano .env                 # paste all four, set DOMAIN and the SMTP_* values
```

Use `-hex`, not `-base64`, for the MySQL passwords: Compose interpolates
`MYSQL_PASSWORD` into the `DATABASE_URL` it hands the app, and base64 routinely
contains `/` and `+`, which would break the DSN.

The server boots with `NODE_ENV=production` and aborts if `JWT_SECRET` or
`ENCRYPTION_KEY` are missing, if `PUBLIC_URL` is not https, if
`SECURITY_CONTACT_EMAIL` is still the placeholder, if a configured CORS origin
is not https, if `RATE_LIMIT_ENABLED` is off, or if `DATABASE_URL` does not
point at MySQL.

Port **3306 is never published.** MySQL sits on an internal Compose network that
only the app is attached to, so it is unreachable from the host and from the
internet even if a firewall rule is missing.

### 4. Launch

```bash
docker compose up -d --build
docker compose ps          # caddy, db and server all healthy
```

`db` is reported healthy only once MySQL is answering queries, so a successful
`compose ps` means the app really did complete its migrations against a live
server rather than crashing into a restart loop. The `server` image is a small
static Rust binary on `debian:bookworm-slim`, health-checked with `curl`.

The client's `VITE_API_URL` is intentionally empty in this image: the browser
calls `/api/...` on the same origin the site was served from, so CORS never
applies and no URL is baked into the bundle. The packaged app cannot use a
relative URL, which is why the native build sets an absolute one and the server
allows the local scheme the app is loaded from.

### 5. Updates

```bash
cd ~/apps/protein-counter
git pull --ff-only
docker compose up -d --build
```

`.github/workflows/deploy.yml` automates this over SSH -- set repo secrets
`VPS_HOST`, `VPS_USER`, `VPS_SSH_KEY`.

### 6. Backups

Everything lives in MySQL. Dump it with `mysqldump`, which takes a consistent
snapshot without stopping the app.

Compose reads `.env` for interpolation but does not export it into your shell, so
source it first or the credentials come out empty:

```bash
set -a; . ./.env; set +a
docker compose exec -T db \
  mysqldump -u"$MYSQL_USER" -p"$MYSQL_PASSWORD" --single-transaction \
  --routines --triggers "$MYSQL_DATABASE" > "protein-$(date +%F).sql"
unset MYSQL_PASSWORD MYSQL_ROOT_PASSWORD
```

`--single-transaction` is what makes the dump safe to take while the server is
running; without it a write in flight can produce a dump that will not restore.
Neither password appears in the `ps` output of other users on the box for long
(`mysqldump` warns about this; a `--defaults-extra-file` is the fix if that
matters to you).

To copy the raw volume instead, stop the app first so the files are quiescent:

```bash
docker compose stop server
docker run --rm -v proteinCounter_db_data:/from -v "$PWD":/to alpine \
  tar czf /to/protein-$(date +%F).sql.gz -C /from .
docker compose start server
```

Restoring from a dump:

```bash
set -a; . ./.env; set +a
docker compose exec -T db \
  mysql -u"$MYSQL_USER" -p"$MYSQL_PASSWORD" "$MYSQL_DATABASE" < protein-2026-01-31.sql
```

The `db_data` volume is the only thing in this stack worth backing up. Nothing
else holds state: the app container is disposable and the client is static.

### 7. Database schema changes

The schema is created on first boot and recorded in `schema_migrations`. To add a
column, add a migration name to the `steps` list in `server/src/db/mod.rs` and
write its statements in `server/src/db/schema.rs` for each dialect, then
redeploy. The step runs once and is skipped on every boot after that, so it is
safe to leave in place.

A step must be idempotent: SQLite has no `ADD COLUMN IF NOT EXISTS`, so the
existing pattern is to probe with `PRAGMA table_info` first. See
`MIGRATION_0002_USERS_DEVICE_NAME` for the shape.

## Going live checklist

- [ ] Real `DOMAIN` in `.env`, site reachable over HTTPS with valid Caddy certs
- [ ] `JWT_SECRET` and `ENCRYPTION_KEY` generated and set
- [ ] `SMTP_*` configured and a real sign-in code confirmed to arrive
- [ ] `SECURITY_CONTACT_EMAIL` set in `.env` (it feeds `.well-known/security.txt`)
- [ ] `client/.env.production` written with `VITE_API_URL` and every
      `VITE_LEGAL_*` value, then `npm run cap:sync:native`
- [ ] `https://<domain>/privacy` opens the privacy page, and the in-app legal
      pages name the real operator (no placeholders left)
- [ ] Demo account seeded and its credentials pasted into both store listings
- [ ] In-app account deletion tested from the packaged app, not just the browser
- [ ] Set `client/public/.well-known/assetlinks.json` to the real SHA-256
      fingerprint of your Android signing certificate, if you keep the
      installable web app as well as the native one
- [ ] Smoke-test signup -> code -> verify -> profile save on the live domain
- [ ] (App stores) Signing set up, privacy answers copied from the section above,
      and the store listing assets uploaded

## Security notes

- Content-Security-Policy with a per-request nonce; `'unsafe-inline'` is not
  allowed for scripts. `connect-src 'self'`: the browser cannot reach any
  third-party API even if one is added by mistake
- `Cross-Origin-Opener-Policy`, `Cross-Origin-Resource-Policy`,
  `X-Permitted-Cross-Domain-Policies`, and `Cache-Control: no-store` on `/api`
  responses, so account data is not framed, shared, or cached
- The static file fallback only accepts plain path segments; `..`, absolute
  paths, and Windows prefixes are rejected rather than joined onto the build
  directory
- Rate-limiter and lockout state is capped and pruned, so a flood of unique
  addresses or emails cannot grow memory without bound
- `/api/auth/check-email` is rate limited and returns only `exists` and
  `hasPassword`, never the account's name
- Session tokens are opaque, signed, hashed at rest, and individually revocable;
  logout revokes server-side rather than only clearing the browser
- Argon2id password hashing with parameters set in configuration, and a dummy
  hash verified against for unknown accounts so response timing cannot
  distinguish "no such user" from "wrong password"
- Profile numbers encrypted at rest with AES-256-GCM
- Verification codes are exactly six digits, stored hashed, single use, and rate
  limited per IP and per account
- Rate-limit buckets are namespaced per endpoint, so exhausting the login budget
  cannot be used to unlock the verification budget
- Android backups and device-to-device transfer are disabled, so the session
  token is not carried onto another device
- The service worker never caches `/api`; an installed app cannot serve a stale
  auth or nutrition response
- `security.txt` and `robots.txt` served; structured audit logging with user id

## License

See the `LICENSE` file. (Note: it is currently empty -- choose a license before
publishing if you want to grant reuse rights.)