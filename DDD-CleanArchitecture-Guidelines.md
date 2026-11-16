# DDD + Clean Architecture: Implementation Rules (stack-agnostic)

> Purpose: a reference that agents use when **planning, implementing and reviewing** code built with Domain-Driven Design (DDD) and Clean Architecture.
> It answers *where* each building block lives, *who* creates, calls, raises and handles what, and *what goes into wiring*.
> Source: the training manuscript "Clean Architecture und DDD mit C#" (Oct 2026), rewritten so it does not depend on one tech stack.
> Examples are pseudocode. Where the manuscript names .NET tools, the generic role is given first and the .NET example follows in parentheses.

**How to use this file**
- Rules marked **MUST** are not negotiable. Rules marked **DEFAULT** are the recommended choice. A project may override a DEFAULT, but it then writes the decision down (ADR) and enforces it with an architecture test.
- Before writing code for a feature, go through §16 (planning checklist). Before finishing, go through §17 (review checklist).
- When unsure where something goes, use the placement table in §3 and the four questions in §2.2.

---

## 1. Core principles (MUST)

1. **Dependency Rule.** Source-code dependencies point inward only: `Entry/API → Application → Domain`, and `Infrastructure → Application → Domain`. Inner code never names anything from outer code: no class, no annotation, no data format, no framework type.
2. **The Domain has zero project and zero package references** (only the language's standard library). This is the quickest health check for any solution.
3. **Dependency Inversion bridges the gap.** When inner code needs something from outside (clock, DB, mail, HTTP), it defines an interface (a *port*) in its own language. An outer layer implements it (an *adapter*). At runtime, control flows outward, but the source dependency still points inward.
4. **Each rule lives in exactly one place**, and that place is as far inward as the rule's knowledge allows. A rule that is duplicated (for example "max 50" in one place and "max 49" in another) is a defect.
5. **DDD gives the boundaries, Clean Architecture gives the direction.** Four projects named Domain, Application, Infrastructure and Api with an anemic model inside are *not* Clean Architecture. That is a Big Ball of Mud spread over four projects. Build the model first, then the layers.
6. **Persistence ignorance.** The Domain does not know how it is stored. It has no ORM annotations, no table names, no index hints and no serialization attributes.
7. **Invest per subdomain, not per system** (§15). A rich model, full layering and many tests go into the Core Domain. Supporting subdomains get simple slices or CRUD. Generic subdomains are bought and connected through an anti-corruption layer.

---

## 2. Layers

### 2.1 The four layers and what each may know

| Layer | Answers the question | Contains | May depend on | MUST NOT depend on |
|---|---|---|---|---|
| **Domain** | *What is always true?* | Entities, Aggregates, Value Objects, typed IDs, Domain Events (+ `IDomainEvent`), Domain Exceptions, Specifications, Domain Services, domain-language ports (repository interfaces, `IUnitOfWork`, `IClock`), base types (`Entity`, `AggregateRoot`) | standard library only | Application, Infrastructure, API, ORM, web framework, mediator/dispatcher library, DI container, validation library, mapping library |
| **Application** | *What happens when the user does X?* | Use cases (Commands, Queries, Handlers), domain-event handlers (policies), input validators, pipeline behaviors, application-only ports (`IEmailSender`, `IAddressVerificationService`, `IContactQueries`, `ICurrentUser`, `IMessageBus`), read DTOs, application exceptions (`NotFoundException`), the dispatcher wrapper for domain events, its own DI registration function | Domain; dispatcher library; validation library; *abstraction-only* packages (logging abstractions, DI abstractions) | Infrastructure, ORM types (no `DbSet`/`IQueryable` of the ORM, no `IApplicationDbContext` that exposes ORM types), web framework types (`HttpContext`, `IFormFile`), status codes |
| **Infrastructure** | *How is it stored, sent, fetched?* | ORM context and mapping configuration, repository implementations, read-query implementations (projections), migrations, adapters for external services, anti-corruption-layer translators, outbox table and worker, message bus adapter, fakes for dev/test, its own DI registration function | Application, Domain, ORM, client libraries | API/entry layer |
| **API / Entry** (Web, UI, CLI, worker host) | *How does the request come in?* | Endpoints/controllers, request DTOs, exception→protocol mapping (status codes, problem details), `ICurrentUser` implementation, the **Composition Root** | Application, and Infrastructure *only for wiring* | Domain logic; calling repositories or the DB directly; reading the ORM context |

Infrastructure and API are *both* in the outer ring and neither ranks above the other. The database is a detail at the edge, just as HTTP is.

### 2.2 Four placement questions
Ask these of any class. If a class answers **two** of them, split it.
1. Does it state something that is *always true* regardless of who calls? → **Domain**
2. Does it describe *the sequence of a use case* (load, call, save, notify)? → **Application**
3. Does it talk to *a DB, file, network or vendor API*? → **Infrastructure**
4. Does it know *HTTP, routes, status codes, UI*? → **API / Entry**

### 2.3 "Application orchestrates, it does not decide"
- The Application layer is **thin but not empty**. It knows the workflows, defines ports for the technology it needs, and sets the **transaction boundary** (one use case = one save).
- Review test: *Can you read the handler without learning a business rule?* If a handler contains an `if` with business logic, move that logic into the Domain.
- The most common failure when migrating legacy code is an Application layer that is just the old `XyzService` moved into a new project.

---

## 3. Placement table (who lives where, who does what)

| Building block | Layer | Created by | Called / used by | Key rules |
|---|---|---|---|---|
| Entity | Domain | its Aggregate Root (internal ctor) or a factory | Aggregate Root only | Identity-based equality (type + id). |
| Aggregate Root | Domain | **static factory method** (`Contact.Create(...)`). Its ctor is private and kept free for the ORM. | Application handlers, Domain Services (as parameters) | The only entry point into the aggregate. Has methods named in the ubiquitous language. Has private setters. |
| Value Object | Domain | public constructor (validates and normalizes) | everyone (immutable, safely shareable) | No identity. Value equality. Replaced, never mutated. |
| Typed ID | Domain | `XxxId.New()` inside the factory | everyone | Its own type for each aggregate. Generated at creation, before any save. |
| Domain Event (type) | Domain | — | — | Past tense. Immutable. Carries IDs and value objects. Never carries an aggregate reference. |
| Domain Event (instance) | Domain | **the Aggregate itself** (`Raise(...)`, protected) inside a state-changing method or the factory | collected by Infrastructure, dispatched through Application | The aggregate *records* the event. It never dispatches it. |
| Domain Event handler (policy) | **Application** | dispatcher | — | One reaction per handler. Idempotent. Makes no assumption about order. |
| Domain Exception | Domain (placed next to its aggregate) | aggregate methods | mapped by API | One type per violated rule, with a shared base. Becomes 409. |
| Input error | Domain VO ctors / Application validators | VO ctor (argument error), validator | mapped by API | Detectable from the input alone. Becomes 400. |
| `NotFoundException` | Application | handlers | mapped by API | "Not found" is not a business rule. Becomes 404. |
| Specification | Domain | callers that need a named selection rule | repository `List(spec)`, read queries, `IsSatisfiedBy` in memory | Expression-based so the ORM can translate it. Uses only mapped/stored properties. |
| Domain Service | Domain | DI (registered by the **Application** wiring) | Application handlers | Stateless, no I/O, no repositories. The rule has no natural owner (usually spans several aggregates). Concrete class, no interface. |
| Repository interface | **DEFAULT: Domain** (alternative: Application) | — | Application handlers (write side) | One per aggregate root. Collection-like. No `Save`, no `Update`, no ORM query type. |
| Repository implementation | Infrastructure | DI | — | Thin. Loads the **whole** aggregate. Same scope as the UoW. |
| Unit of Work interface | Domain (next to the repositories) | — | Application command handlers | `SaveChanges()` once per use case. |
| Unit of Work implementation | Infrastructure (usually the ORM context itself) | DI, **the same instance** that the repositories get | — | Collects events, saves, then dispatches (§6). |
| Application port (`IEmailSender`, `IAddressVerification`, `IMessageBus`, `ICurrentUser`, `IClock`*) | Application (*`IClock` may live in the Domain if aggregates need time) | — | handlers | Defined in *our* language and types. |
| Port adapter | Infrastructure (`ICurrentUser`: API) | DI | — | Translates to and from the vendor's model (ACL). |
| Command / Query | Application | API endpoint (from a request DTO), tests, workers | dispatcher | Primitive/plain types only. Immutable. |
| Command handler | Application | dispatcher | — | Load → call **one** domain method → save. |
| Query handler | Application | dispatcher | — | Calls a read port and returns a DTO. Never loads aggregates. |
| Read port (`IXxxQueries`) | Application | — | query handlers | Returns DTOs. |
| Read port implementation | Infrastructure | DI | — | No-tracking projection straight into DTOs. May reuse domain specifications. |
| Input validator | Application (next to its command) | DI | validation pipeline behavior | Reuses domain constants and `VO.IsValid(...)`. Never duplicates them. |
| Pipeline behavior (logging, validation, timing, transaction) | Application | DI (order of registration = nesting order) | dispatcher | Cross-cutting. Sees commands and queries, not HTTP. |
| ORM mapping configuration | Infrastructure | — | ORM | All mapping lives here, none in the Domain. |
| Outbox message + worker | Infrastructure | UoW (message written in the same transaction) / hosted background worker | — | At-least-once delivery. |
| Request DTO | API | framework model binding | endpoint | Decouples the public API from the command. |
| Exception → protocol mapper | API | — | — | The *only* place that knows status codes. |
| Composition Root | API / host entry point (`main`, `Program`) | — | — | Calls the per-layer registration functions plus host concerns (§9). |

---

## 4. Domain building blocks: rules

### 4.1 Entity vs Value Object
- Decide per class: *Does it have an identity that continues over time?* If the business asks "**which one?**" ("which contact?"), it is an Entity. If the question makes no sense ("which 10 euros?"), it is a Value Object.
- Whether something is an entity or a value object depends on the bounded context. An address is a VO in a CRM but may be an Entity for a grid operator.
- Entity equality is **type + id**. Give entities a shared base type that implements this.
- IDs are **their own types per aggregate** (`ContactId`, `ListId`). Mixing them up becomes a compile error. Generate them at creation time (prefer time-sortable UUIDs such as UUIDv7) so an entity has an identity before it is persisted.

### 4.2 Value Objects
**MUST:**
- **Validate in the constructor.** No invalid instance can exist. Anyone holding one does not need to check it again.
- **Normalize in the constructor** (trim, lowercase, upper-case currency) so that values with the same meaning are equal.
- **Immutable.** Getters only. No setters, and no copy-with mechanism that skips the constructor (for example a positional record with a `with` expression). If a value changes, call `entity.ChangeEmail(new EmailAddress(...))`.
- **Value equality** over all components. Watch for collections: many languages compare them by reference, so either write custom equality or keep collections out of VOs.
- Put **business behavior** in the type (`Money + Money` checks the currency).
- Provide a meaningful `toString`.
- Expose a static `IsValid(value)` (or equivalent) so the Application validator can reuse it.

**Must not contain:** IDs, persistence knowledge, collections (DEFAULT).

- Throw an **argument/input error** for an invalid value, *not* a Domain Exception. An invalid value is an input error, not a rule violation.
- Avoid value types that have a default value which bypasses the constructor (for example C# `struct`), except for IDs.
- Use VOs to fight *primitive obsession*: every business value with rules (email, money, zip code, customer number) gets its own type.

### 4.3 Aggregates
An aggregate is a **consistency boundary**: a cluster of entities and VOs that must be consistent together after every change. It is reached only through its **root**, and it is loaded and saved as a whole.

**Design rules (Vernon):**
1. Model **true invariants** inside the boundary. "True" means the business insists the rule holds *at every moment*.
2. Keep aggregates **small**: the root plus value objects, rarely more. Large aggregates load slowly and cause concurrency conflicts.
3. **Reference other aggregates by ID only.** No object references and no ORM navigation properties across aggregates.
4. **Use eventual consistency outside the boundary.** Rules that span aggregates are applied later through domain events, not in one transaction.
- If you break a rule, state why.

**Questions for finding the boundary:** Which rule must hold *immediately*? What exists on its own? Who edits concurrently? How big will it grow? What may be stale for a moment? Ask the business "must this be true *instantly*?". The first answer is often "yes", and after a follow-up question it is often "within a second is fine".

**Encapsulation (MUST), compiler-enforced:**
- All setters private. Changes go only through **intention-revealing methods named from the glossary** (`Archive(reason)`, `Relocate(address)`, not `SetStatus`).
- Child collections are private. Expose them read-only as a real read-only wrapper, not a cast-back-able list.
- Child entities have an internal/package-private constructor. Only the root creates them.
- Seal classes so subclasses cannot bypass invariants.
- Provide a private parameterless constructor *for the ORM only*.
- Computed read properties are fine (`CanReceiveNewsletter`). **Getters yes, setters no** ("Tell, don't ask").

**Method shape (MUST): check everything first, then mutate.** If a method throws, the aggregate stays exactly as it was. Use private guard methods (`EnsureNotArchived()`) as the first line of every mutating method. Model states and transitions as an explicit state machine: one method per allowed transition, and the error message names the current state.

**Deleting the root deletes everything inside it.** Aggregates referenced by ID are not deleted.

**An aggregate may receive another aggregate as a parameter in order to *check* it** (`list.AddMember(contact)` reads `contact.CanReceiveNewsletter`), but it stores only the ID and never changes the other aggregate.

### 4.4 Factories
| Situation | Use |
|---|---|
| Value Objects, simple types | public constructor |
| Aggregate with creation rules or a creation event | **static factory method on the root** (`Contact.Create(name, email)`), with a private constructor |
| Creation needs external services or other aggregates | factory class, often a Domain Service |
| One aggregate spawns another | method on the source aggregate (`list.Copy(name)`) |

The **creation event is raised in the factory, not in the constructor**, because the ORM uses a constructor when it rehydrates objects and a loaded object is not "created".

### 4.5 Domain errors
- **Input error** (detectable from the value alone: empty name, bad format, empty reason) → argument/validation error → **400**.
- **Rule violation** (input is valid but the current state forbids the action: already archived, list full) → **Domain Exception** → **409**.
- Use **one exception type per rule**, named in the ubiquitous language (`DistributionListFullException`), with a common base `DomainException`. It carries data for programs (`ContactId`) and a message for humans.
- **Never** throw generic exceptions for rule violations and never parse their messages in callers.
- **Alternative: the Result pattern.** Expected failures become return values (`Result<T>` holding a value or an `Error(code, message)`). The error shows up in the signature, and every caller must check and pass it on. **Pick one style per layer/project, not per method.** Exceptions remain for unexpected failures. If the language supports discriminated unions, they make Results exhaustive.

### 4.6 Domain Services
- Use one **only when no single aggregate owns the rule**: typically a rule across ≥2 aggregates (duplicate detection across contacts, pricing that needs Order + Customer).
- **Stateless. No I/O. No repositories** (DEFAULT). The **handler loads** the aggregates and passes them in, so the service can be tested with `new` and needs no fakes.
- Name it in the ubiquitous language. Concrete class, no interface (only one implementation and no external dependencies).
- **Warning signs:** the service mutates an aggregate's properties (that is an anemic model sneaking back in), or it holds state or a repository (that makes it an Application Service).
- Counter-check: "Archive contact" belongs to `Contact`. "Add contact to list" belongs to `DistributionList` (the list decides about its members). A Domain Service is right only when *no* participant owns the rule.

**The three kinds of "service":**
| Kind | Job | Layer |
|---|---|---|
| Domain Service | business rule, stateless | Domain |
| Application Service / Handler | orchestrate a use case (load, call, save) | Application |
| Infrastructure Service | connect technology (mail, file, HTTP) behind a port | Infrastructure |

### 4.7 Specifications
- A **named selection rule** of the domain ("active contacts", "contacts with consent"), one class per rule, combinable with `And`.
- Return an **expression tree / query predicate the ORM can translate**, not compiled code. `IsSatisfiedBy(x)` evaluates the same rule in memory.
- Use **only stored/mapped properties**. Computed properties do not translate to the query language. If the same rule also exists as a computed property, add a test that compares the two.
- Use them for reusable, named, changeable domain selection rules. Do **not** use them for one-off screen queries (those are read queries).

### 4.8 Repository and Unit of Work
- **One repository per aggregate root, not per table.** Child entities have no repository.
- It behaves like an **in-memory collection of aggregates**: `GetById(id)`, `List(spec)`, `Add(agg)`. Removal only if the domain has it.
- **No `Update`** (change tracking does that). **No `Save`** (the UoW does that). **No raw ORM query type exposed** (`IQueryable` and the like), because otherwise query logic and ORM knowledge leak into handlers.
- **Always load the complete aggregate** (eager-load its children inside the repository). Invariants checked on half-loaded data pass silently ("max 50" on an empty list), which is worse than a crash. Never load beyond the boundary.
- Signatures use only Domain types.
- **Unit of Work:** `SaveChanges()` writes every change of the use case in **one transaction**. Saving lives here and not in repositories, so a use case that touches two repositories still has one transaction.
- **Avoid generic `IRepository<T>`.** It allows repositories for non-roots and bypasses aggregate boundaries.
- If the ORM context already *is* a repository and UoW, a custom repository is worth it **only because it protects the aggregate boundary and gives a test seam**. "We might swap the database" is the weakest argument.
- **Where the interface lives: DEFAULT Domain** (repositories and specifications are domain language). Putting it in Application is equally compliant with the Dependency Rule. Decide once and enforce it with an architecture test.

---

## 5. Application layer: rules

### 5.1 Use cases
- **One use case = one Command *or* Query + exactly one Handler.** Name it as a business verb (`ArchiveContact`, not `UpdateContact`). The commands on an event-storming wall (blue notes) become the use cases.
- Organize folders **by use case** (`Contacts/ArchiveContact/{Command, Handler, Validator}`). Opening the folder shows what the system can do.
- CRUD endpoints (`PUT` the whole object) hide intent. Prefer intent-revealing endpoints (`POST /contacts/{id}/archive`). Plain CRUD is acceptable for Supporting master data that has no rules.

### 5.2 Command handler template (MUST)
```
handle(cmd):
    agg = repo.getById(new XxxId(cmd.id)) ?? throw NotFound
    agg.doBusinessThing(new ValueObject(cmd.field), ...)   // exactly ONE domain method; the domain decides
    unitOfWork.saveChanges()                               // one save = one transaction; events dispatched after commit
    return nothing | newId
```
- Commands carry **primitive/plain types**. The handler translates them into IDs and Value Objects.
- A command changes **exactly one aggregate**. It may *read* others to pass them as arguments.
- A command returns nothing or the new ID. **Never** return a full DTO, because that is a hidden query.
- For creation: `agg = Agg.Create(...)`, then `repo.add(agg)`, then `uow.saveChanges()`, then return `agg.id`.

### 5.3 Query handler template
```
handle(query):
    return readPort.getXxx(...) ?? throw NotFound   // DTO with plain types; no aggregate, no UoW
```
- Queries **never** go through write repositories and never materialize aggregates just to map them to DTOs. Reads cannot violate invariants.
- The read port is defined in Application and implemented in Infrastructure with **no tracking + projection**. A `GetAllWithIncludes` method on a repository is a misplaced query.
- Add paging to large lists.

### 5.4 CQRS levels (climb only when the lower level is not enough)
1. **DEFAULT:** separate command and query classes, **one database**. Commands go through aggregates, queries go through projections. No eventual consistency.
2. Dedicated read models in the same DB (views, raw SQL, a micro-ORM), still behind the read port.
3. A separate read store fed by events. Brings eventual consistency. Needed with event sourcing.

### 5.5 Validation: three gates, each with a different purpose
| Gate | Checks | Where | Result |
|---|---|---|---|
| 1. Input validator | required, format, length: what is visible from the request alone. Returns **all** errors at once, per field | Application (validator + validation behavior before the handler) | 400 + error list |
| 2. Aggregate / VO | invariants, state-dependent rules ("already archived?", "list full?"). Always runs, whatever the caller: API, test, job, event handler | Domain | 409 (VO argument errors → 400) |
| 3. Database | keys, unique constraints, concurrency | Infrastructure | last line of defense against races |
- Duplicating the email format check between gate 1 and gate 2 is intentional: gate 1 gives friendly feedback, gate 2 guarantees validity. Gate 1 **reuses** domain constants and `IsValid` and never copies them.
- A validator that queries the DB (for example "is the email taken?") is not safe against concurrent requests.
- A registered validator does nothing without the validation pipeline behavior. Check both registrations.

### 5.6 Pipeline behaviors (cross-cutting)
- Logging, timing, validation and (optionally) transactions run as nested wrappers around every handler. **Registration order = nesting order.** Put logging outermost so it also sees rejected requests.
- A **transaction behavior is usually unnecessary** because one `SaveChanges` is already transactional. Add one only when a command saves several times, mixes ORM and raw SQL, or must write outbox and data together outside the UoW. Apply it to commands only (use a marker interface).

### 5.7 Mediator/dispatcher library
- It is a tool, not a DDD building block. Its value is uniform dispatch plus the pipeline. Its cost is indirection ("go to definition" ends at the interface).
- It may only appear in **Application** (and in Infrastructure/API for dispatching). **Never in the Domain**: domain events implement the domain's own `IDomainEvent`, never a library's notification interface.
- Check licensing before adopting one. A hand-written dispatcher is ~30–50 lines. Because of the layering, a later switch only touches Application and endpoints.

### 5.8 Things the Application layer must abstract behind ports
- Time → `IClock`/time provider (never call the static `now()` in domain or application code).
- Current user → `ICurrentUser` (implemented in API). Never read `HttpContext` deep in business code.
- File uploads → stream + filename (the endpoint converts the framework's upload type).
- Mail, search index, audit log, external verification, message bus → application ports.

---

## 6. Domain events: complete lifecycle (who raises, who handles)

### 6.1 Definition
- A **fact in the past tense** that the business cares about (`ContactCreated`, `ConsentConfirmed`). Handlers cannot prevent it, they can only react. A **command** (`CreateContact`) is a wish that can be rejected. An **event** is the result.
- **Immutable.** Correcting the past means a new event (`ConsentWithdrawn`), never editing an old one.
- Carries enough data that typical handlers do not need to reload (IDs and value objects), **never the aggregate itself** (a handler could otherwise mutate it).
- Names come from event storming / the ubiquitous language, not from technology. Has `OccurredOnUtc`.

### 6.2 Responsibilities

| Step | Who | Layer | Rule |
|---|---|---|---|
| Define `IDomainEvent` and event types | Domain | Domain | Own interface. **Not** the mediator library's notification type. |
| **Raise** | **The aggregate**, inside its own state-changing method or factory | Domain | `Raise(e)` is **protected** and appends to a private list. **Raising = recording.** Nothing is dispatched. Never raise from an ORM-used constructor. |
| Expose | `AggregateRoot` base: `DomainEvents` (read-only), `ClearDomainEvents()` (public) | Domain | A non-generic interface (`IHasDomainEvents`) lets infrastructure find all aggregates. |
| **Collect** | Unit of Work / ORM context, inside `SaveChanges` | Infrastructure | Ask the change tracker for every tracked `IHasDomainEvents`. |
| **Order inside `SaveChanges`** | Infrastructure | Infrastructure | **1. set technical timestamps → 2. collect events → 3. clear the lists → 4. (write outbox rows) → 5. commit → 6. dispatch.** |
| Wrap and dispatch | Dispatcher, which wraps each event in the library's notification type *using its concrete runtime type* | Application (wrapper type), invoked from Infrastructure | The Domain never sees the library. |
| **Handle** (in-context reactions / policies) | **Event handlers in the Application layer** | Application | See 6.4. |
| Integration across contexts | Outbox → worker → message bus → **other context's Application layer** | Infrastructure (sending), receiver's Application (handling) | See 6.5. |

Why clear *before* saving: if a handler saves again, a second `SaveChanges` would otherwise dispatch the same events again (for example a duplicate opt-in mail).

### 6.3 Dispatch before or after commit?
| | Before commit | **After commit (DEFAULT)** |
|---|---|---|
| Pro | handler changes go into the same transaction | handlers only see facts that were actually persisted |
| Con | a mail can go out although the save fails. It also breaks "one transaction = one aggregate" | a failing handler surfaces after data is saved. A crash between commit and dispatch loses the event |
- If a handler throws after commit, the data is already saved, later handlers (sequential publish) do not run, and the caller still sees an error and may retry, which can create duplicates. Mitigations: handlers catch and log non-critical failures, handlers are idempotent with retry, and for anything that **must not be lost**, use the **outbox**.

### 6.4 Rules for event handlers (MUST)
- **One reaction per handler**, named after the *reaction* (`SendOptInMailHandler`), not after the event. This keeps "where is the mail sent?" searchable.
- **No assumption about order** between handlers.
- **Idempotent where possible**: upsert instead of insert, check "already sent".
- To change another aggregate, act like a **mini use case**: load it through its repository, call its method, save in **its own transaction**. This is how cross-aggregate rules become eventually consistent (`ContactArchived` → remove from every list, one transaction per list).
- **Do not swallow errors** silently. Decide explicitly.
- Handlers do not know the use case or other handlers. Adding a reaction means adding a class (Open/Closed). The cost is that the flow is no longer visible in one place. Counter this with good handler names, a folder per event, and "find usages" on the event type.

### 6.5 Domain events vs integration events
| | Domain Event | Integration Event |
|---|---|---|
| Scope | inside one bounded context, in-process | across contexts/services |
| Transport | in-memory dispatcher | message broker, async |
| Format | domain types (VOs) allowed | plain data, **stable, versioned contract** (published language) |
| Changeability | changes with the model | contract with other teams, rarely changes |
| Reliability | loss is often tolerable (index can be rebuilt) | needs **outbox + idempotent receivers** |
- Translate at the boundary: an in-context handler (or the outbox writer) maps `ContactCreated` to e.g. `ContactRegisteredV1`. Do not publish raw domain events externally, because every rename would then break other teams.

### 6.6 Transactional outbox (when events leave the process)
- **Problem (dual write):** DB and broker share no transaction. No ordering of "save" and "send" is safe. Two-phase commit is not a practical answer.
- **Solution:** inside `SaveChanges`, before commit, add one `OutboxMessage{id, type, payload(serialized with runtime type), occurredOn, processedOn=null}` per event, so it is written **in the same transaction** as the business change.
- A **background worker** (Infrastructure, hosted service) polls unprocessed rows in small batches ordered by time, publishes them through `IMessageBus`, sets `processedOn`, and saves. It catches and logs per iteration so it never dies. It **creates a fresh scope/DB context per iteration**: a singleton worker must not capture a scoped DB context.
- Guarantees **at least once**. Receivers MUST be **idempotent consumers** (inbox table / unique message ID). The outbox message ID travels with the message.
- Add the outbox **when the first event leaves the process**, not before. It is easy to remove later (one table, one worker).

---

## 7. Infrastructure: rules

### 7.1 Persistence mapping
- **All mapping lives in Infrastructure** in per-aggregate configuration classes discovered automatically. **Zero ORM annotations in the Domain**: index, key, max-length and table annotations are persistence knowledge even when they ship with the standard library.
- The ORM uses the **private constructor** and **backing fields** for encapsulated collections. Mutation through the domain API stays the only path.
- **Mapping tools for VOs, by shape:**
  | Shape | Mapping | DB result |
  |---|---|---|
  | single value (`EmailAddress`, `ContactId`) | value conversion | one column |
  | several values, no identity (`PersonName`, `Address`) | complex/embedded type (preferred over "owned entity", which secretly has identity) | columns in the owner's table (or JSON) |
  | collection inside the aggregate (`ListMember`) | owned collection / child table | own table, FK to the root, composite key, cascade delete, always loaded with the root |
- References to other aggregates are **plain ID columns, not foreign-key navigations**.
- Store enums as strings (readable, robust to reordering).
- A value conversion's read path calls the VO constructor, so **invalid legacy data fails on load**. Clean the data before migration.
- **Technical data** (created/modified timestamps, tenant, modifier) → **shadow properties**, set in `SaveChanges` via the change tracker. If the business *asks* for it ("customer since"), it is a domain property set in the factory.
- **Schema evolution:** use migrations, not "ensure created". In production, apply them through idempotent scripts/bundles in the pipeline, not at app startup.
- **No-tracking only on the read side.** Loading an aggregate without tracking and then mutating it loses the change silently.

### 7.2 Anti-corruption layer (ACL)
- External systems speak their own language (field names, status codes, units, error shapes). **The vendor's language appears in exactly one place.**
- Port in Application (or Domain) uses **our** types (`VerifyAsync(PostalAddress) → PostalAddress?`). In Infrastructure, the translator implements the port and maps in both directions. Vendor DTOs and the HTTP client stay in Infrastructure.
- Translate **errors** as well: "vendor unreachable" → our "unavailable" → 503, not 500. Log the raw vendor codes, never return them.
- Production adds a typed HTTP client, a resilience handler (timeout, retry, circuit breaker), and a fake of the port for tests.
- Switching vendors means a new adapter class plus one DI line. Nothing changes upstream.

### 7.3 Mapping between models
- **Domain objects never leave the API.** Serializing aggregates leaks internals and couples clients to domain refactorings.
- There are four translation points: request→command (API), aggregate↔table (ORM config), table→read DTO (projection in the read port), vendor↔ours (ACL).
- **DEFAULT:** hand-written mapping functions (compiler-checked) and DB projections for reads. With a mapping library: check licensing, fail on unmapped members, validate all maps at startup. **Never use a mapping library in the Domain.** Every mapping is covered by either the compiler or a test.

---

## 8. API / Entry layer: rules
- An endpoint is a **thin translator**: protocol in → command/query → dispatcher → protocol out. No business `if`s, no repositories, no DB context, no try/catch.
- Bind to a **request DTO** and build the command in the endpoint (for example route ID + body reason → `ArchiveContactCommand`). Binding the body straight to the command is convenient but couples the public contract to the command.
- Use route constraints (`{id:guid}`) so malformed IDs are rejected before any handler runs.
- **Central exception→protocol mapper (the only place that knows status codes):**
  | Exception | Status |
  |---|---|
  | validation exception (list of field errors) | 400 + `errors` per field (problem-details format) |
  | argument/input error, malformed body | 400 |
  | `NotFoundException` | 404 |
  | `DomainException` (any subtype) | 409 |
  | external service unavailable (from ACL) | 503 |
  | anything else | 500 |
- Return `201 Created` + Location for create, `204` for commands without a body, `200` + DTO for queries.

---

## 9. Wiring: what goes where

### 9.1 Composition Root
- **Exactly one place**, as close as possible to the entry point (`main`/`Program`). It is the only code allowed to know every layer. The API references Infrastructure **only** for this.
- It contains: `AddApplication()`, `AddInfrastructure(config)`, host concerns (exception handler/problem details, health checks, endpoint mapping, auth, logging setup), and startup tasks. **Nothing else.** Reading it should reveal the architecture.

### 9.2 Each layer registers itself
| Registration function | Lives in | Registers |
|---|---|---|
| `AddApplication()` | Application | dispatcher + all handlers (assembly scan, so new handlers need no extra line), pipeline behaviors (in order), all validators (assembly scan), **Domain Services** (the Domain has no DI reference) |
| `AddInfrastructure(config)` | Infrastructure | DB context (connection string from config, fail fast if missing), **UoW resolved to the same DB context instance**, repositories, read-query implementations, port adapters (choice of real vs fake **driven by configuration**), outbox worker (hosted service), message bus, HTTP clients + resilience |
| API-specific | API | `ICurrentUser` implementation, exception handler, endpoints |
| (Domain) | — | **nothing.** The Domain does not know a DI container. |

- **Tests call the same registration functions** as production, so fixtures cannot drift from the app.
- Choose the implementation **by configuration, not by code** (`Mail:Provider=Smtp|Fake`). Use cases do not change.

### 9.3 Lifetimes (MUST)
| Lifetime | For |
|---|---|
| Singleton | stateless Domain Services, in-memory fakes/caches, message bus, HTTP client wrappers |
| Scoped (per request / per unit of work) | DB context, **UoW (factory → the same context instance)**, repositories, read-query implementations, ACL adapters that use scoped services |
| Transient | handlers, behaviors (default of most dispatchers) |
- **A service never depends on one with a shorter lifetime** (captive dependency). Background workers are singletons, so they take a scope factory and create a scope per iteration.
- Classic silent bug: registering the UoW as its *own* scoped DB context next to the normal DB context registration. The repository adds to context A, the UoW saves context B, `save` returns 0, data is missing, and no error is raised. **Always resolve the UoW from the same context instance.**
- Enable scope validation in development.

---

## 10. Cross-aggregate decisions (decision procedure)

1. Does a use case want to change >1 aggregate? Ask the business: *Must this rule hold instantly?*
   - **Yes** → the boundary is wrong. Merge the parts into one aggregate.
   - **No** → change aggregate A, raise an event, and a handler changes B in its own transaction (eventual consistency).
2. Is a rule only *reading* another aggregate? Pass the other aggregate as a method parameter (the root checks it and stores only its ID), or use a Domain Service if no aggregate owns the rule.
3. A deliberate exception (two aggregates in one DB transaction inside a monolith) is allowed if **named and documented**. It breaks when the aggregates later move to separate services.

---

## 11. Strategic design (before writing code)
- **Ubiquitous Language:** one term means one thing *per bounded context*. The same words appear in conversation, tickets, tests and code. Keep a **glossary file in the repo** (term | code identifier | meaning | context) that goes through code review. Translate business language to identifiers **once**, in the glossary. Forbid synonyms. New terms enter the glossary before they enter the code. "Does the name match the glossary?" is a review item.
- **Event Storming** (domain events in the past tense → commands → actors → aggregates → policies → read models → hotspots) produces the use cases (commands), the events, the handlers (policies "when X then Y") and boundary candidates (pivotal events where responsibility changes).
- **Subdomain** (problem space, *discovered*: Core / Supporting / Generic) ≠ **Bounded Context** (solution space, *designed*). Ideal: 1:1.
- **Bounded Context:** a boundary within which one model holds. Each context has its own model and data. **Only the identity (ID) is shared.** Never share a "god" entity, and never share a base class between contexts. Signals for a boundary: the language changes, responsibility changes, team boundaries (Conway), different rates of change, data ownership. When in doubt, **start bigger and split later**.
- A context may be a namespace, a module, a project set or a service. That is a second decision. **Start with a modular monolith** (one module/project set per context, schema per module allowed). Extract a service when independent scaling or team delivery requires it. One service must not contain multiple contexts. One context may span several services.
- **Context map:** for every relationship, give upstream/downstream and a pattern:
  | If … | Pattern | Cost |
  |---|---|---|
  | two teams share a goal | Partnership | heavy coordination |
  | a small stable part is needed everywhere | Shared Kernel (keep tiny) | joint changes |
  | upstream listens to your needs | Customer/Supplier | cross-team planning |
  | upstream won't change, model fits | Conformist | foreign model in your code |
  | upstream is foreign/legacy/ill-fitting | **Anti-Corruption Layer** | translation code |
  | many consumers need the same | Open Host Service + Published Language | stable API to maintain |
  | integration brings little value | Separate Ways | duplicated work |
- Contexts integrate through **integration events or queries, never through a shared database/tables**.

---

## 12. Project and folder structure (generic)
```
src/
  <Ctx>.Domain/          # no references at all
    Common/              # Entity, AggregateRoot, IDomainEvent, IHasDomainEvents, DomainException, Specification
    <Aggregate>/         # root, child entities, VOs, IDs, events, exceptions, specs, repository interface
    Services/            # domain services
  <Ctx>.Application/     # → Domain (+ dispatcher, validation, abstraction-only packages)
    Common/              # NotFoundException, behaviors, event-notification wrapper, ports
    <Aggregate>/<UseCase>/   # Command|Query, Handler, Validator, DTO  (vertical slice inside the layer)
    <Aggregate>/EventHandlers/
    DependencyInjection  # AddApplication()
  <Ctx>.Infrastructure/  # → Application (Domain transitively) + ORM, clients
    Persistence/{Configurations, Repositories, Queries, Migrations}
    Outbox/, Services/ (adapters, ACL translators, fakes)
    DependencyInjection  # AddInfrastructure(config)
  <Ctx>.Api/             # → Application, Infrastructure (wiring only)
    Endpoints/, ExceptionHandling/, Program (composition root)
tests/                   # mirror src: Domain.Tests, Application.Tests, Api.Tests, Architecture.Tests
```
- Organize **by business concept** (aggregate, use case), not by technical kind (avoid `Entities/`, `Interfaces/`, `Exceptions/` folders). Exceptions live next to their aggregate.
- Number of projects: **1 project + namespace architecture tests** for small Supporting systems. **4 projects** (the compiler enforces direction, tests enforce package rules) as the default. **Per-context then per-layer** (`Contacts.Domain`, `Newsletter.Domain`, …) for large systems. Separate `*.Abstractions` projects only when several hosts or teams share contracts.
- A new package reference in the Domain project always needs discussion.
- **Vertical Slice Architecture: DEFAULT combination.** Clean Architecture/DDD for the Domain, slices (one folder or file per feature) for the Application. Simple read slices may project straight to DTOs. Whole Supporting areas (for example a lookup-table maintenance screen) may be pure slices with direct ORM access and no aggregate or repository. Guardrail: a rule needed by more than one slice moves into the Domain. Otherwise the code drifts back to transaction scripts.

---

## 13. Testing strategy
| Level | Scope | Tools/approach | Share |
|---|---|---|---|
| **Domain unit tests** | VOs, aggregates, invariants, domain services, raised events | plain objects, **no DB, no mocks** | most tests (base) |
| **Use-case integration tests** | dispatcher → behaviors → validator → handler → repository → real DB (in-memory relational DB or containerized real DB) → event handlers/outbox | **same DI registration as prod**. Send through the dispatcher. **Verify in a new scope with a fresh DB context** (same scope reads the change tracker and hides a missing save) | middle |
| **End-to-end** | real HTTP through the app hosted in the test process, DB swapped via config | per endpoint: success + error shapes (400/404/409). Test the contract as JSON, not C# types | few (top) |
| **Architecture tests** | dependency rule on compiled assemblies (Domain ↛ Application/Infrastructure/ORM/dispatcher. Application ↛ Infrastructure/ORM. Optionally: handlers sealed, `*Repository` classes only in Infrastructure) | rule library (NetArchTest/ArchUnit style), with failing type names in the message | beside the pyramid |

**Good domain tests:** names follow `Method_Situation_Expectation` in domain language. Arrange/Act/Assert. One behavior per test. Assert state **and** raised events. **On a violation, assert that nothing happened** (state unchanged, no events). Never mock domain objects. Use small test-data builders. Test both the allowed and the forbidden transition of every rule.

**Persistence in tests:** do not use fake in-memory ORM providers as a DB substitute (they behave differently). Prefer the real engine (containers), or an in-memory instance of a real relational engine kept alive by an open connection, with a unique name per test, and create the schema **via migrations**. Fake repositories test use-case logic but not query translation.

**Architecture tests are mandatory** because the compiler only catches project-reference cycles. A package reference (ORM in the Domain) builds green. See every architecture test fail once (introduce a violation deliberately) before trusting it. In legacy code, start with rules that already pass.

An "ice-cream cone" (mostly UI/HTTP tests) is an **architecture** problem: rules in controllers can only be tested from the top.

---

## 14. Event sourcing (only if justified)
- Stores **events instead of state**. State = replay (`FromHistory(events)` → `Apply(e)` per event). Append only, never edit. One stream per aggregate with a version number used for optimistic concurrency.
- `Apply` **never validates and never throws**: the event already happened. Validation happens in the methods that *create* new events.
- **Always paired with CQRS:** projections build read models, and queries read only those. The UI must cope with eventual consistency.
- Costs: event versioning/upcasting, projection maintenance and rebuilds, deletion obligations (GDPR) in an append-only store, and it is **practically impossible to remove** later.
- Use it per bounded context **only when history is a business requirement** (ledgers, stock movements, claims, tracking). For a plain audit trail, shadow timestamps, an audit table or temporal tables are enough.
- Having domain events ≠ event sourcing. Events as notifications with stored state is the normal case.

---

## 15. Pragmatism: how much to build

| Subdomain | Build |
|---|---|
| **Core** (differentiator) | full model: aggregates, VOs, domain events, Clean Architecture, many tests. Outbox once events leave the process. Event sourcing only if history is required |
| **Supporting** (needed, not differentiating) | vertical slices, ORM directly in handlers, slim entities with the few rules that exist. CRUD is fine |
| **Generic** (everyone has it) | buy it or use a library, connect via a port + ACL |

| Pattern | Worth it when | Price |
|---|---|---|
| Event Sourcing | history is a business requirement | versioning, projections |
| Outbox | events leave the process | table, worker, idempotency |
| CQRS with separate read model | reads and writes differ strongly | sync, delay |
| Mediator + behaviors | many use cases need cross-cutting concerns | indirection, licensing |
| Vertical slices | features grow independently | duplication, needs discipline |
| Custom repository over ORM | protecting aggregate boundaries, test seam | more code |
| Specification | a named, reused, changing selection rule | class sprawl if overused |

**Three questions before adding any pattern:** (1) Which concrete problem does it solve *here*? (2) Who maintains it in three years? (3) How do we get out if it does not fit? Start small and do not add patterns in advance.

**Incremental migration of legacy code:** (1) add one architecture test that already passes, (2) introduce one VO for a value validated everywhere, (3) move one duplicated rule into an entity method with tests, (4) build new features as use cases and touch old code only when it changes anyway.

---

## 16. Agent checklist: planning and implementing a feature
1. **Language:** identify the business verb and nouns. Check or extend the glossary. Name the command, events and exceptions from it.
2. **Context:** which bounded context and subdomain type? That sets the investment level (§15).
3. **Aggregate:** which single aggregate does the command change? Which invariants must hold immediately? Which other aggregates are only read (pass them in) or updated later (event + handler)?
4. **Domain first** (test-first is ideal): VOs for new business values, an intention-revealing method on the root (guards first, then mutation), raise an event if anyone cares, a domain exception per new rule, domain unit tests including "nothing changed on violation".
5. **Ports:** does the use case need external technology? Define the port in Application (or Domain if it is domain language), in our types.
6. **Application:** Command (plain types) + handler (load → one domain call → save) + validator (reusing domain constants/IsValid). For reads: a Query + read port + DTO.
7. **Reactions:** side effects become separate event handlers in Application. Cross-context effects become integration events via the outbox.
8. **Infrastructure:** ORM mapping config (no domain annotations), repository method if needed (loads the whole aggregate), read-port projection, adapter/ACL, migration.
9. **Entry:** endpoint maps request DTO → command → status code. Errors go through the central mapper.
10. **Wiring:** register in the owning layer's registration function with the correct lifetime. Never register in the Composition Root directly. The UoW is the same instance as the context.
11. **Tests:** domain unit tests, one use-case integration test (fresh-scope verification), an E2E test only for new endpoint shapes, architecture tests still green.

## 17. Review checklist (reject if any is "yes")
- Does the Domain have a package/project reference, an ORM/serialization annotation, a mediator interface, or a static `now()`?
- Does Application reference ORM types (including a context interface exposing ORM sets) or web types?
- Does a handler contain a business `if`, mutate several aggregates in one transaction without a documented reason, or return a DTO from a command?
- Is a rule (constant, check) implemented in more than one place, or does a validator copy a domain rule instead of reusing it?
- Does any entity have a public setter, or a public mutable collection, or a public constructor where a factory is needed?
- Does an aggregate hold an object reference (or ORM navigation) to another aggregate?
- Does a repository exist for a non-root, expose the ORM query type, contain `Save`/`Update`, or load a partial aggregate?
- Does a query load aggregates through a write repository? Is no-tracking used on a write path?
- Does a domain event carry an aggregate reference, use present-tense naming, or get raised in an ORM-used constructor or dispatched by the aggregate itself?
- Are events dispatched before commit with external side effects, or are collected events not cleared?
- Does an integration event expose the raw domain event type to other teams? Is there a receiver without idempotency?
- Is there a Domain Service with state, I/O, or repositories, or one that mutates aggregate properties?
- Is a generic `IRepository<T>` used for aggregates?
- Do domain objects get serialized directly in API responses?
- Are status codes produced outside the API's central mapper? Are domain exceptions generic with parsed messages?
- Is there a captive dependency (singleton → scoped), or is the UoW registered separately from the context?
- Is a pattern being added without a concrete problem (§15)?

---

## 18. Glossary
| Term | Meaning |
|---|---|
| Aggregate / Root | consistency boundary; the root is its only entry point, and it is loaded and saved as one unit |
| Anemic Domain Model | entities with data but no behavior; rules spread across services (anti-pattern in the Core) |
| Anti-Corruption Layer | translator that isolates our model from a foreign one |
| Bounded Context | boundary inside which one model and one language are valid |
| Composition Root | the single place where the object graph is wired |
| CQRS | write path through aggregates, read path through projections |
| Domain Event | immutable past-tense fact inside a context |
| Integration Event | versioned message crossing context/service boundaries |
| Dependency Rule | source dependencies point inward only |
| Invariant | rule that holds after every change |
| Outbox | outgoing messages stored in the same transaction, sent later by a worker |
| Port / Adapter | interface defined inside / implementation outside |
| Specification | named, combinable, ORM-translatable selection rule |
| Unit of Work | writes all changes of a use case in one transaction |
| Ubiquitous Language | the shared business vocabulary used identically in speech and code |
