# Aggregates and domain events when DDD meets Clean Architecture

Researched 2026-11-15; second run the same day widened the sources (see Method). Source keys in brackets (e.g. [M1]) point to References.

## Abstract

No single first-hand source describes the combined wiring; the answer is assembled from sources that each cover one side.

- **Who raises**: the aggregate (entity) itself, inside its command method or constructor. All DDD sources agree (Evans, Vernon, Dahan, Microsoft).
- **Who collects and dispatches**: two documented mechanisms.
  - *Immediate*: the aggregate calls a static / thread-local publisher that calls subscribers synchronously in the same thread (Dahan, Vernon's samples).
  - *Deferred*: the aggregate only appends events to a list it holds; infrastructure (the unit of work) collects them from the aggregates and dispatches them around commit (Microsoft, eShop). Microsoft calls deferred "a better approach".
- **Who reacts, and where**: never the aggregate and not the domain model. Microsoft: handlers are "an application concern" and live in the application layer. Dahan: handlers belong neither in the domain model nor in the part of the service layer that takes client messages, but in "another, independent part that handles events from the domain". Vernon: "a specialized subscriber" that delegates to a domain service or application service; his sample subscribers sit in the application package.
- **Lifetime of reacting parts**: in every examined implementation the reacting part is a separate handler/subscriber object, not the command-handling use case object. Subscriptions are either resolved from a container at raise time (Dahan, Microsoft/MediatR) or registered per thread at the start of each application-service call and reset/cleared afterwards (Vernon's samples, Dahan's `Register`). Dahan does allow service-layer code to register a per-thread callback for the duration of one message. No source says whether a Clean Architecture interactor may subscribe.
- **Who creates and drives the aggregate**: the application service / command handler (the use case). It builds or loads the aggregate, calls its methods, saves it through a repository. Vernon also shows aggregates acting as factories for other aggregates.
- **What crosses the use case boundary**: Martin: "isolated, simple, data structures"; "We don't want to cheat and pass Entities or Database rows." Control goes controller -> input port -> interactor -> output port -> presenter. Martin's material says nothing about events. The DDD sources' events carry entities (Dahan, eShop) or identities and values (Vernon) and are consumed inside the application layer; Microsoft turns them into separate "integration events" before anything leaves the process.
- **Shortfall**: Robert C. Martin's freely accessible first-hand material does not mention domain events, subscriptions, or object lifetimes at all. The question "may a domain event cross the use case boundary / may an interactor subscribe" is not answered by any first-hand source in the brief.

**Added by the second run** (second-hand unless marked; nothing above is withdrawn):

- **Martin's book (first-hand, chapter 22 excerpt)**: same content as the 2012 post plus "A Typical Scenario": controller -> `InputBoundary` -> `UseCaseInteractor` -> `OutputData` (plain object) -> `OutputBoundary` -> presenter -> `ViewModel` of strings and flags -> view. No mention of events or of how long any of these objects live. Shortfall on Martin stands.
- **The combination (second-hand)**: Graca's "Explicit Architecture" puts domain events in the domain layer, has the application service / command handler "trigger" events through an event dispatcher it depends on, and has separate event listeners (not the use case) react, including "starting another use case". It does not show output ports/presenters together with events. No opened source states whether an interactor may subscribe or whether a domain event may cross the use case boundary.
- **Desktop (second-hand)**: Tietze's Mac-app book: "Posting 'Box was created' events is the domain's responsibility"; "there needs to be an event handler which subscribes to Domain Events in the application layer and displays the additions in the view"; the triggering service is commanded and "won't do anything else". Who owns that handler and for how long was not found in the readable part.
- **Outcomes through presenters (first-hand + second-hand)**: Martin's book scenario (first-hand) routes the outcome as `OutputData` through the `OutputBoundary`. Bew (second-hand) notes the book has "no trace of code" for presenter/view-model/view wiring, and creates view and presenter together at startup in the main code. No opened source combines this with domain events.
- **Rust (second-hand)**: three shapes found. (a) `cqrs-es`: the aggregate's `handle` returns `Result<Vec<Event>, _>`; a framework object loads the aggregate, persists the events, then hands them to registered `Query` objects. (b) `bitpill`: the aggregate pushes to an internal `Vec<DomainEvent>`; the application service calls `drain_events()` after a successful save and publishes each through an event bus. (c) howtocodeit hexagonal guide: no domain events; the service calls a notifier port directly after success; services are built in `main` and live for the whole program. No Rust source showed channels, a subscriber's lifetime, or a UI reacting.

## Question

When Domain-Driven Design and Clean Architecture are combined, how are aggregates and domain events wired together: who raises domain events; who collects and dispatches them; who reacts and in which layer (domain, use cases, adapters, outermost app); what lifetime the reacting parts have (can a use case / interactor subscribe, or is it too short-lived, and what subscribes instead); who creates and drives the aggregate; and what may cross the boundary between the use case layer and the layers outside it.

Why: a Rust desktop app is being designed with four projects (domain, use cases, adapters, app). Its first use case lets the user pick a folder; an aggregate is created and raises an event; the open design question is who reacts to that event, given that use cases are commands without return value whose outcomes go through ports.

## Method

First-hand sources only, five authors as fixed by the brief, plus two reference implementations. All opened 2026-11-15.

| Owner | Material examined | Kind |
|---|---|---|
| Eric Evans | *DDD Reference* (2015 PDF, CC-BY 4.0): Layered Architecture, Domain Events, Aggregates, Repositories, Factories [E1] | first-hand |
| Vaughn Vernon | *Effective Aggregate Design* parts I-III (2011 PDFs) [V1][V2][V3] | first-hand |
| Robert C. Martin | Blog posts: *The Clean Architecture* (2012) incl. its diagram [M1]; *Clean Architecture* (2011) [M2]; *Clean Micro-service Architecture* (2014) [M3]. *A Little Architecture* (2016) and *Screaming Architecture* (2011) scanned for the topic, nothing relevant found | first-hand |
| Udi Dahan | *Domain Events - Salvation* (2009) [D1] | first-hand |
| Microsoft | .NET architecture guides: *Domain events: design and implementation* [MS1]; *Designing a DDD-oriented microservice* [MS2]; *Common web application architectures* (Clean architecture section) [MS3] | first-hand |
| Vernon (reference implementation 1) | `VaughnVernon/IDDD_Samples`, commit `9b27b11`, Java [R1] | first-hand source code |
| Microsoft (reference implementation 2) | `dotnet/eShop`, commit `913acea`, C#, Ordering service [R2] | first-hand source code |

Rust: no Rust repository was found under the GitHub accounts of Vernon or Martin (checked by language filter); none is referenced by the examined Microsoft pages. So the two implementations are those owned by the listed sources.

Books (Evans 2003, Vernon 2013, Martin 2017) were not opened; they are represented only through the authors' free material above. Where a source quotes another author's book, this is marked.

### Second run (widened sources)

Second-hand sources allowed; eight pages opened, three of them Rust. All opened 2026-11-15. Pages were read through a fetch tool that extracts and summarises; quotes below are as that tool returned them and long passages were not available verbatim.

| Owner | Material examined | Kind |
|---|---|---|
| Robert C. Martin | *Clean Architecture* (2017), chapter 22 excerpt published by InformIT, pages 1-2 of 3 ("The Dependency Rule", "A Typical Scenario") [M4] | first-hand |
| Herberto Graca | *DDD, Hexagonal, Onion, Clean, CQRS, ... How I put it all together* (2017, upd. 2020) [G1] | second-hand (practitioner article) |
| Christian Tietze | *Exploring Mac App Development Strategies*, online sample, "Part 2: Sending Messages Inside of the App" [T1] | second-hand (practitioner book, desktop) |
| Joe Bew | *Clean Architecture: presenters dilemma* (2021) [B1] | second-hand (practitioner article) |
| `cqrs-es` project | *CQRS and Event Sourcing using Rust* (the crate's own guide) [RS1] | second-hand for the question; first-hand for the crate's API |
| `bitpill` project | `docs/ddd-in-rust.md`, crate version 0.3.5, a Rust terminal-UI app [RS2] | second-hand (community project) |
| How To Code It | *Master hexagonal architecture in Rust* (v1.1.7; first 100,000 of 103,220 characters read) [RS3] | second-hand (practitioner article) |
| candiy project | design page [X1] - opened, found unrelated to domain events/use cases, not used | discarded |

Not reachable: the Stack Overflow thread "Use case containing the presenter or returning data" (fetch refused on the site, its API, and a mirror); the Medium article "Clean DDD lessons: presenters" (HTTP 403). Neither is used.

## Findings

### 1. What a domain event is

- Evans [E1, "Domain Events"]: "Something happened that domain experts care about." "Model information about activity in the domain as a series of discrete events. Represent each event as a domain object." "A domain event is a full-fledged part of the domain model". "Domain events are ordinarily immutable, as they are a record of something in the past." He separates them from "system events that reflect activity within the software itself, although often a system event is associated with a domain event, either as part of a response to the domain event or as a way of carrying information about the domain event into the system."
- Dahan [D1]: "A domain event is just a simple POCO that represents an interesting occurence in the domain." "These domain events are a part of the ubiquitous language and should be represented explicitly." Hint for finding them: "keep an eye out for the word 'when'."
- Microsoft [MS1]: "A domain event is, something that happened in the domain that you want other parts of the same domain (in-process) to be aware of." Events are immutable, named in past tense.
- Evans's DDD Reference does not say who publishes, dispatches, or handles domain events, nor in which layer handlers live.

### 2. Who raises domain events

All four DDD sources: the aggregate / entity, from inside its own behaviour.

- Vernon [V2]: "An aggregate command method publishes a domain event that is in time delivered to one or more asynchronous subscribers", with `BacklogItem.commitTo(...)` calling `DomainEventPublisher.instance().publish(new BacklogItemCommitted(...))`.
- Vernon's sample [R1]: the `Product` aggregate's constructor publishes `ProductCreated` (creation itself raises an event).
- Dahan [D1]: "In your domain entities, when a significant state change happens you'll want to raise your domain events like this: `DomainEvents.Raise(new CustomerBecamePreferred() { Customer = this });`". His premise: "you do *not* need to inject anything into your domain entities. Not services. Not repositories. Nothing."
- Microsoft [MS1]: "When you want to raise an event, you just add it to the event collection from code at any method of the aggregate-root entity." eShop [R2]: the `Order` constructor calls `AddOrderStartedDomainEvent(...)`.
- Microsoft [MS1] also: "you can have the aggregate root subscribed for events raised by members of its aggregates (child entities)."

### 3. Who collects and dispatches: two mechanisms, side by side

| | Immediate (static publisher) | Deferred (collect, then dispatch) |
|---|---|---|
| Sources | Dahan [D1]; Vernon [V2], [R1] | Microsoft [MS1], [R2] |
| What the aggregate does | Calls a static / thread-local publisher | Appends to a list on its own base class; nothing else |
| Who delivers | The publisher itself, inside the aggregate's call | Infrastructure: the unit of work gathers events from all tracked aggregates, clears them, publishes each through a mediator |
| When | At once, same thread | "*right before* or *right after* committing the transaction" [MS1] |

Details:

- Dahan [D1]: `DomainEvents` is a static class. `Raise` first calls every `Handles<T>` resolved from a container, then every callback registered through `Register<T>(Action<T>)`. "the above code will be run on the same thread within the same transaction as the regular domain work so you should avoid performing any blocking activities, like using SMTP or web services. Instead, prefer using one-way messaging".
- Vernon's sample [R1]: `DomainEventPublisher` (in the domain-model package of the shared library) is a `ThreadLocal` singleton; `publish` loops over the subscribers and calls `handleEvent` synchronously; `subscribe` and `reset` are ignored while publishing.
- Microsoft [MS1] on the static approach: "when the domain events class is static, it also dispatches to handlers immediately. This makes testing and debugging more difficult". "Instead of dispatching to a domain event handler immediately, a better approach is to add the domain events to a collection and then to dispatch those domain events *right before* or *right* *after* committing the transaction". "The overall result is that you've decoupled the raising of a domain event (a simple add into a list in memory) from dispatching it to an event handler."
- eShop [R2]: `Entity` (domain project) holds the list with `AddDomainEvent` / `ClearDomainEvents`. `MediatorExtension.DispatchDomainEventsAsync` (infrastructure project) reads the events from the persistence context's tracked entities, clears them, and publishes each. `OrderingContext.SaveEntitiesAsync` (infrastructure) calls it before saving.
- Conflict within eShop [R2]: a comment in `Order.cs` says events are "raised/dispatched when committing changes into the Database [ After DbContext.SaveChanges() ]"; the code in `OrderingContext.SaveEntitiesAsync` dispatches before `base.SaveChangesAsync`, and [MS1] says "raising the events before committing ... It's also the approach used in the ordering microservice in eShop."
- Dahan vs Microsoft: Dahan [D1] says the static class does not hurt testability ("No, it doesn't"); Microsoft [MS1] says immediate static dispatch "makes testing and debugging more difficult".

### 4. Who reacts, and in which layer

- Microsoft [MS1]: "It's important to understand that this event-based communication is not implemented directly within the aggregates; you need to implement domain event handlers." "Handling the domain events is an application concern. The domain model layer should only focus on the domain logic ... Therefore, the application layer level is where you should have domain event handlers triggering actions when a domain event is raised." "The event handlers are typically in the application layer, because you'll use infrastructure objects like repositories or an application API for the microservice's behavior. In that sense, event handlers are similar to command handlers, so both are part of the application layer. The important difference is that a command should be processed only once. A domain event could be processed zero or *n* times".
- eShop [R2]: handlers sit in `Ordering.API/Application/DomainEventHandlers/`, next to `Application/Commands/`. They are separate classes from the command handlers. A handler loads other aggregates through repositories, calls their methods, and/or records an integration event.
- Microsoft's other guide [MS3] lists "Domain Events and Handlers" among the "Application Core types" of its Clean Architecture layout (Application Core = entities, aggregates, interfaces, domain services). That guide merges domain and application into one core project.
- Dahan [D1]: "These handler classes do not belong in the domain model. Nor do they belong in the service layer. Well, that's not entirely accurate - you see, there's no *the* service layer. There is the part that accepts messages from clients and calls methods on the domain model. And there is another, independent part that handles events from the domain. ... keeping each in their own package." The command-side code "doesn't necessarily know which, if any, domain events will be raised." Adding a reaction: "you don't need to change any code - just write a new handler."
- Vernon [V3]: "A specialized subscriber would now listen for these and delegate to a domain service to coordinate the consistency processing." Vernon [V2]: "These subscribers each then retrieve a different yet corresponding aggregate instance and execute their behavior based on it. Each of the subscribers executes in a separate transaction, obeying the rule of aggregate to modify just one instance per transaction." A message handler class is "equivalent in implementation to an application service method".
- Vernon's sample [R1]: the only in-process subscribers are in the `application` package (`ApplicationServiceLifeCycle`, `IdentityAccessEventProcessor`). They subscribe to all domain events and append each to an event store; a separate long-running timer thread later publishes stored events as notifications through a messaging adapter (`port.adapter`). Reactions happen on the far side of that messaging.
- Martin [M1][M2][M3]: no statement. The examined posts do not mention events or handlers.
- No examined source places a domain event handler in the interface-adapter or outermost layer, and none shows a presenter or UI reacting to a domain event directly.

### 5. Lifetime of the reacting parts; can a use case subscribe

- Dahan [D1]: handlers are resolved from the container at each `Raise` (`Container.ResolveAll<Handles<T>>()`). Registered callbacks are per thread (`[ThreadStatic] //so that each thread has its own callbacks`) and must be cleared at the end of each message: "please make sure that you add a call to ClearCallbacks in your infrastructure's end of message processing section." Reason given: "someone just might want to use the Register API in their original service layer code rather than writing a separate domain event handler." So Dahan allows command-side service code to subscribe for the duration of one message, and names a separate handler as the alternative. His unit tests use the same `Register` call to observe raised events.
- Vernon's sample [R1]: subscription is per application-service call. `ProductApplicationService` methods start with `ApplicationServiceLifeCycle.begin()`, which calls `DomainEventPublisher.instance().reset()` and then subscribes a fresh anonymous subscriber on the current thread. In the identity context an aspect does the same before every application-service method. The application service object does not implement the subscriber itself; the long-lived parts are static (event store, notification publisher, timer thread).
- Microsoft [MS1]: with MediatR, "Based on the relationship between event and event handler, which can be considered the subscription, the MediatR artifact can discover all the event handlers for each event". Handlers get their collaborators by constructor injection; the persistence context is "scoped", which "coincides with the HttpRequest scope". eShop [R2] registers handlers by assembly scan (`RegisterServicesFromAssemblyContaining`). The lifetime MediatR gives those handlers is not stated in [MS1] or in eShop's own code (it is a fact owned by MediatR, outside the brief).
- Evans [E1, quoted from his book by Microsoft in MS2]: the application layer "does not have state reflecting the business situation, but it can have state that reflects the progress of a task for the user or the program."
- Martin: no statement on the lifetime of interactors, presenters, or anything else in the examined posts.
- Not answered first-hand: whether a Clean Architecture interactor may itself be the subscriber. The examined implementations always use a separate handler/subscriber object or a per-call registration made by surrounding application-layer plumbing.

### 6. Who creates and drives the aggregate

- Vernon [V2]: "Use a repository or domain service to look up dependent objects ahead of invoking the aggregate behavior. A client application service may control this, then dispatch to the aggregate". "Having an application service resolve dependencies frees the aggregate from relying on either a repository or a domain service."
- Vernon [V1]: aggregate methods can "act as factories. That is, they each respectively create a new aggregate instance and return a reference to it"; the "transactional application service" then adds it to a repository.
- Vernon's sample [R1]: `ProductApplicationService.newProductWith` takes a command object, gets the next identity from the repository, calls `new Product(...)`, saves it, and commits. The method returns the new id as a string.
- Evans [E1, "Factories"]: "Shift the responsibility for creating instances of complex objects and aggregates to a separate object, which may itself have no responsibility in the domain model but is still part of the domain design." "Create an entire aggregate as a piece, enforcing its invariants." [E1, "Aggregates"]: "allow external objects to hold references to the root only".
- Dahan [D1]: the service-layer handler opens session and transaction, loads the entity, calls `c.DoSomething()`, commits.
- Microsoft [MS1]: "Receive the command in a command handler. Execute a single aggregate's transaction. (Optional) Raise domain events for side effects". eShop [R2]: `CreateOrderCommandHandler` does `new Order(...)`, calls `order.AddOrderItem(...)`, `_orderRepository.Add(order)`, then `UnitOfWork.SaveEntitiesAsync`. It returns `bool`.
- Martin [M1]: use cases "orchestrate the flow of data to and from the entities, and direct those entities to use their enterprise wide business rules to achieve the goals of the use case."

### 7. What may cross the use case boundary

Martin is the only owner of this rule.

- Dependency Rule [M1]: "source code dependencies can only point inwards. Nothing in an inner circle can know anything at all about something in an outer circle."
- Flow of control [M1]: "It begins in the controller, moves through the use case, and then winds up executing in the presenter." "we have the use case call an interface (Shown here as Use Case Output Port) in the inner circle, and have the presenter in the outer circle implement it." The diagram shows Controller -> "Use Case Input Port" (interface), implemented by "Use Case Interactor", which uses "Use Case Output Port" (interface), implemented by Presenter.
- Data [M1]: "Typically the data that crosses the boundaries is simple data structures. You can use basic structs or simple Data Transfer objects if you like. Or the data can simply be arguments in function calls. ... The important thing is that isolated, simple, data structures are passed across the boundaries. We don't want to cheat and pass Entities or Database rows." "when we pass data across a boundary, it is always in the form that is most convenient for the inner circle."
- Request/response [M2]: "the controllers unpack the HttpRequest object into a simple vanilla data structure, and then pass that data structure to an interactor object that implements the use case by invoking business objects. The interactor then gathers the response data into another vanilla data structure and passes it back to the UI. The views do not know about the business objects."
- [M3]: components "receive requests in the form of primitive data structures (POJOs) that arrive from a source that is decoupled from the component via a polymorphic input boundary" and "respond to these requests by creating new primitive data structures and sending them to an output sink that is decoupled from the component via a polymorphic output boundary." "Nothing in the Clean Architecture demands that the messages need to be either synchronous or asynchronous."
- Interface Adapters [M1]: "The Presenters, Views, and Controllers all belong in here."
- Events: not mentioned in [M1][M2][M3].

What the DDD sources do at the same boundary:

- Microsoft [MS2]: "the domain entity is contained within the domain model layer and should not be propagated to other areas that it does not belong to, like to the presentation layer."
- Microsoft [MS1]: domain events stay "in-process, and within the same domain"; what leaves is a separate integration event, "published through an event bus from any specific domain event handler."
- Event payloads differ: Dahan's event holds the entity (`Customer`) [D1]; eShop's `OrderStartedDomainEvent` holds the `Order` aggregate [MS1][R2]; Vernon's events hold identities and values only (`TenantId`, `BacklogItemId`, `int hoursRemaining`, `occurredOn`) [V3], and "message-based domain events containing aggregate identities are sent around the enterprise" [V2].
- Layering differs from Martin's: in Microsoft's DDD guide "the Application layer depends on Domain and Infrastructure" [MS2], and the application layer is the Web API project itself. Martin's rule has no layer depending outward. Microsoft's Clean Architecture guide [MS3] instead has UI and Infrastructure both depend on Application Core.
- Return values: Vernon's samples and eShop return values from command-side methods (`String` id, `bool`) [R1][R2]. None of the examined implementations routes command outcomes through a Clean Architecture presenter / output port.

### 8. Transactions and consistency around events

- Evans [E1, "Aggregates"]: "Within an aggregate boundary, apply consistency rules synchronously. Across boundaries, handle updates asynchronously."
- Vernon [V2]: "if executing a command on one aggregate instance requires that additional business rules execute on one or more other aggregates, use eventual consistency." Decision aid: "If it is another user's job, or the job of the system, allow it to be eventually consistent."
- Dahan [D1]: handlers run "within the same transaction as the regular domain work".
- Microsoft [MS1]: "both approaches (single atomic transaction and eventual consistency) can be right." Dispatching before commit puts handler side effects in the same transaction; after commit "you need to deal with eventual consistency". eShop uses the former.

### 9. Martin's book on the flow through interactor and presenter (first-hand) [M4]

- Chapter 22 repeats the 2012 post [M1]: "The presenters, views, and controllers all belong in the interface adapters layer."; "So we have the use case call an interface (shown in Figure 22.1 as "use case output port") in the inner circle, and have the presenter in the outer circle implement it."; "Typically the data that crosses the boundaries consists of simple data structures."; "We don't want to cheat and pass Entity objects or database rows."
- "A Typical Scenario" (web-based Java system): "The Controller packages that data into a plain old Java object" and "passes this object through the InputBoundary to the UseCaseInteractor." "The UseCaseInteractor interprets that data and uses it to control the dance of the Entities." "the UseCaseInteractor gathers data from the Entities and constructs the OutputData as another plain old Java object." "The OutputData is then passed through the OutputBoundary interface to the Presenter." "the Presenter will load the ViewModel with corresponding Strings already formatted properly for the user." "The ViewModel contains mostly Strings and flags that the View uses to display the data." "All dependencies cross the boundary lines pointing inward, following the Dependency Rule."
- The excerpt (pages 1-2) does not mention events, subscriptions, or how long interactor, presenter, or view model live.

### 10. The combination: where handlers sit (second-hand) [G1]

- Domain layer: "The Domain Model is also where Domain Events "live"." They fire "when an entity changes" and carry "the changed properties new values."
- Application layer, command side: application services / command handlers "use a repository to find one or several entities; tell those entities to do some domain logic; and use the repository to persist the entities again".
- Application layer, events: "This layer also contains the triggering of Application Events, which represent some outcome of a use case." "These events trigger logic that is a side effect of a use case, like sending emails, notifying a 3rd party API, sending a push notification, or even starting another use case that belongs to a different component of the application."
- Dispatch: "the Application Service might want to notify the whole system that that use case has happened", in which case "it will also depend on an event dispatcher to trigger the event."
- Reaction: across components, A should "use an event dispatcher to dispatch an application event" and "the event listener in B will trigger the desired action." The listener is a separate unit from the use case.
- Graca names two kinds of event (domain events in the domain model; application events triggered by the application layer). The first run's sources name domain events and integration events [MS1].
- Not stated in [G1]: which objects may cross the application-core boundary as events; whether events may be consumed outside the application core; anything on presenters / output ports for command outcomes; lifetimes.
- No opened source, first- or second-hand, says whether a Clean Architecture interactor may itself subscribe to or handle domain events.

### 11. Desktop: a view reflecting a domain event (second-hand) [T1]

- Tietze (Mac desktop app, Swift) first replaces a query with a command plus an output port: "Instead of querying `BoxAndItemService` for an ID, the view controller can now command it to provision a new `Box`." "The service won't do anything else." "the `ItemViewController` in return receives the command to `consume()` a `BoxId`", which "will trigger adding a new node with the appropriate `BoxId` to the outline view."
- He then moves to events: "Posting "Box was created" events is the domain's responsibility." "there needs to be an event handler which subscribes to Domain Events in the application layer and displays the additions in the view."
- Mechanism: "Using `NotificationCenter` as a domain event publisher"; "I prefer not to over-complicate things even more and stick to plain old notifications for now."
- What reaches the view in the output-port variant is an identity (`BoxId`), not the entity.
- Not found in the readable sample: who creates and owns the event handler, when it subscribes and unsubscribes, and what the handler passes to the view (code blocks were not returned by the fetch).
- [B1] (console app, not event-based): the main application code creates view and presenter together at startup; "the Presenter renders changes directly to the View". Bew rejects an observer between view model and view: "Opting for an observer isn't great because we don't want the `ViewModel` to attract more than one reason to change."

### 12. Command outcomes through output ports (first-hand [M4], second-hand [B1])

- [M4] (first-hand): the outcome is `OutputData` passed "through the OutputBoundary interface to the Presenter"; see finding 9. [M2] (first run) instead says the interactor "passes it back to the UI".
- [B1] (second-hand): Martin's book treats the presenter/view separation in chapter 23 "Presenters and Humble Objects", but "there is no trace of code" showing how it translates into code. Bew's conclusion: "what matters most when working towards a Clean Architecture is to always keep the Dependency Rule in mind", with "the simplest possible design that sticks to that principle."
- No opened source shows output ports/presenters and domain events used together for the same command.

### 13. Rust: how events leave the aggregate (second-hand) [RS1][RS2][RS3]

| | `cqrs-es` [RS1] | `bitpill` [RS2] | howtocodeit guide [RS3] |
|---|---|---|---|
| Kind | event-sourcing framework | terminal-UI app, layers `domain/`, `application/`, `infrastructure/` | web service, ports and adapters |
| Aggregate raises by | returning events from the command method | pushing to its own list | no domain events |
| Who delivers | framework object | application service, through an event bus | service calls a notifier port directly |
| When | after the events are persisted | "only after a successful save" | after the repository call succeeds |

- `cqrs-es` [RS1]: `async fn handle(&self, command: Self::Command) -> Result<Vec<Self::Event>, AggregateError<Self::Error>>` (a later section shows `handle` also receiving `services: &Self::Services`). "The `handle` method does not allow any mutation of the aggregate, state should be changed only by emitting events." `fn apply(&mut self, event: Self::Event)`: "An event is a historical fact, it can be ignored, but it should never cause an error." Driving: "a CQRS framework to load up the aggregate, process incoming commands, persist the events and apply them to our queries"; `CqrsFramework` "takes an `EventStore` and a vector of boxed `Query`s"; called as `cqrs.execute(aggregate_id, DepositMoney{ ... })`. Reaction: "Once events are published they can be consumed by our queries (a.k.a., views)."; `async fn dispatch(&self, aggregate_id: &str, events: &[EventEnvelope<BankAccount>])`. The reacting `Query` objects are handed to the framework when it is built. The guide does not discuss layers or hexagonal architecture.
- `bitpill` [RS2]: `pub enum DomainEvent` with variants such as `MedicationCreated`, `DoseTaken`. The aggregate has `events: Vec<DomainEvent>, // internal event queue`; the constructor `Medication::new` pushes `MedicationCreated`; `pub fn drain_events(&mut self) -> Vec<DomainEvent>` uses `std::mem::take(&mut self.events)`. Application service: `self.repository.save(&medication).await?;` then `// Dispatch only after a successful save`, `for event in medication.drain_events() { self.event_bus.publish(event).await?; }`. The service's `execute(&self, cmd: CreateMedicationCommand) -> Result<MedicationId, ApplicationError>` returns a value. The repository port trait "lives in `application/ports/`". The page does not define the event bus, any handler, the handlers' layer, or how the terminal UI learns of events.
- howtocodeit [RS3]: `Service<R, M, N>` holds `repo`, `metrics`, `notifier` (ports `AuthorRepository`, `AuthorMetrics`, `AuthorNotifier`). After the repository call: "On success, we submit success metrics, then trigger notifications." (`self.notifier.author_created(...)`). Events appear only as an option: "we may want to dispatch an event for other parts of our system to consume asynchronously." Lifetime: "The only responsibilities of your `main` function are to bring your application online and clean up once it's done."; `main` must "construct the `Service`s required by the application, inject them into our handlers"; the service is shared as `Arc` with a `'static` bound; "every `AuthorRepository` will live for the whole program." Domain types (`&CreateAuthorRequest`, `Author`) cross the port; transport types stay in the adapter.
- Side by side with the first run: `bitpill` matches Microsoft's deferred mechanism [MS1] but dispatches after save from the application service rather than before save from infrastructure [R2]; `cqrs-es` has the aggregate return events instead of holding them; neither uses a static publisher (Dahan, Vernon).
- None of the three shows Rust channels, a subscriber registering or unregistering, or a presenter.

## Limitations

Second run:

- **Gap 1 (combination) partly open.** One practitioner article [G1] covers layer placement. Whether an interactor may subscribe, and whether a domain event may cross the use case boundary, is stated by no opened source.
- **Gap 2 (desktop) partly open.** One desktop source [T1] places the subscribing handler in the application layer and has it update the view; ownership and lifetime of that handler were not found. Only the free sample chapter was read; code blocks were missing from the fetched text.
- **Gap 3 (outcomes through presenters, with events) open.** No source combines the two.
- **Gap 4 (Rust) partly open.** Returning events and collecting a list are documented; channels, subscriber lifetime, and UI reaction are not. [RS1] is an event-sourcing framework, a narrower setting than the question. [RS2]'s `tui-presentation.md` and source code were not opened. The last 3,220 characters of [RS3] were not read.
- **Gap 5 (Martin) open.** Only the chapter 22 excerpt, pages 1-2, was accessible; page 3 ("Conclusion") was not opened. Chapter 23 "Presenters and Humble Objects", chapter 26 "The Main Component", and all talks remain unexamined. The excerpt says nothing on events or lifetimes.
- **Unreached**: Stack Overflow thread 45921928 (reported by a search summary to concern interactor-calls-presenter vs returning data; not verified); Medium "Clean DDD lessons: presenters".
- **Untraced**: a search summary described a desktop design where a "ShowWindow" use case object subscribes an event handler when a window opens and unsubscribes when it closes. The page it was attributed to [X1] does not contain this; no source was found. Not a finding.
- **Quote fidelity**: second-run pages were read through an extracting/summarising fetch tool; wording of quotes should be checked against the originals before being relied on verbatim.
- **Size limit reached** (eight pages, three Rust). Not examined: Jimmy Bogard's domain-event posts, Jason Taylor's and Steve Smith's Clean Architecture templates, eShopOnWeb, further Rust projects.

First run:

- **Martin on events and lifetimes: first-hand sources fall short.** His freely accessible posts say nothing about domain events, who subscribes, or how long interactors/presenters live. The book *Clean Architecture* (2017) and his videos/talks were not examined.
- **The combination itself.** No examined first-hand source describes DDD domain events inside Martin's four-circle layout with input/output ports. Microsoft's [MS3] names "Domain Events and Handlers" under Clean Architecture but in a merged core without a separate use case layer; its detailed event wiring [MS1] is written for a layering where the application layer depends on infrastructure.
- **Desktop / long-lived process.** All examined implementations are request/response servers (thread per request, scoped containers). None shows a desktop app, a UI reacting to a domain event, or a subscriber that lives for the whole program run except Vernon's static notification timer.
- **Evans.** Only the DDD Reference was read; it does not cover publishing or handling mechanics. His book's application-layer definition is cited via Microsoft's quotation.
- **Vernon.** *Implementing Domain-Driven Design* chapter 8 (Domain Events) not read; the mechanics come from the 2011 essays and the sample code. Only the agile-PM and identity contexts of the samples were opened, and only the files named in References.
- **Dahan.** Only *Domain Events - Salvation* read. His earlier *Domain Events - Take 2* and *How to create fully encapsulated Domain Models* were not opened.
- **Microsoft.** Handler lifetime under MediatR is not stated in the examined pages or eShop code. The eShopOnWeb reference app (the Clean Architecture sample named in [MS3]) was not examined; neither were Jimmy Bogard's posts that [MS1] credits for the deferred approach (outside the brief's author list).
- **Reference implementations.** Limit of two reached. Martin's own code samples were not searched for or examined.
- **Rust.** No first-hand Rust reference implementation found; search was limited to the owners' GitHub accounts.

## Recommended reading

1. Robert C. Martin, *The Clean Architecture* - https://blog.cleancoder.com/uncle-bob/2012/08/13/the-clean-architecture.html - the four circles, the Dependency Rule, and what crosses a boundary, in one short post.
2. Microsoft, *Domain events: design and implementation* - https://learn.microsoft.com/en-us/dotnet/architecture/microservices/microservice-ddd-cqrs-patterns/domain-events-design-implementation - compares immediate vs deferred dispatch and says where handlers live; quotes Evans, Vernon, and Dahan's pattern.
3. Herberto Graca, *DDD, Hexagonal, Onion, Clean, CQRS, ... How I put it all together* - https://herbertograca.com/2017/11/16/explicit-architecture-01-ddd-hexagonal-onion-clean-cqrs-how-i-put-it-all-together/ - the only opened overview of the combination itself: layers, ports, command handlers, events and listeners in one picture (second-hand; on the long side of 15 minutes).

Dropped from the first run's list to stay at three: Udi Dahan, *Domain Events - Salvation* [D1] (still the shortest statement of the original pattern).

## References

- [E1] Eric Evans, *Domain-Driven Design Reference: Definitions and Pattern Summaries*, 2015. https://www.domainlanguage.com/wp-content/uploads/2016/05/DDD_Reference_2015-03.pdf (index: https://www.domainlanguage.com/ddd/reference/)
- [V1] Vaughn Vernon, *Effective Aggregate Design, Part I: Modeling a Single Aggregate*, 2011. https://www.dddcommunity.org/wp-content/uploads/files/pdf_articles/Vernon_2011_1.pdf
- [V2] Vaughn Vernon, *Effective Aggregate Design, Part II: Making Aggregates Work Together*, 2011. https://www.dddcommunity.org/wp-content/uploads/files/pdf_articles/Vernon_2011_2.pdf
- [V3] Vaughn Vernon, *Effective Aggregate Design, Part III: Gaining Insight Through Discovery*, 2011. https://www.dddcommunity.org/wp-content/uploads/files/pdf_articles/Vernon_2011_3.pdf
- [M1] Robert C. Martin, *The Clean Architecture*, 2012-08-13. https://blog.cleancoder.com/uncle-bob/2012/08/13/the-clean-architecture.html (diagram: https://blog.cleancoder.com/uncle-bob/images/2012-08-13-the-clean-architecture/CleanArchitecture.jpg)
- [M2] Robert C. Martin, *Clean Architecture*, 2011-11-22. https://blog.cleancoder.com/uncle-bob/2011/11/22/Clean-Architecture.html
- [M3] Robert C. Martin, *Clean Micro-service Architecture*, 2014-10-01. https://blog.cleancoder.com/uncle-bob/2014/10/01/CleanMicroserviceArchitecture.html
- [D1] Udi Dahan, *Domain Events - Salvation*, 2009-06-14. https://udidahan.com/2009/06/14/domain-events-salvation/
- [MS1] Microsoft, *Domain events: Design and implementation* (.NET Microservices guide). https://learn.microsoft.com/en-us/dotnet/architecture/microservices/microservice-ddd-cqrs-patterns/domain-events-design-implementation
- [MS2] Microsoft, *Designing a DDD-oriented microservice*. https://learn.microsoft.com/en-us/dotnet/architecture/microservices/microservice-ddd-cqrs-patterns/ddd-oriented-microservice
- [MS3] Microsoft, *Common web application architectures* (section "Clean architecture"). https://learn.microsoft.com/en-us/dotnet/architecture/modern-web-apps-azure/common-web-application-architectures
- [R1] Vaughn Vernon, `IDDD_Samples`, commit `9b27b11773f62afb5d1b541abf51fb36516a7250`. https://github.com/VaughnVernon/IDDD_Samples - files read: `iddd_common/.../domain/model/DomainEventPublisher.java`, `iddd_agilepm/.../application/ApplicationServiceLifeCycle.java`, `iddd_agilepm/.../application/product/ProductApplicationService.java`, `iddd_agilepm/.../domain/model/product/Product.java`, `iddd_identityaccess/.../application/IdentityAccessEventProcessor.java`
- [R2] Microsoft, `dotnet/eShop`, commit `913acea66708a59595351174cee9b29f37179d29`. https://github.com/dotnet/eShop - files read: `src/Ordering.Domain/SeedWork/Entity.cs`, `src/Ordering.Domain/AggregatesModel/OrderAggregate/Order.cs`, `src/Ordering.Infrastructure/MediatorExtension.cs`, `src/Ordering.Infrastructure/OrderingContext.cs`, `src/Ordering.API/Application/Commands/CreateOrderCommandHandler.cs`, `src/Ordering.API/Application/DomainEventHandlers/OrderCancelledDomainEventHandler.cs`, `src/Ordering.API/Extensions/Extensions.cs`
- [M4] Robert C. Martin, *Clean Architecture: A Craftsman's Guide to Software Structure and Design* (2017), chapter 22 excerpt "The Clean Architecture Dependency Rule", InformIT, 2017-11-18, pages 1-2. https://www.informit.com/articles/article.aspx?p=2832399 and https://www.informit.com/articles/article.aspx?p=2832399&seqNum=2
- [G1] Herberto Graca, *DDD, Hexagonal, Onion, Clean, CQRS, ... How I put it all together*, 2017-11-16 (updated 2020-03-20). https://herbertograca.com/2017/11/16/explicit-architecture-01-ddd-hexagonal-onion-clean-cqrs-how-i-put-it-all-together/ (second-hand)
- [T1] Christian Tietze, *Exploring Mac App Development Strategies*, online sample, "Part 2: Sending Messages Inside of the App". https://leanpub.com/read/develop-mac-apps-clean-architecture-swift/leanpub-auto-part-2-sending-messages-inside-of-the-app (second-hand)
- [B1] Joe Bew, *Clean Architecture: presenters dilemma*, 2021-06-05 (date from URL). https://joebew42.github.io/2021/06/05/clean-architecture-presenters-dilemma (second-hand)
- [RS1] `cqrs-es` project, *CQRS and Event Sourcing using Rust*. https://doc.rust-cqrs.org/print.html (second-hand for the question)
- [RS2] `bitpill` crate 0.3.5, `docs/ddd-in-rust.md`. https://docs.rs/crate/bitpill/0.3.5/source/docs/ddd-in-rust.md (second-hand)
- [RS3] How To Code It, *Master hexagonal architecture in Rust*, v1.1.7. https://www.howtocodeit.com/articles/master-hexagonal-architecture-rust (second-hand)
- [X1] candiy project, design page. https://candiy.readthedocs.io/en/latest/design/index.html (opened, not used)
