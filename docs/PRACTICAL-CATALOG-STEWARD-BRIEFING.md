# Steward briefing on the catalog for practical software engineering

**Operator direction.** Focus the catalog's initial growth on practical and
commercial software engineering. Build reusable foundations for system tools,
then the components for network services, storage, and other applications,
and then frameworks that assemble those components. Core utilities, API
servers, and secure tunnels are examples of the kinds of software to enable.

The target is a Ken application whose author imports the generic parts and
adds domain types, business rules, and policy. An API service should be able
to import its protocol, wire format, database and service clients, and server
lifecycle. A secure tunnel should be able to import its packet handling,
timers, key and cryptographic interfaces, and network transport, then define
its own protocol state and policy. For both, the package contracts should say
what the application can assume and what it still has to establish.

## Choose work from applications and build the dependencies first

The existing charter calls this **top-informed, bottom-proven**. Start with
a concrete application and a few important success and failure scenarios.
Write down what a client would import and which properties it would rely on.
Then trace those needs down to the first missing or awkward dependency. Build
and prove that dependency in its owning package before assembling the higher
layer. Use a second client to check a proposed generalization when the choice
of interface depends on whether it fits both clients.

Use this to reorder future catalog expansion. Continue mathematics when a
practical client pulls it in, such as exact amounts, dependency analysis,
intervals for scheduling, or statistics for operations. Treat further depth
in a mathematical domain as a separate priority choice. Preserve the value of
the existing proved packages and reuse them wherever the workloads call for
them.
[Catalog charter and demand-pull method](program/06-catalog-campaign.md#L155)

## Capabilities to build toward

### System tools and common application foundations

Make ordinary system tools assemble from checked arguments, configuration,
diagnostics, byte and text processing, path and directory operations, bounded
streams, and explicit process and resource lifetimes. File-copy, listing,
linking, and inspection tools expose different contracts about what a path
denotes, which operations follow links, what a partial transfer means, and
which failures leave the destination intact. Use the applications to exercise
those contracts through the real host boundary. Package the reusable plans,
parsers, and policies so other tools can adopt them.

`ArgParse`, `System.Error`, `System.Resource`, and `TreeMirror` give the work
a concrete starting point. `LineService` and `Supervisor` already show how a
pure, checked transition can return actions for a separate effect driver.
Inspect and reuse these interfaces before commissioning parallel abstractions.
[Arguments](../catalog/packages/Application/CommandLine/ArgParse.ken.md#L1)
[Errors](../catalog/packages/Capability/System/Error.ken.md#L1)
[Lifetimes](../catalog/packages/Capability/System/Resource.ken.md#L1)
[Tree planning](../catalog/packages/Capability/Filesystem/TreeMirror.ken.md#L1)
[Connection state](../catalog/packages/Capability/Net/LineService.ken.md#L1)
[Supervisor policy](../catalog/packages/Capability/Process/Supervisor.ken.md#L1)

### Interchange, protocols, and service clients

Build a path from wire bytes to typed messages and back. A client needs
incremental decoding across arbitrary read boundaries, explicit size limits,
actionable errors, and a specification for canonical output where the format
requires it. Keep framing, encoding, protocol state, and transport visible
as separate responsibilities. That lets a parser run in a command-line tool,
a server, or a test without importing the entire network stack.

For databases and other services, frame one concrete client against a real
consumer. Identify what the protocol and adapter can promise about decoding,
transaction boundaries, deadlines, cancellation, and recovery. Expose choices
such as a retry policy at the application or deployment boundary. Reuse a
shared abstraction when several clients need the same guarantee. Start from
the assurance a particular driver can support, including assumptions about the
remote service. A database client is a useful early dependency for an API
server. A database engine would be a separate workload if the project chooses
to pursue it.

For example, the existing JSON codec proves a round trip through tokens.
A wire-facing client may need a further character and byte layer, with
escaping, UTF-8, number spelling, and observable failures. Frame that work
against the format and client that need it, with their actual boundary cases.
[JSON token codec](../catalog/packages/Data/Serialization/JsonCodec.ken.md#L1)
[Deferred wire-format scope](../spec/50-stdlib/71-serialization.md#L190)

### Application assembly and frameworks

Once components can be used together, assemble reusable server and client
facilities for routing, typed request decoding, response encoding,
authentication hooks, resource setup and teardown, and operational signals.
Keep the application in charge of effects such as database writes and of
decisions such as authorization, transaction scope, and retry behavior.
Request-level defaults should be inspectable from the documented entry point.

Use two small applications with different routes and policies to test the
framework boundary. The second should replace handler logic and supply its
own settings and policy while reusing the request lifecycle. Measure which
generic code still has to be duplicated. That remaining code is evidence for
the next framework or catalog change.

## Candidate reference workloads

These are ways to test readiness. Select the specific examples when framing
the work, using existing catalog and campaign artifacts as the baseline.

1. **A filesystem or process tool.** Extend an existing example or pick a
   complementary one that exercises bounded I/O, safe path handling, error
   propagation, and cleanup. Observe a successful run and a failure whose
   effects matter, such as an incomplete scan that must leave an existing
   destination untouched. Reuse the generic pieces in a second tool.
2. **A small stateful network service.** Build an endpoint from transport,
   protocol, wire-format, and storage packages. Give it one domain invariant
   and one explicit persistence policy. Exercise a valid request, a malformed
   request, and a storage failure or timeout. For the first slice, choose an
   independently observable persistence operation that resolves a concrete
   driver question. Then try a second endpoint or service against the same
   components to see what the framework should own.
3. **An infrastructure or security-protocol workload.** Use a long-running
   worker, protocol gateway, or secure tunnel as a cross-check on the service
   stack. Such a workload can pull in packet codecs, bounded queues, timers,
   cancellation, explicit lifecycle, and security contracts. A secure-tunnel
   candidate should separate the application protocol's state and policy from
   the audited cryptographic boundary. Its reusable dependencies are useful
   even before the full application is feasible.

The highest-value first combination is an existing system-tool example and a
small stateful service. The former establishes where the Linux ABI already
supports real applications. The latter finds the gap between a working
listener and a reusable application stack.

## Evidence that a package is ready for reuse

- **A real client builds from declared imports.** The package explains its
  use at the top of the entry and shows a checked example with ordinary
  public names. Reach the actual package through the same entry point a
  second client will use.
- **The contract carries its assurance.** Prove public semantic properties
  that can be stated over Ken data and code. For a decoder, examples include
  an appropriate round-trip law and rejection of a specified malformed form.
  For a planner, a proof can show that every generated action stays within
  the admitted policy. Keep assumptions about primitives, transport, and
  the environment visible in the trust boundary.
- **The boundary is exercised.** Use targeted interpreter and native
  observations where the package claims both routes. Test the failure that
  would distinguish a valid composition from an invalid one. For example,
  check both the diagnostic and the persisted state after a failed request.
  Runtime and interoperability evidence should carry its tested or delegated
  status. Ward owns behavioral checks it consumes through Ken's export seam.
- **The next author can find and trust the component.** Name the concept
  owning each API and law. Move generally useful operations and proofs to
  their owning package when a real consumer demonstrates the need. Preserve
  the charter's separate refinement work for naming, presentation, and
  behavior-preserving factoring.
[Proof completion](PRINCIPLES.md#L342)
[Catalog entry standard](program/07-catalog-style-guide.md#L148)
[Ward boundary](adr/0006-behavioral-assurance-complement.md#L33)

## Proposed Steward action

1. **Select a near-term client pair.** Name a system-tool example and a small
   stateful service. Record the small set of imports each ought to use and
   inspect the actual existing providers. Classify each gap by what it needs
   from the catalog, Language, Runtime, native linking, or a foreign service.
2. **Give Foundation the first missing reusable component and its client
   witness.** Frame the smallest deliverable whose checked contract enables
   a real step in the chosen workload. Put package work in dependency order.
   Record concrete compiler or host gaps where the client encounters them.
3. **Give Ergo the reuse and authoring findings from the same workload.**
   Prioritize duplicate glue, discoverability of public contracts, and
   repeated elaboration or diagnostic friction. Route semantics and runtime
   changes to their owners through the existing findings process.
4. **Reassess after the first composition.** Ask which generic code the
   application still owns and which dependencies were assumed. Use the
   second client to test proposals for shared interfaces. Link the first
   separate-compilation or foreign-adapter need to the compiler continuation
   plan when the selected client actually reaches that boundary.
[Team ownership and findings](program/06-catalog-campaign.md#L212)
[Linux ABI exit](program/10-linux-abi-completion.md#L282)
[Library and foreign linkage campaigns](program/08-compiler-continuation.md#L224)
