# INSTRUCTIONS FOR DESIGN AND CODE STRUCTURE

## SCOPE
These rules apply to every source change: new code, refactor, and bug fix. They are stack-agnostic; the language module defines the concrete shape of a type.

## EARLY RETURN
- Validate at the top and leave early: a guard clause returns, throws, or continues as soon as the input is invalid.
- Never write `else` after a branch that ends with `return`, `throw`, `continue`, or `break`.
- Never nest more than two levels inside a function. At the third level, extract a named function.
- Keep the happy path at the lowest indentation; the error path is the one that leaves.
- A function that needs flags or a comment to be read top-to-bottom is a refactor target.

```text
function process(order):
    if order is null: return error("missing order")
    if order is empty: return error("empty order")
    if not order.isPaid(): return error("unpaid")
    return ship(order)
```

## SOLID — A DEFAULT, NOT A DOGMA
- Apply SRP, OCP, LSP, ISP, and DIP by default.
- SOLID is not an absolute rule. A deviation is allowed when it buys something concrete (a framework contract, a performance boundary, an immovable external API) and costs less than the abstraction it would require.
- Before deviating, stop and present: the conflict, the options, the trade-off, and the cost of the alternative.
- Continue only with explicit approval, then record the decision in `docs/design/DESIGN.md` with date, context, decision, rationale, and discarded alternatives, and explain the reason in the commit body.
- Never deviate silently. "It was faster" is not a recorded trade-off.

## DEPENDENCY INVERSION AND INJECTION (MANDATORY)
- Inversion: a high-level module depends on an interface, never on a concrete low-level module.
- Injection: the dependency is received through the constructor. Nothing is acquired inside the method that uses it.
- The domain creates no infrastructure. A use case never calls `new Repository()`, opens a connection, or builds an HTTP client.
- Composition happens at the edge: `main`, a factory, or the framework configuration.
- Forbidden as a way to obtain a dependency: service locator, static singleton, global mutable state, and `new` of a collaborator inside business logic.
- The proof is the test: the unit is testable without network, database, filesystem, or wall clock.

## COMPLEX TYPES INSTEAD OF PRIMITIVES
- A domain concept is a type, not a primitive. `Email`, `Document`, `Money`, `Period`, `OrderId`, and `Phone` are types.
- A primitive may not carry a rule, a format, or a validation through the layers. `String email` is a bug waiting for the first unvalidated caller.
- Every such type implements `ComplexType<T>`. The language module defines the exact contract; the Java module defines the reference implementation.
- Construction validates and rejects invalid input. There is no public setter: a new value produces a new instance.
- The type exposes validation (`validate`, `isValid`) and value-based equality, so it is safe as a map key and in a set.
- Primitives are allowed at the boundary (JSON, SQL, HTTP, environment, form) and are converted once, at the entry point.
- Tests cover a valid value, an invalid value, and the rejection on construction.

## DEFINITION OF DONE (DESIGN)
- [ ] No `else` after a terminating branch; no block deeper than two levels.
- [ ] Every collaborator arrives through the constructor; the unit runs without I/O.
- [ ] No domain primitive that represents a concept with rules.
- [ ] Every `ComplexType` implementation rejects invalid construction and has validation tests.
- [ ] Every SOLID deviation is recorded in `docs/design/DESIGN.md` and in the commit body.

## WHAT NOT TO DO
- Do not add an abstraction with a single implementation and no boundary to protect.
- Do not hide a dependency inside a method or a static accessor.
- Do not use inheritance to reuse code.
- Do not relax a validation so the happy path passes.
- Do not deviate from SOLID without the recorded conversation.
- Do not replace a primitive with a type that has no validation and no behavior.
