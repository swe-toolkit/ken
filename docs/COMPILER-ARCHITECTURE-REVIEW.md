# Ken compiler architecture review criteria

The review should answer two questions together. **How does Ken’s compiler
work, and how well does its structure help a human or an agent understand,
verify, and change it?** I’d judge the architecture and implementation against
the same criteria.

- **Organization and navigability.** The main entry points should expose the
  compilation path. Crates and modules should have recognizable
  responsibilities, and their names and dependencies should help you predict
  where an unfamiliar feature lives.
- **Ownership of rules and guarantees.** Each semantic rule should have an
  identifiable authority. At each stage, you should be able to tell what has
  been checked, what later code may assume, and what the next transformation
  must preserve. For Ken in particular, the review should trace both what the
  kernel establishes and what connects the checked program to what actually
  runs.
- **Representations and abstractions.** Each intermediate representation
  should earn its place by making a meaningful fact explicit or a later
  operation simpler. I’d look for duplicate and analogous implementations,
  including ones that look different on the page. Where they express the same
  idea, I’d ask whether one implementation can own the shared invariant and
  give the legitimate differences clear parameters. I’d also check whether
  existing abstractions make callers carry details the abstraction could
  handle itself.
- **Readability for humans and agents.** A human should be able to read the
  main path top-down and see how subtle cases follow from the language rules.
  An agent should be able to find the authoritative code using Ken’s
  terminology, discover its callers, and identify the cases a change must
  cover. Both benefit when types, names, and control flow carry the
  information needed to reason locally.
- **Signs of incremental growth and opportunities to refactor.** I’d examine
  parallel paths, repeated special cases, layers that mostly translate
  between similar forms, and workarounds scattered across callers. Several
  locally sensible decisions can reveal one missing concept or misplaced
  responsibility. A proposed refactor should name that shared cause and show
  what it would simplify in real code.
- **Predictability of change.** Given a change to a checking rule or lowering
  strategy, you should be able to predict where it belongs, which consumers
  it affects, and where a regression would show up. Some changes naturally
  span several stages. The architecture should make those crossings easy to
  explain.

I’d ground the review in a few small programs you recognize from the language
design, including a valid case and a closely related rejected one. We’d
follow the actual code, then compare neighboring features and analogous paths
to see where the same explanation holds. The result should give you **a
working map of the compiler you can use independently**, alongside concrete
findings about where its structure helps and where a refactor would make it
easier to understand or change.

## Running the review

Pin the revision and use the same source examples across three parallel reads.

- **Organization and readability.** Trace the normal entry points and map the
  crates, passes, and representations. Check that source terminology and the
  implementation guide lead a reader to the right code.
- **Semantics and trust.** Follow an accepted program and a nearby rejected
  variant. Trace the authority for each decision and the evidence that later
  stages preserve it.
- **Abstractions and refactoring.** Compare analogous implementations, name
  their shared invariant and real differences, and identify existing helpers
  or types that could carry the invariant.

The lead reconciles the maps against production callers and walks through a
plausible checking change and a plausible lowering change. Record source
anchors, distinguish observed behavior from static findings and hypotheses,
and give each proposed refactor a concrete way to verify it.

See the [Steward report](COMPILER-ARCHITECTURE-REVIEW-REPORT.md) for the
findings and proposed work packages from the first review.
