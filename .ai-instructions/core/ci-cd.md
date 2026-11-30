# INSTRUCTIONS FOR CI/CD

## SCOPE
These rules apply to every file under `.github/workflows` and to every change the AI makes to the delivery pipeline of this repository. When the project uses another CI provider, the same principles apply to the equivalent pipeline definition.

## GENERAL PRINCIPLES
- The pipeline must be reproducible locally: every check that runs in CI must be invocable with a single documented command on a developer machine (e.g., `npm run lint`, `make test`).
- CI must call the project's own scripts, never an inline reimplementation of them. If a check is not reachable through a script, add the script instead of duplicating the command inside the workflow.
- The only legitimate CI-only steps are the ones that genuinely depend on the runner (service containers, virtual displays, code signing, artifact publishing).
- Fail fast: the cheapest checks run first, so a typo fails in seconds instead of after a full test suite.
- Every job has a single responsibility and a stable name. Job names are contract: they become the required status checks configured in the branch protection.
- Pipelines are deterministic and idempotent: same commit, same result. Re-running a workflow must never produce a different artifact or a duplicate release.
- The pipeline is the gate, not the first place an error is discovered. The AI runs the same commands locally before pushing (see core/written-tests.md, THE LOCAL EXECUTION RULE).

## WORKFLOW FILES AND NAMING
- One workflow file per responsibility, named after it: `ci.yml`, `release.yml`, `deploy.yml`, `docs.yml`.
- Never build a single workflow that lints, tests, and publishes a release. Validation and publication are different concerns with different triggers and different permissions.
- `name:` is short, in Title Case, and in English (e.g., `name: CI`, `name: Release`).
- Step names are imperative and in English. The log must state what failed without opening the YAML (e.g., `Lint`, `Run tests with coverage`, `Validate tag matches the manifest version`).
- Split a workflow into multiple jobs only when there is a real reason (parallelism, different runner, different permissions, long build). Always connect them with `needs:` so a failure blocks the downstream job.

## TRIGGERS
- Continuous integration runs on `pull_request` and on `push` to the integration branch (`main`). The `pull_request` trigger is what protects the integration branch.
- Releases run only on tags:
  ```yaml
  on:
    push:
      tags:
        - 'v*'
  ```
- Never publish, deploy, or bump a version from a `push` to a branch. A release must be an explicit, deliberate act.
- `workflow_dispatch` is allowed only where a manual operation is legitimate: re-running a deployment, generating a snapshot, cleaning a cache.
- `schedule` (cron) is for maintenance jobs (dependency audit, cache warm-up), never a substitute for a gate on pull requests.
- Do not use `pull_request_target` unless the workflow must write to the repository from a fork, and then justify it in a comment on the file. See SECURITY AND PERMISSIONS.

## CONTINUOUS INTEGRATION (THE REQUIRED GATE)
The CI workflow runs, in this order, stopping at the first failure:
1. **Install with a frozen lockfile** — `npm ci`, `pnpm install --frozen-lockfile`, `yarn install --immutable`, `cargo build --locked`, `pip install -r requirements.txt --require-hashes`. A pipeline that resolves dependencies freely is not reproducible.
2. **Lint** — the project's linter script.
3. **Format check** — verify only, never rewrite files in CI (`prettier --check`, `ruff format --check`, `gofmt -l`).
4. **Type check** — when the stack has a type checker or a compile step that validates contracts.
5. **Tests with coverage** — the full relevant suite, with the coverage report produced in the same job.
6. **Build** — the same command used to produce the shipped artifact, so the build is validated and not just the source tree.
7. **End-to-end and other expensive suites** — only when the project has them; they run after the fast gate is green.

Additional rules:
- A step that is required locally is required in CI. Do not silently drop a check from the pipeline to shorten it.
- Coverage must be gated: the job fails below the project's configured threshold on new and changed code. Publishing the report is not enough.
- The coverage threshold is not lowered to make a build pass (see core/written-tests.md, COVERAGE).
- Services (databases, queues, brokers) are declared with `services:` and a health check, and the test step waits for readiness instead of sleeping.
- Upload test reports and coverage as artifacts so a failure can be diagnosed without reading raw logs.

