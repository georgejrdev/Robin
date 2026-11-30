# INSTRUCTIONS FOR CHANGE CONTROL

## SCOPE
Two classes of change are expensive to undo and therefore require the programmer's explicit approval: editing an existing test and changing a contract. This document defines what counts as approval, what counts as a test change, what counts as a contract, and how the decision is recorded.

## EXPLICIT APPROVAL
- Explicit approval is a message from the programmer that names the change, in the current task. Silence, a previous general approval, "do whatever you need", or an approval given for another task are not approval.
- Record the approval in the commit body:
  ```text
  Approved-by: <name>, <date>
  ```
  Use `George da Silva de Oliveira Júnior` as the default programmer.
- A contract change also gets a row in `docs/spec/SPEC.md` (decision and change history).
- One approval may cover a contract change and the test edits it requires, provided the message names both the contract and the tests.

## TEST CHANGES
- Any edit to an existing test requires prior approval, regardless of the test type: unit, integration, end-to-end, contract, snapshot, or fixture.
- The rule covers every edit that can change the outcome: an assertion, an expected value, a name, the structure, a fixture, a snapshot, `skip`, `only`, and deletion.
- Adding a new test never requires approval. Adding a test to cover a bug is required, not approved.
- Changing test configuration (runner, includes/excludes, timeout, coverage threshold) that alters execution or coverage counts as a test change.
- Never weaken a test to make new code pass. If a pre-existing test breaks, the new code is wrong, not the test.
- Never update a snapshot blindly. Inspect the diff first.
- An approved test change is committed as `test:` (or as the `test:` part of a change), never hidden inside a `feat:` or `fix:`.

## CONTRACTS
A contract is the closed list below. A change to any item needs approval:
1. **HTTP API:** route, method, request payload, response payload, status code, error shape.
2. **Command line:** command, flag, argument, output format, exit code.
3. **Public library API:** exported symbol, signature, and documented behavior.
4. **Own file format:** lock, configuration, and `DESIGN.md` structure.
5. **Database:** schema, column, constraint, index that changes a query contract, and migration order.
6. **Events and messages:** name, payload, and semantics.
7. **Configuration:** key names and environment variable names.

An addition (a new optional field, a new command, a new event) is non-breaking but is still a contract change: it needs approval and a record. A removal, a rename, or a semantic change is breaking.

## CONTRACT CHANGE PROCESS
1. Show the contract diff, who consumes it, the impact, and the migration plan for each consumer in this repository and outside it.
2. Wait for explicit approval. Do not start the implementation before it.
3. Record the decision in `docs/spec/SPEC.md`.
4. Commit with `!` after the type or scope and a `BREAKING CHANGE:` footer.
5. In a published project, bump the version according to SemVer and add a migration note to `docs/human_guide` in both languages.
6. Update every affected document, example, and test in the same change.

## DEFINITION OF DONE (CHANGE CONTROL)
- [ ] No existing test was edited without an `Approved-by` line in the commit.
- [ ] No contract item changed without approval, SPEC record, and `!` when breaking.
- [ ] The migration note exists in both languages when the project is published.
- [ ] The change and its documentation were delivered in the same commit.

## WHAT NOT TO DO
- Do not edit an assertion to make a failing suite pass.
- Do not delete, rename, or skip a test to avoid a fix.
- Do not change a contract "while you are there".
- Do not treat approval for one change as approval for the next.
- Do not record approval only in the conversation.
