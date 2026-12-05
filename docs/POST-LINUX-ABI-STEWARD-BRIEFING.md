# Steward briefing on work after the Linux ABI campaign

The operator identified native libraries as the next capability to consider.
The compiler continuation plan already reserves NC37–NC45 for this. The
recommended first milestone is a Linux Ken-to-Ken static library that a later
compilation can consume as a checked dependency and link into an executable.
It should establish the artifact and calling contract that shared libraries
and foreign consumers can build on.
[Compiler continuation plan](program/08-compiler-continuation.md#L224)

This briefing is grounded in the freshly pulled `main` at `99b5501c1`.
The combined native service-and-supervisor exit is recorded as `draft`, the
interpreter supervisor as `ready`, and native readiness parity as `active`.
Use the campaign's stated exit criteria when deciding when the follow-on work
starts. The status here is a reading of the issue records at that revision.
[Campaign exit](program/10-linux-abi-completion.md#L282)
[Combined exit](program/issues/LINUX-ABI-EXIT-SERVICE-SUPERVISOR.md#L1)
[Interpreter supervisor](program/issues/LINUX-ABI-EXIT-SUPERVISOR.md#L1)
[Native readiness](program/issues/PX12-NATIVE-READINESS-PARITY.md#L1)

## What the library milestone needs to establish

The driver already represents and selects a `Library` manifest target. The
selection test records it as a non-executable entry point, and native target
preparation currently requires `Executable`. `ken native-build` builds the
checked Program I `main`. The missing path is from a library's selected export
closure through native emission to a later consumer's checked import and link.
[Library selection test](../crates/ken-elaborator/src/compiler_driver.rs#L9456)
[Native preparation](../crates/ken-elaborator/src/compiler_driver.rs#L2355)
[CLI help](../crates/ken-cli/src/main.rs#L857)

The producer and consumer need two related artifacts. The compiled interface
and checked package evidence carry the exact exports, stable identities,
dependency hashes, obligations, and `trusted_base_delta`. The native object
or archive supplies implementation code. The consumer checks the interface
and its certificates and verifies that the object is the native artifact
bound to that interface. Evidence that the linked program preserves behavior
belongs in the native trust report as a separate claim.
[Library artifact requirements](program/08-compiler-continuation.md#L224)
[Compiled interface and consume-time recheck](../spec/60-security/63-supply-chain.md#L38)

### Proposed work-package cuts

1. **Confirm the executable baseline and define the library contract.** Use
   the NC27 closeout criteria to record what the current executable path
   establishes. Identify the NC28–NC36 validation prerequisites required for
   this first library import. Bring in the checked-package and executable
   envelope portion of `SPEC-ALIGN-B1` before settling a companion format.
   The result should define the identity of an export, the native and semantic
   binding, the first callable value shapes, and who owns the runtime state.
   The Steward can route the artifact rules to Spec and the emission and
   linkage boundaries to the Architect for design review.
   [NC27 closeout](program/wp/NC27-executable-phase-closeout.md#L28)
   [NC28–NC36](program/08-compiler-continuation.md#L205)
   [Envelope work](program/issues/SPEC-ALIGN-B1.md#L45)
2. **Produce and consume one separately compiled Ken library.** Start with
   one public, pure, first-order function on a supported Linux target. The
   library build should emit a relocatable object or static archive and its
   bound semantic companion. A separate consumer should import against just
   these deliverables, with the provider source absent, and link the emitted
   code into a runnable executable. This gives Runtime and Language a shared
   end-to-end acceptance case for the linker and the checked import path.
3. **Pin the acceptance evidence.** Give the consumer two runtime inputs that
   yield distinct expected results. Verify that it calls the separately
   emitted symbol and that both results agree with a source-graph build.
   Substitute a mismatched companion or native archive for the same public
   export and require a refusal before linking. Record which artifact,
   closure, and ABI facts were checked and which behavior was tested.

Static linkage exercises checked import, export identity, symbol binding,
and runtime ownership under the existing Linux target. Shared libraries add
load-time resolution, initialization and lifetime rules, and version and ABI
compatibility. Public C exports and Rust wrappers add their own argument,
allocation, handle, and error contracts. Those are successive extensions of
the library milestone.
[Library modes](program/08-compiler-continuation.md#L232)
[Foreign ABI prerequisites](program/08-compiler-continuation.md#L274)

## Other follow-on capabilities recorded in the docs

- **Package management.** The deferred round includes explicit membership,
  persisted package and instance manifests, lockfiles, and cross-package
  instance coherence at the manifest boundary. The accepted design gives
  source and compiled dependencies the same `admits` relation. Coordinate the
  compiled import contract with this work. The proposed static fixture can
  use explicitly supplied artifacts while package discovery and distribution
  remain separate deliverables.
  [Package resolution decision](adr/0014-cross-package-resolution-and-fail-closed-collision.md#L605)
  [Deferred admission work](program/14-spec-mission-alignment-campaign.md#L651)
- **Compiler assurance.** NC28–NC36 covers context-sensitive runtime-artifact
  validation, checked-core lowering certificates, runtime IR to Cranelift
  translation validation, reproducibility, and stronger trust reports. The
  roadmap puts it before the library campaign. Linux executable parity is
  evidence for the supported executable paths. The library contract should
  make its own prerequisite checks explicit.
  [Validation campaign](program/08-compiler-continuation.md#L205)
- **Interoperability, provenance, and foreign calls.** `SPEC-ALIGN-B1` is
  captured for after the full Linux ABI campaign. It also covers Ward and
  provenance formats, FFI buffer profiles, and durable value encoding.
  NC46–NC54 covers the broader public C ABI, generated Rust wrappers,
  explicit foreign symbol binding, and effect authorization for the library
  boundary. The Linux campaign already supplies authorized host operations
  to the executable path.
  [Protocol profiles](program/issues/SPEC-ALIGN-B1.md#L14)
  [Linux campaign scope](program/09-posix-linux-abi-campaign.md#L215)
  [FFI campaign](program/08-compiler-continuation.md#L262)
- **Further platform work.** Linux ABI II captures `io_uring`, netlink and
  cgroups, confinement, typed `ioctl`, and MMIO. Cross-compilation and non-Linux
  targets are separately deferred. LLVM, C, and Wasm are possible secondary
  compiler targets.
  [ABI II boundary](program/10-linux-abi-completion.md#L345)
  [Cross-platform ruling](program/diary/STANDING.md#L86)
  [Compiler targets](program/07-compiler-program.md#L44)
- **Behavioral assurance, tooling, and self-hosting.** Ward is a sibling
  project for model checking, generated tests, and runtime monitoring over
  Ken's export and trace interface. Ken has a finite-sample property runner
  today. Editor integration is recorded in the tooling backlog. NC55+
  proposes Ken-authored or Ken-checked passes while retaining the Rust kernel
  and bootstrap compiler.
  [Ward workstream](program/03-program-of-work.md#L342)
  [Property runner](../catalog/packages/Tooling/Testing/Property.ken.md#L1)
  [Editor backlog](program/03-program-of-work.md#L521)
  [Self-hosting](program/08-compiler-continuation.md#L329)
