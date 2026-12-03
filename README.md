# cs-auth-service

Authentication service written in Rust ([Actix Web](https://actix.rs)).

- Email / phone + password registration with confirmation link, login, password reset
- Google and Facebook OAuth2 login (PKCE + CSRF state)
- Cookie based sessions (signed cookie, session data in Redis)
- Users in MongoDB with a Redis cache in front of it
- Confirmation emails via AWS SES

## Requirements

- Rust (stable)
- Redis and MongoDB (`docker-compose.yml` starts both)

## Quick start

```bash
cp env.example .env     # fill in the values, see "Configuration"
docker compose up -d redis mongodb
cargo run
```

The service listens on `SERVER_ADDRESS:SERVER_PORT` (`0.0.0.0:8080` by default).
`docker compose up --build` also builds and starts the service itself.

## Configuration

All settings are environment variables (a `.env` file is loaded automatically),
`env.example` lists every variable the service reads. The service panics on start if a required one is missing.

| Group | Variables |
| --- | --- |
| Server | `SERVER_ADDRESS`, `SERVER_PORT` |
| Redis | `REDIS_HOST`, `REDIS_PORT`, `REDIS_*_DATABASE` (one database per cache) |
| MongoDB | `MONGODB_*` |
| Session | `SESSION_TTL_SEC`, `SESSION_COOKIE_KEY` (at least 64 bytes), `SESSION_SAME_SITE` |
| Email/password | `APP_ID`, `AUTH_CALLBACK_URL`, `FORGOT_PASSWORD_CALLBACK_URL`, `JWT_SECRET`, token and code TTLs |
| Google / Facebook | `GOOGLE_*`, `FACEBOOK_*` |
| AWS SES | `AWS_FROM_ADDRESS`, `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY`, `AWS_REGION` |

### Debug mode

`DEBUG_MODE=true` makes `register` and `forgot-password` return the confirmation `code` and link in the response,
so flows can be tried without reading emails. It is off by default. **Never enable it in production**: anyone could confirm an email they do not own.

## API

Routes are served under `/auth` (the OpenAPI description is in [`SERVICE_API.yml`](SERVICE_API.yml),
a Postman collection is in `CDK-AUTH.postman_collection.json`).

| Method | Path | Description |
| --- | --- | --- |
| POST | `/auth/cdk-platform/register` | Start registration, sends a confirmation link |
| GET | `/auth/cdk-platform/callback?code&state` | Confirm registration, creates the session |
| POST | `/auth/cdk-platform/login` | Login with email/phone and password |
| POST | `/auth/cdk-platform/forgot-password` | Send a password reset link |
| POST | `/auth/cdk-platform/forgot-password-callback?code&state` | Set a new password |
| GET | `/auth/google/login`, `/auth/google/callback` | Google OAuth2 |
| GET | `/auth/facebook/login`, `/auth/facebook/callback` | Facebook OAuth2 |
| GET | `/auth/user/me` | Current user |
| GET | `/auth/logout` | Logout |
| GET | `/status` | Health check |

Errors are returned as `{"error": "..."}`. Client errors use 4xx, failed external APIs 502,
unavailable Redis/MongoDB 503; details of server errors are logged, not returned.

## Tests

```bash
cargo test   # fast tests on in-memory fakes, no external services needed
cargo e2e    # integration tests against live Redis and MongoDB (alias of `cargo test --features e2e`)
```

Redis, MongoDB and the email sender are hidden behind traits (`CacheBackend`, `UserStore`, `Notifier`),
so handler tests run the real routes and session middleware on in-memory implementations (see `src/tests`).

## Project layout

```
src/
  app/
    handlers/      HTTP handlers
    middlewares/   session middleware
    providers/     Google, Facebook, email/password auth, notifications
    services/      user, session, cache, storage
    repositories/  user (MongoDB + cache) and session (Redis)
    models/        User, Session, profiles, tokens
  config/          configuration read from the environment
  tests/           in-memory fakes, handler and unit tests
shared_lib/        small validation helpers
```