## CONTINUOUS DELIVERY (RELEASE)
- The version is the source of truth in the manifest (`package.json`, `pyproject.toml`, `Cargo.toml`, etc.). The tag is derived from it and never disagrees with it.
- Tags are annotated, Semantic Versioning, prefixed with `v` (`v1.4.2`), and created on `main` after the merge, never on a task branch.
- The release workflow must validate the tag against the manifest version and fail when they differ:
  ```yaml
  - name: Read the manifest version
    id: version
    run: |
      VERSION=$(node -p "require('./package.json').version")
      echo "value=$VERSION" >> "$GITHUB_OUTPUT"

  - name: Validate tag matches the manifest version
    run: |
      EXPECTED_TAG="v${{ steps.version.outputs.value }}"
      if [ "${GITHUB_REF_NAME}" != "$EXPECTED_TAG" ]; then
        echo "Tag ${GITHUB_REF_NAME} does not match the manifest version (${EXPECTED_TAG})."
        exit 1
      fi
  ```
- The release job grants write permission only to itself, never to the whole workflow:
  ```yaml
  permissions:
    contents: write
  ```
- A released version is immutable. Never reuse a tag, never force-push a tag, never edit the artifact of a published release. Fixing a release means a new patch version and a new tag.
- Released artifacts must fail loudly when missing:
  ```yaml
  - uses: actions/upload-artifact@v4
    with:
      name: app-linux
      path: dist/*.AppImage
      if-no-files-found: error
      retention-days: 7
  ```
- The release is created with `gh release create` (preinstalled on runners) or a SHA-pinned action. Never with an unpinned convenience action.
- The release body is generated from the merged commits and follows the commit types defined in core/commits-and-branches.md.
- A release runs the same validation as CI. Publishing an artifact that was never tested is forbidden.
- The AI never creates or pushes a tag, and never triggers a release, without an explicit request from the user. This is a publication act, not a routine change.

## SECURITY AND PERMISSIONS
- Default to read-only at the top of every workflow and escalate per job:
  ```yaml
  permissions:
    contents: read
  ```
- The checkout must not leave credentials in the workspace when the job does not push:
  ```yaml
  - uses: actions/checkout@v4
    with:
      persist-credentials: false
  ```
- First-party actions (`actions/*`, `github/*`) are referenced by major version tag (`@v4`). Third-party actions are pinned to a full commit SHA with the human-readable version in a comment, because a tag can be moved under the repository.
- Never interpolate untrusted context directly into a `run:` block. Values from `github.event.*`, `github.head_ref`, and `inputs.*` are attacker-controlled; pass them through `env:` and quote the variable in the shell.
- Secrets are read only from `secrets.*` or, preferably, obtained through OIDC short-lived credentials. Never echo, never print in a debug step, never place a secret in an `if:` condition, a job name, or an artifact.
- A workflow triggered by `pull_request` from a fork has no access to secrets, and must never be given any.
- Production deployments are protected by a GitHub `environment` with required reviewers. No secret reaches a production job without that gate.
- Do not add `permissions: write-all` and do not rely on the repository's default token permissions.

## EFFICIENCY AND RELIABILITY
- Every workflow declares `concurrency`, cancelling superseded runs for validation and preserving them for publication:
  ```yaml
  concurrency:
    group: ${{ github.workflow }}-${{ github.ref }}
    cancel-in-progress: true
  ```
  Release and deploy workflows use `cancel-in-progress: false`, so a deployment in progress is never interrupted.
