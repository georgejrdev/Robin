# INSTRUCTIONS FOR ENVIRONMENT AND SECRETS

## SCOPE
These rules apply to every file that reads configuration from the environment and to every secret the project touches: local run, tests, CI, and deployment.

## FILES
- `.env` is local. It is ignored by git, never committed, never shared, and never attached to an issue.
- `.env.example` is committed. It lists every key the code reads, with a safe placeholder and no real value:
  ```sh
  # .env.example
  DATABASE_URL=postgres://user:password@localhost:5432/app
  DATABASE_PASSWORD=change-me
  ```
- `.gitignore` covers `.env` and `.env.*`, except `.env.example`.
- No per-environment file is committed. `.env.production` is not a template; production values live in the provider.
- Code and `.env.example` stay in sync: a key read by the code exists in the example, and a key in the example is read somewhere. A stale example is a bug.

## SECRETS
- Never print, log, commit, paste into a chat, or send a secret to a third-party tool.
- An agent may read `.env.example` and list key names. It must not open `.env` to reproduce a value.
- A secret that reached a commit, a log, a screenshot, or a build artifact is compromised: rotate it. Removing it from history is not rotation.
- No secret in a default value, fixture, seed, snapshot, or documentation example.
- Separate configuration from secret. A URL, a port, and a feature flag are configuration; a password, a token, and a private key are secrets. Only secrets go to the provider's secret store.
- Tests use fixtures and fakes. Never production data, never real credentials.

## LOADING
- Precedence: process environment first, `.env` second (local only).
- Read the environment in one place. The rest of the code receives a typed configuration object through the constructor, never a scattered `getenv`.
- Fail fast: a missing required key stops startup with a message naming the key. A default value must never mask a missing secret.
- Validate and type the values at startup, so an invalid port or URL fails before the first request.
- Document the required keys and the loading order in `docs/human_guide`, not only in the code.

## PER STACK
- **Java/Spring:** `application.yml` references `${DATABASE_PASSWORD}`; `.env` is loaded by the IDE run configuration or a dev-only loader; `@ConfigurationProperties` validates the bound values.
- **Node:** `dotenv` loads `.env` in development only; a single `config` module reads `process.env` and validates it with a schema.
- **Python:** `python-dotenv` loads `.env` in development only; a settings module reads `os.environ` and validates it (for example, with `pydantic-settings`).

## CI AND DEPLOY
- Secrets come from the provider's secret store, injected at runtime and masked in logs. Never echoed, never passed as a plain command argument.
- A pull request from a fork does not receive secrets.
- A test that needs a secret is an integration test with its own gate and fixtures.

## DEFINITION OF DONE (ENVIRONMENT)
- [ ] `.env` is ignored and absent from the diff.
- [ ] `.env.example` lists every key, with placeholders and no real value.
- [ ] No secret is printed, logged, committed, or used in a test.
- [ ] Required keys are validated at startup with a clear failure message.
- [ ] The required keys and the loading order are documented in `docs/human_guide`.

## WHAT NOT TO DO
- Do not commit `.env`, `.env.local`, or any file with a real credential.
- Do not put a real value in `.env.example`.
- Do not give a secret a default value.
- Do not read the environment from many places.
- Do not remove a leaked secret from history and call it fixed; rotate it.
- Do not paste environment output into an issue, a commit, or a chat.