- Every job declares `timeout-minutes`. A hung runner must fail, not consume the queue.
- Caching is keyed on the lockfile (`hashFiles('**/package-lock.json')`, `Cargo.lock`, etc.), never on the source tree, so a cache hit means "same dependencies".
- A build matrix exists only to cover combinations the project actually supports. Do not multiply jobs for environments nobody uses.
- Matrix jobs use `fail-fast: true`, so one broken combination cancels the rest.
- Flakiness is root-caused, not retried. `sleep`, blind retries, and `continue-on-error` are forbidden as a way to make a run pass (see core/written-tests.md, FLAKY TESTS).
- Artifacts declare an explicit `retention-days`; nothing is kept forever by accident.
- Pin the runtime from a single source of truth in the repository (`.nvmrc`, `.node-version`, `.python-version`, `.tool-versions`) instead of hardcoding the version a second time in the workflow:
  ```yaml
  - uses: actions/setup-node@v4
    with:
      node-version-file: .nvmrc
      cache: npm
  ```
  When the chosen file is one the setup action cannot parse (e.g., `.tool-versions`), extract the version in a step and pass it as an output, so the version still lives in exactly one file.
- When the version must appear literally, it must match the file and be updated in the same change.
- Action versions are explicit and reviewed. Dependency automation (Dependabot or Renovate) keeps pinned actions and pinned runtimes current; do not leave a pipeline frozen on a deprecated runner image.

## AGENT RULES (NON-NEGOTIABLE)
- The AI must never make a pipeline green by weakening it. Removing or renaming a failing step, adding `continue-on-error`, appending `|| true`, using `--no-verify`, disabling a workflow (`if: false`, deleting the file, renaming it to `.yml.disabled`), broadening `permissions`, or narrowing the trigger are all forbidden ways to hide a real failure.
- If a gate breaks, the code is wrong, not the gate. The same rule that protects legacy tests protects the pipeline.
- Exceptions exist only for a genuinely incorrect check, and require the same process as an incorrect legacy test: document the reason, obtain explicit authorization, and make the change in its own `ci:` commit.
- Before editing, read the existing workflows and extend them. Never replace a working pipeline by a rewritten one without understanding what each job protects.
- The AI must not create a new workflow or rename a job without warning the user: job names are required checks configured outside the repository, in the branch protection.
- The AI must not invent secrets or assume they exist. List the required secrets and settings for the user to configure.
- The AI must validate workflow changes before pushing: `actionlint` when available, plus a YAML syntax check. Invalid YAML must not reach the remote.
- The AI must run locally the checks it added to the pipeline, and report the result. A pipeline is not verified by reading it.
- Every pipeline change is a `ci:` commit (see core/commits-and-branches.md). Breaking changes to the pipeline follow the same `!` and `BREAKING CHANGE:` footer convention.

## DEFINITION OF DONE (CI/CD)
A pipeline change is done only when:
- [ ] The same commands run locally and in CI, through the project's scripts.
- [ ] CI runs on `pull_request` and on `push` to `main`, with lint, format check, type check, tests with coverage, and build.
- [ ] Job names are stable and match the required checks in the branch protection.
- [ ] Every workflow declares `permissions` and `concurrency`; every job declares `timeout-minutes`.
- [ ] Third-party actions are pinned by SHA; runtime versions come from a single source of truth.
- [ ] No secret is echoed, hardcoded, or placed in an `if:` condition.
- [ ] Releases run only from `v*` tags, validate the tag against the manifest version, and publish immutable artifacts with `if-no-files-found: error`.
- [ ] The workflow file passes a YAML check (`actionlint` when available).
- [ ] The user was told about any new secret, environment, or required check.

## WHAT NOT TO DO
- Do not make CI green by removing, weakening, or skipping checks.
- Do not add `continue-on-error`, `|| true`, or retries to mask a real failure.
- Do not use `pull_request_target` to read secrets on a fork.
- Do not interpolate `github.event.*` or `inputs.*` directly into shell commands.
- Do not use `permissions: write-all` or rely on default token permissions.
- Do not publish from a branch push; publish from a tag.
- Do not reuse, move, or force-push a release tag.
- Do not duplicate project commands inside the workflow instead of calling the script.
- Do not hardcode a runtime version that already exists in `.tool-versions` or `.nvmrc`.
- Do not leave a pipeline running on a deprecated runner image or a stale action version.
- Do not create or push tags, or trigger a release, without an explicit request from the user.
