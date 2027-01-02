# Bytes, I/O, and the FFI

> Status: **§1.1–§1.6 impl-ready (L6); §1.7 contract-pinned (PX8-T); §2–§4
> impl-ready (L7); FS descriptor retirement contract-pinned
> (RT-FS-DESCRIPTOR-INHERITANCE-DUPLICATE)** — elaborated to team-ready rigor
> and normative for the *trust and effect discipline*.
> **§1.1–§1.6 (`Bytes` + binary I/O, L6)** are
> built against the **landed** kernel/runtime (`14 §5` primitives, `41 §3a`
> encoding, `36 §1` effect rows). **§1.7** pins the contract that PX8-R/PX8-F
> must implement; it does not claim that substrate or surface is landed.
> **§2–§4 (the
> `foreign` FFI + the trust boundary, L7)** are elaborated below: the `foreign`
> declaration + C-ABI marshalling (§2), the trust-boundary discipline
> (foreign-as-listed-postulate, `pure`-as-claim, runtime contracts at the edge,
> mandatory effects — §3), and capability gating (§4). `Bytes`, binary I/O, and
> the FFI are how a verified core meets the outside world; the **boundary
> discipline** matters more than the syntax.
>
> **L6 grounding (perishable-frame reconcile):** `Bytes` has the landed durable
> canonical kind tag `0x05` (`41 §3a`); its in-process representation is private
> and is distinct from the serialization/Merkle hash (`§1.5`). Effect tracking
> rides L5's row system (`36 §1`); the one kernel
> admission L5's effect *denotation* needed — W-style (Π-bound) recursive
> inductives for the `ITree` `Vis` node (`14 §8.4`) — **has landed in K1.5**
> (`check_no_pi_bound_recursive` retired, `crates/ken-kernel/src/inductive.rs`),
> so **L6 carries no kernel-staging block** and adds **no new kernel rule**.
>
> **L7 grounding (perishable-frame reconcile):** a `foreign` rides the
> **landed** postulate machinery — `declare_postulate` → opaque constant (`11
> §4`: "how axioms, **FFI signatures**, and abstract interfaces are
> represented") recorded in `trusted_base()` (`18 §4.2`/`§5`) — and the
> **landed** B1 export, which projects every `trusted_base_delta` postulate
> (`25 §3`) into its `P` (assumptions) field under the boundary-label case
> (`71 §2.1`). Marshalling reuses L6's `Bytes`↔`(ptr,len)` (`§1.1`, `41 §1`);
> effects ride the `36 §1.4`
> escape check; capability gating couples Sec2 (`62`). **L7 adds no new kernel
> rule** — `foreign` is an existing postulate, not a new former. Pin against the
> landed code, not this line.

## 1. `Bytes` and binary I/O

`Bytes` is an **immutable, finite byte sequence** — the substrate for binary
protocols, hashing, serialization, and (in L7) FFI buffers. At the world
boundary, `read_bytes` reads bytes from files and `print_line` writes text to
the console. Every such operation is **effect-tracked** (`36`): an I/O
operation that does not carry its effect row is a **type error**. Text is
**never** an implicit reinterpretation of bytes — a
`String` is obtained from `Bytes` only through an **explicit, named**
`bytes_encode`/`bytes_decode` step (no hidden charset). Over that substrate sits
a **lawful serialization round-trip** (`§1.5`), the verified-component target
for G6.

### 1.1 The `Bytes` primitive

`Bytes` is a **primitive type** in the `14 §5` sense — an **opaque type
constant** with **no kernel-level constructors or eliminator**; it adds **no new
kernel rule** (guardrail). Its inhabitants are **literals** (introduced by the
elaborator as opaque primitive values) and the results of the primitive
operations (`§1.2`). This is the same discipline as the L1 numeric primitives
(`35`): the kernel gains an opaque constant plus a small, **audited** set of
registered operation symbols, listed in the trusted-base ledger (`18 §5`).

- **Immutable and finite.** A `Bytes` value never changes after construction;
  there is **no mutating operation** in the surface (the AC1 structural
  property). "Updating" bytes (for example, `slice` or `concat`) returns a value
  without changing either input. Allocation, copying, and sharing are private
  runtime choices (`41 §2`).
- **Durable encoding and private runtime representation (landed `41`).** The
  canonical encoding (`41 §3a`) is the **kind tag `0x05`** followed by the raw
  byte sequence (length-determined). Two `Bytes` values with identical content
  encode identically and compare equal. Their in-process addressing, storage,
  and equality acceleration are private; they are distinct from the
  cryptographic/Merkle hash used for serialization (`§1.5`).
- **The `(ptr, len)` boundary.** A `Bytes` value's machine face is a
  `(pointer, length)` pair (`38 §2` marshalling, `41 §1`). L6 keeps this
  boundary clean and explicit so **L7's** `foreign` marshalling (`Bytes` ↔ a C
  buffer) rides it without rework — but L6 builds **no** `foreign` mechanism.

**Literals (`31 §3`).** Two surface forms denote `Bytes`:

| Form | Example | Meaning |
|---|---|---|
| **byte string** | `b"GET / HTTP/1.1\r\n"` | a byte sequence from a string-like body with escapes (each `\xNN`/ASCII char ⇒ one byte) |
| **hex** | `0x[deadbeef]` | the bytes spelled as hex nibble pairs (here `de`, `ad`, `be`, `ef`) |

The **bracketed** `0x[…]` is the `Bytes` form; the **un-bracketed** `0xFF` is an
**`Int`** literal (`31 §3`, `35`) — the two are different tokens with different
types and must not be conflated. A `b"…"` literal elaborates **directly** to the
`Bytes` primitive (AC1), not via `String` (no decode round-trip at the literal).

The `0x[…]` body is a **contiguous** run of an even number of ASCII hexadecimal
digits, lexed as consecutive nibble pairs; it admits **no internal whitespace or
separator**. `0x[de ad]` is a lexical error, not a spelling of `0x[dead]`. The
groupings that appear as reading aids — the nibble-pair gloss above, and any
spaced `0x[…]` in a doc comment — name the byte boundaries; they are never legal
source. (Readability grouping in Ken's literals is the underscore
digit separator, `31 §3`; if grouping in `0x[…]` is ever wanted it follows that
convention, not whitespace, and is a separate additive decision.)

### 1.2 Core `Bytes` operations (primitive / prelude)

The core operations are primitive operations with registered
`PrimReduction::Op` symbols (`14 §5`). The interpreter evaluates them over
`Bytes` values at runtime, so `bytes_length 0x[deadbeef]` produces `4` as a
value. The landed kernel does not execute these `Bytes` Ops during conversion:
`bytes_length 0x[deadbeef] ≡ 4 : Int` is **not** definitional and the equation
does not close by `Refl`, even on literal operands. The separately specified
registered `leq_int` literal rule and checked-literal `string_to_list_char`
view compute in kernel WHNF (`../10-kernel/16 §2.2`, `../10-kernel/17 §1`);
they do not promote any `Bytes` operation. Kernel conversion for these
`Bytes` Ops remains K3-deferred; these declarations add no reduction rule.

| Op | Type | Notes |
|---|---|---|
| `length` | `Bytes → Int` | byte count; total, non-negative |
| `bytes_at` | `Bytes → Int → Option UInt8` | indexed byte; **partial** (invalid index ⇒ `None`) |
| `bytes_slice` | `Bytes → Int(start) → Int(len) → Option Bytes` | `None` on an invalid span |
| `concat` | `Bytes → Bytes → Bytes` | total; `++` on `Bytes` |
| `empty` | `Bytes` | the zero-length value; `length empty ≡ 0` |

- **Partiality follows the `35 §3` / `43 §2` discipline.** Indexing and slicing
  are the **partial** operations (bounds), handled the same way `35` handles
  `div`/`mod` by zero. `bytes_at b i` returns `None` when `i` is negative or
  outside `b`. `bytes_slice b start len` returns `None` when `start` or `len`
  is negative, or when that span extends past `b`; its third argument is a
  **length**, not an end offset. Neither operation returns a neutral or a
  fabricated byte/empty slice for invalid bounds. For verified code, an
  **obligation-generating** total form over a refinement
  (`at_pf : (b : Bytes) → (i : Int) →
  { And (IsTrue (leq_int 0 i))
        (IsTrue (leq_int (i + 1) (length b))) } → UInt8`, `34 §5`)
  is proven in-range
  ⇒ total and safe; unproven ⇒ a marked partial point that degrades to a runtime
  check (`unknown`/panic), **never** a silent out-of-bounds read. The two faces
  are the §`35 §3` "checked is the runtime face of an undischarged obligation,"
  not a separate mode.
- **A byte is `UInt8`** (`35`); `length`/indices are `Int` (the default integer,
  arbitrary-precision, `35 §2`).
- **Non-definitional laws are propositions** (`14 §5`), not assumed:
  `Equal Int (length (concat a b)) (length a + length b)`,
  `concat`-associativity, `Equal Bytes (concat a empty) a`, etc. — proved in
  the prelude (`50-stdlib/`, `20-verification/`), not baked into the kernel.
- **Exact surface spellings.** The primitive names `bytes_at` and
  `bytes_slice`, their signatures, their total failure behavior, and their
  registered runtime semantics over values are fixed here. Spellings of the
  remaining prelude conveniences (`++` vs `concat`, for example) remain a
  **`31`/prelude naming** detail (oracle-tagged for the build team).

### 1.3 Effect-tracked I/O

Every I/O operation carries its **exact effect row** (`visits`, `36 §1`). The
two landed, ordinary surface witnesses used by this clause are:

| Landed operation | Mandatory row |
|---|---|
| `read_bytes` | `visits [FS]` |
| `print_line` | `visits [Console]` |

Their complete result and capability types are defined by the landed FS and
Console floors; this clause fixes the operation-to-row association. The later
PX11 stream- and datagram-socket producers (§1.13, §1.13.1) carry
`visits [Net]` and supply a real `Net` operation-binding witness. They do
not retroactively alter the L6 `FS` and `Console` witnesses.

- **The no-untracked-I/O guard is the `36 §1.4` escape check — L6 introduces no
  new gate.** Each I/O operation is a `perform_E` site (`36 §1.2`): it is the
  **one** place its label (`FS`/`Console`) enters the inferred row. A call to an
  I/O operation from a context whose declared row does **not** contain that label is
  an **EFFECT-ESCAPE static error** (`ρ_inf ⊄ ρ_decl`). Pure-by-default ⇒ a
  `fn` with **no** `visits` has `ρ_decl = ∅`, so **any** I/O call escapes ⇒
  **untracked I/O is a compile error** (AC2/AC3). The accepting case carries the
  effect in its row; the rejecting case drops it — a **verdict flip**, exercised
  with the **≥2 distinct effects** `FS` and `Console` (`36 §1.4`).
- **Every I/O act is a `Vis` node (`36 §3.1` contract).** The I/O operations are
  the tree's `perform` sites: a function's effects are recoverable from its
  **type** (the latent row `A →[ρ] B`), never hidden between nodes. This is the
  interface Sec/B (`60-`/`70-`) read labels and capabilities off of — L6 must
  not perforate it (no effectful I/O that bypasses a `Vis` node).
- **I/O operations are not kernel primitives.** Unlike the **pure** `Bytes` ops
  (`§1.2`, which carry registered interpreter dispatch), an I/O operation is an
  **effect-performing surface operation** whose
  denotation is an `ITree` `Vis` node (`36 §2`), **not** a kernel reduction — it
  computes no literal in the kernel and adds **nothing** to the TCB. The kernel
  admission this denotation needs (W-style recursive inductives) **landed in
  K1.5** (banner + `14 §8.4`).
- **Capabilities (`36 §3`) are the authority face of the same row.** An I/O
  operation may additionally take a capability token (`using c : Cap FS`) to
  express least authority; L6 specifies the **effect-row** obligation (the
  type-error-if-untracked guarantee) and leaves capability *threading* as the
  `36 §3` mechanism it already is — no new machinery here.

#### 1.3.1 Typed FS capability API

Programs use a typed capability API over the unchanged, authority-polymorphic
FS producers. The coarse-v1 signatures are:

```ken
readFile : (a : Auth) -> Cap a -> Bytes -> FS a (Result FileError Bytes)

writeFile : Cap FullAccess -> Bytes -> CreatePolicy -> Bytes
  -> FS FullAccess (Result FileError Unit)
```

The checked public `withResource` acquisition selects its mode with
the existing pre-source `ResourceOpenMode` family:

```ken
data ResourceOpenMode = ResourceRead | ResourceMetadata | ResourceWriteCreate CreatePolicy | ResourceWriteExisting
```

The family is scoped: callers use `ResourceOpenMode.ResourceRead` for
reading, `ResourceOpenMode.ResourceMetadata` for metadata,
`ResourceOpenMode.ResourceWriteCreate policy` for a write with the
existing `CreatePolicy` value, and `ResourceOpenMode.ResourceWriteExisting`
for a write without creation. None of these leaves is bare-reserved;
their exact checked IDs, not same-shaped local modes, drive the FS
acquisition. This does not change the `readFile` or `writeFile` types.

`ResourceOpenMode.ResourceWriteExisting` opens an existing file for writing.
It requires full authority and the write right, but not the create right.
It never creates a file and preserves its contents. A missing file gives
`NotFound`. The open does not wait: a FIFO without a reader is refused with
the host's error, as is a file for which the host would have to wait. The
host opens it with `O_NONBLOCK`, then clears that flag before returning the
handle. If clearing it fails, the open fails. A subsequent `writeNext` to
a full pipe waits for room; it does not inherit the nonblocking open.

When opening a named pipe, `ResourceRead` and `readFile` wait for a writer.
`ResourceWriteCreate` waits for a reader if opening an existing pipe;
`CreateNew` and `CreateNewPrivate` instead return `AlreadyExists`.
`ResourceMetadata` does not wait for either end. `readFile` reads the
pipe's octets through end, without seeking. On an existing pipe,
`append_file` returns `IOError.Other 29` (`ESPIPE`) and `writeFile` with
`CreatePolicy.CreateOrTruncate` returns `IOError.InvalidInput`. Neither
opens the pipe to write, so neither waits for a reader.
For an admitted transfer (§1.7.1), `readNext` waits for octets and
`writeNext` waits for room. A signal whose default action terminates the
program ends each of these waits; a claimed signal does not, as for
sleep (§1.15).

An open never makes the opened terminal the program's controlling
terminal. The Linux host sets `O_NOCTTY` on every leaf open except one
with `O_PATH` or `O_DIRECTORY`, which cannot open a terminal device.

A handle opened to read or to write can also be described with
`resourceMetadata` if the capability holds the metadata right; otherwise the
answer is `RightNotHeld`. The record describes the file that the handle holds,
also after its name has been given to another file.

`readFile` wraps `read_bytes`; `writeFile` wraps `write_file`. The wrappers do
not re-type or replace those raw producers. A read-and-write program calls
`readFile fullCap path` directly: the read wrapper accepts the authority carried
by any `Cap a`, including `NoAccess`, `ReadOnly`, and `FullAccess`. The driver checks
read sufficiency at operation time; insufficient authority returns the named
`CapabilityDenied` result before host I/O. A static lower bound on `a` would
require bounded authority quantification, which v1 does not provide; that is a
v2 option rather than an implied v1 guarantee.

The write boundary remains static: a program holding only `Cap ReadOnly` cannot
apply `writeFile`, so the attempt is ill-typed before the driver runs. The
driver's `CapabilityDenied` result remains defense in depth for writes and is
the primary authority floor for reads. User code has no public capability
constructor and no Ken-callable attenuation or revocation function. One
operation hands it a capability: the directory bracket of §1.14.3, whose
capability is never wider than the one it is given. In particular, `readFile`
and `writeFile` are bound while the raw management names `attenuate` and
`revoke` both resolve as `UnboundName`, and no `Cap` constructor is present
in the Ken environment, and no producer but that bracket. The wrappers are
ordinary checked Ken definitions and add neither a kernel rule nor a trusted
primitive.

`create_directory` creates exactly one directory, the final component of
`path`, beneath the capability's root. It does not create missing parents,
which refuse with `NotFound`, and an existing entry at `path` refuses with
`AlreadyExists`. A caller that needs a parent chain calls it once per prefix.

`CreatePolicy.CreateNew` is available to both `writeFile` and
`ResourceOpenMode.ResourceWriteCreate`. It creates a file only if no entry
already exists at the path; an existing entry gives `AlreadyExists`.

`CreatePolicy.CreateNewPrivate` is `CreatePolicy.CreateNew`, except that the
host makes the file with the mode 0600. `create_private_directory (a : Auth)
(cap : Cap a) (path : Bytes) : FS a (Result FileError Unit)` is
`create_directory`, except that the host makes the directory with the mode
0700. The mode is part of the call that makes the entry. The process's file
mode creation mask can take permissions away from it and adds none. So on a
file system that keeps modes, the entry never has a permission for its group
or for others, also where the parent directory has a default access control
list. A new directory may still inherit the set-group-ID bit. Every other
creation uses 0666 for a file and 0777 for a directory, less the mask.

Raw attenuation and revocation are trusted runner/host management actions over
non-Ken-visible grant identities (`62 §4`), not source operations. Attenuation
records child lineage; revocation closes the selected identity and its
descendants. A program observes neither action directly. It observes revocation
only when a later existing capability-consuming operation returns a
revocation result in its type-local error family:

- a path/capability operation returns
  `MkFileError <operation> <path> Revoked`, where `Revoked` is an `IOError`
  cause beside and distinct from `CapabilityDenied`;
- an ordinary FS or Net resource-token operation currently returns
  `ResourceHostIO IOError.Revoked` when its originating grant is revoked
  before admission. The successor contract, after error unification,
  projects this same denial as the nullary `ResourceError.Revoked`, distinct
  from `Closed`, `MalformedResource`, `RightNotHeld`,
  `ResourceKindMismatch`, and `ResourceHostIO _`. This successor is not a
  constructor of the currently complete twelve-case `ResourceError` family.

**Process host operations remain distinct from the successor projection.**
Later plan, child and pipe operations, including `signal_child`, return
`ResourceHostIO IOError.Revoked` when the originating Process grant is
revoked before admission (§1.11.2–§1.11.4). This retains the same
`IOError.Revoked` cause through the Process classification of §1.11.3;
it does not introduce a new semantic denial identity or permit the
signal to reach the child. The two enclosing error families remain
distinct; no shared sum is introduced. Neither current nor successor
mapping substitutes `CapabilityDenied`,
`ResourceHostIO IOError.CapabilityDenied`, `Closed`, malformed
capability or resource, stale generation, `RightNotHeld`,
`ResourceKindMismatch`, or another host-I/O cause for revocation.
For delivered resource-token and Process-host cases, `ResourceHostIO`
**with the exact `IOError.Revoked` cause** is the intentional carrier,
not a collapse of that cause.

### 1.4 Text is explicit `bytes_encode` / `bytes_decode` — no hidden charset

A `String` is obtained from `Bytes` **only** through a named, visible boundary;
there is **no** implicit charset reinterpretation anywhere in the surface
(AC4).

```
bytes_encode : String → Bytes
bytes_decode : Bytes → Result Utf8Error String
```

- **`bytes_encode` is total and UTF-8 by contract.** It serializes a `String`
  (which is **NFC-normalized UTF-8** by construction, `41 §3a`) to its UTF-8
  bytes. The **charset is named in the operation**, not hidden: a non-UTF-8
  codec (if ever added) is a **different named function** (`encode_latin1`,
  …), never an implicit reinterpretation. There is no `Bytes`-to-`String`
  coercion, no "default charset," and no path that yields text from bytes
  without `bytes_decode`.
- **`bytes_decode` is total with explicit failure.** For valid UTF-8 it returns
  `Ok s`; invalid UTF-8 returns `Err e` for an `e : Utf8Error`. It never returns
  a neutral term or silently substitutes text. AC4's negative face: the
  **only** way to a `String` is this named, fail-visible step; an implicit or
  hidden-charset path is **rejected** (does not exist).

For the primitive implementation, the late
`Data.Binary.BytesPrimitiveContracts` module names the following four and only
four new trusted postulates (the first is the concatenation view in `37 §2.6`):

```
AllAscii s :=
  AllAsciiCodes (map Char Int charToInt (string_to_list_char s))
AsciiBytes bs :=
  AllAsciiCodes (map UInt8 Int uint8_to_int (bytes_to_list bs))
IsUtf8 bs := match bytes_decode bs {
  Err _ ↦ Bottom; Ok text ↦ Equal Bytes (bytes_encode text) bs
}

bytes_concat_list_view : (a b : Bytes) →
  Equal (List UInt8) (bytes_to_list (bytes_concat a b))
    (list_append UInt8 (bytes_to_list a) (bytes_to_list b))
bytes_encode_ascii_octets : (s : String) → AllAscii s →
  Equal (List Int)
    (map UInt8 Int uint8_to_int (bytes_to_list (bytes_encode s)))
    (map Char Int charToInt (string_to_list_char s))
bytes_decode_encode : (s : String) →
  Equal (Result Utf8Error String)
    (bytes_decode (bytes_encode s)) (Ok Utf8Error String s)
ascii_bytes_utf8 : (bs : Bytes) → AsciiBytes bs → IsUtf8 bs
```

`AllAsciiCodes` is a finite checked family: 128 ASCII tags cover precisely
`0..127`, a checked equality indexes each `AsciiCode`, and list witnesses
recur structurally. The
`AllAscii` and `AsciiBytes` aliases and the `IsUtf8` predicate are transparent
checked definitions below Parsing, not additional trusted facts. In
particular the latter is definitionally the existing Parsing predicate; no
`Source` contract change or import into Parsing is needed. K3's checked
literal-character view constructs `AllAscii` for a concrete ASCII literal.
The F2 equation relates the complete encoding of any witnessed ASCII string
to its character codes; it is not a six-token table or a per-character law.
F3 supplies an actual proof term for the decode-after-encode equality, not
merely a proposition with no inhabitant. F4' states decode/re-encode identity
for ASCII byte lists only; it does not assert the false reverse round trip for
arbitrary UTF-8 bytes. For a concatenated printer output, F1 and F2 give its
ASCII byte list, F3 covers its encoded leaves, and F4' gives the `IsUtf8`
witness once its structural `AsciiBytes` witness is checked. These are
implementation contracts of opaque primitives; none reduces in the kernel.
They load only after the checked `Derived.list_append` provider, rather than
adding a premature `bytes.rs` registration. The added `trusted_base()` ledger
is exactly `bytes_concat_list_view`, `bytes_encode_ascii_octets`,
`bytes_decode_encode`, and `ascii_bytes_utf8`.

### 1.5 The serialization round-trip law

Over the `bytes_encode`/`bytes_decode` boundary, the intended
**one-directional** round-trip law has byte input explicitly conditional on
having been produced by `bytes_encode`:

```
∀ (s : String). Equal (Result Utf8Error String)
  (bytes_decode (bytes_encode s)) (Ok Utf8Error String s)
```

The pre-existing `BytesRoundTripLaw : Ω₀` is an opaque oracle-tagged
proposition, not definitionally the displayed equality and not itself an
inhabitant of it. F3 (`§1.4`) provides the explicit quantified equality
witness. It is a trusted property of the primitive implementation, not an
unassisted Ken-source proof of the decoder algorithm or a proof of the opaque
`BytesRoundTripLaw` marker. The marker's existing L8 proof target is separate;
clients requiring this equality consume F3 directly.

- **Why it holds (and the direction matters).** `bytes_encode s` is the UTF-8
  bytes of `s`; `bytes_decode` parses valid UTF-8 (which `bytes_encode` always
  produces) and **re-constructs** a `String`, NFC-normalizing at construction
  (`41 §3a`). Because `s` is **already** NFC and NFC is **idempotent**, the
  reconstructed string equals `s` — so the law holds. F3 gives a checked
  proof inhabitant for this equation relative to the trusted primitive
  contract. A successful discharge of the separate opaque
  `BytesRoundTripLaw` marker using a postulate witness tests only the
  obligation mechanism, not this semantic proof.
- **The reverse is NOT a law — pin the silence so it is not over-claimed.**
  There is no unconditional inverse for arbitrary bytes: from
  `Equal (Result Utf8Error String) (bytes_decode b) (Ok Utf8Error String s)`,
  it does **not** follow in general that `Equal Bytes (bytes_encode s) b`.
  Invalid UTF-8 has no `String`, and even valid **non-NFC** bytes normalize on
  `String` construction (`41 §3a`), so
  `bytes_encode` after a successful `bytes_decode` is not the identity on every
  `Bytes`. Conformance must assert only the conditional
  `String → Bytes → Result Utf8Error String` direction above; a general
  `Bytes → String → Bytes` inverse is a **wrong** case (it would reject
  conforming implementations). This is a verdict/law-boundary silence resolved
  **at the source** so the conformance author does not fill it the other way.
- **L6 delivers the interface + the law; the generic derivation is L8.** The
  derivable `encode`/`decode` for **arbitrary** types (the `Serialize`-class
  machinery) is the stdlib follow-on (`L8`); L6 fixes the `Bytes` substrate, the
  `String` boundary, and the round-trip **law/interface** — not the generic
  derivation. The serialization/integrity hash referenced for verified transport
  (a cryptographic/Merkle hash, BLAKE3 recommendation, `41 §3b`) is **separate**
  from in-process addressing (`§1.1`) and is selected downstream, not by L6.

### 1.6 What L6 delivers + acceptance

Team Foundation delivers, in the surface + runtime + prelude: the **`Bytes`
primitive** (`§1.1`, `14 §5` opaque constant + `41 §3a` `0x05` encoding,
immutable, `b"…"`/`0x[…]` literals); the **core ops** (`§1.2`, registered
reductions, `35 §3` partiality); the **effect-tracked I/O surface** (`§1.3`,
each op `visits` its exact row, untracked = type error via the `36 §1.4` escape
check); the explicit **`bytes_encode`/`bytes_decode`** boundary (`§1.4`, no
hidden charset); and the **round-trip law** (`§1.5`, one-directional; the
later F3 primitive contract supplies its equality witness). **No new kernel
rule** (`§1.1`); **no `foreign`** (that is L7, `§2`–`§3`).

**Acceptance (AC1–AC5).**

- **AC1 — `Bytes` primitive + immutable.** A `b"…"`/`0x[…]` literal elaborates
  to the `Bytes` primitive (structural assertion on the elaborated value/type,
  not "compiles"); **no mutating op exists**.
- **AC2 — `[FS]` tracked.** `read_bytes` (`visits [FS]`) called from a context
  lacking `FS` is a **type error** (reject); the properly-rowed call **accepts**
  — a **verdict flip**.
- **AC3 — `[Console]` tracked.** `print_line` (`visits [Console]`) — the
  **same** flip on a **distinct**, real effect (the ≥2-effect discrimination of
  `36 §1.4`). The later PX11 `Net` witness (§1.13) is distinct from this
  historical L6 `Console` acceptance pair.
- **AC4 — no hidden charset.** Producing text from `Bytes` **requires** the
  named `bytes_decode`; an implicit/hidden-charset path is **rejected** (or
  absent), and invalid input produces `Err`.
- **AC5 — round-trip law.**
  `Equal (Result Utf8Error String)
  (bytes_decode (bytes_encode s)) (Ok Utf8Error String s)` has the quantified
  F3 proof inhabitant (`§1.4`), not merely a passing sample. The pre-existing opaque
  marker's discharge test proves only that an obligation can accept a
  certificate; it does not prove the decoder from Ken source. The reverse is
  **not** asserted (`§1.5`).

**Conformance:** `../../conformance/surface/bytes-io/` — AC1–AC5 with per-case
**verdict/structural flip** and the **cross-case sweep** (the effect-tracking
cases `FS`/`Console` agree as one metatheory class). The **QA gate**: the
effect-tracking cases route a **real** I/O signature through the **actual** `36
§1.4` escape check (a real untracked call → real reject), not a synthetic flag.
(The L7 `foreign`/trust-boundary cases live separately under
`../../conformance/surface/ffi-io/`, `§5`.)

### 1.7 Positioned buffer I/O and total `writeAll` (PX8-T)

PX8 adds a bounded mutable-buffer floor without making ordinary Ken values
mutable or affine. `Buffer` is a second runtime resource kind beside
`FsHandle`; its opaque, copyable `BufferHandle` is acquired only through the
public `withBuffer` bracket. Capacity is fixed, strictly positive, and
non-growing for the handle's lifetime. The runtime invalidates escaped copies
when the bracket settles, exactly as for file resources. Allocation consumes
no ambient capability right. It is admitted against one deterministic policy:

```text
BufferLimitsV1 {
  per_buffer_max_capacity: Int,
  invocation_max_live_capacity: Int,
}
```

Both maxima are positive. The first bounds every allocation; the second bounds
the sum of live buffer capacities in one invocation. The complete policy is
bound into the checked/native plan. Reading either limit from an environment
variable, silently growing a buffer, or placing buffers in the capability table
is non-conforming.

The closed Ken resource-kind inventory becomes
`ResourceKind.FsHandle | ResourceKind.Buffer` (`§1.9` adds
`ResourceKind.Mapping`). Supplying a
live token of the wrong kind produces the distinct fail-visible identity

```text
ResourceKindMismatch {
  expected: ResourceKindV1,
  actual: ResourceKindV1,
}
```

under its own surface constructor and canonical wire discriminator. It is not
`MalformedResource`: the token is valid and live, but belongs to the other
kind. A buffer passed to an Fs-handle-only operation reports
`{ expected: FsHandle, actual: Buffer }`; those fields are frozen
`ResourceKindV1` wire tags, not bare Ken constructor spellings. Ken source
uses `ResourceKind.FsHandle` and `ResourceKind.Buffer`. A file handle passed
to a buffer-only operation reports the reversed payload. Valid same-kind
controls succeed. These two rejecting directions and the two accepting
controls are one non-degenerate conformance unit.

#### 1.7.1 Buffer views and single transfers

There is no mutable buffer cursor. The runtime tracks one initialized
live window per buffer, while Ken observes only:

- the opaque `BufferHandle`;
- an immutable `BufferWindow` request descriptor;
- a constructor-private immutable `BufferSpan` for the exact current live
  subrange; and
- scalar projections, including span length.

The checked handle binds capacity to the exact acquisition, not to a caller's
request:

```ken
data BufferHandle = PrivateBufferHandle (Resource ResourceKind.Buffer) Int
```

`withBuffer capacity` is the sole producer of `BufferHandle`. It constructs the
handle only after successfully allocating a buffer of that capacity, then
passes the handle to the bracket body. `PrivateBufferHandle` and both field
projections are absent from the public name map. Checked user code can
therefore neither forge a resource/capacity pairing, replace the stored
capacity, project the raw `Resource ResourceKind.Buffer`, nor construct a
handle outside `withBuffer`. The handle may be copied as an ordinary checked
value, but every copy denotes that same acquisition and becomes invalid when
the bracket settles.

The checked API has these argument and result shapes:

```ken
proc withBuffer (a : Auth) (e : Type) (r : Type) (capacity : Int)
  (body : BufferHandle -> HostIO a (ResourceBodyResult e r))
  : HostIO a (Result ResourceError (ResourceBracketResult e r)) visits [FS]

proc readAt (a : Auth) (file : Resource ResourceKind.FsHandle) (fileOffset : Int)
  (buffer : BufferHandle) (window : BufferWindow)
  : HostIO a (Result ResourceError ReadProgress) visits [FS]

proc writeAt (a : Auth) (file : Resource ResourceKind.FsHandle) (fileOffset : Int)
  (buffer : BufferHandle) (span : BufferSpan)
  : HostIO a (Result ResourceError WriteProgress) visits [FS]

proc readNext (a : Auth) (file : Resource ResourceKind.FsHandle)
  (buffer : BufferHandle) (window : BufferWindow)
  : HostIO a (Result ResourceError ReadProgress) visits [FS]

proc writeNext (a : Auth) (file : Resource ResourceKind.FsHandle)
  (buffer : BufferHandle) (span : BufferSpan)
  : HostIO a (Result ResourceError WriteProgress) visits [FS]

proc setLength (a : Auth) (file : Resource ResourceKind.FsHandle) (length : Int)
  : HostIO a (Result ResourceError Unit) visits [FS]

proc sync (a : Auth) (file : Resource ResourceKind.FsHandle)
  : HostIO a (Result ResourceError Unit) visits [FS]

proc spanBytes (a : Auth) (buffer : BufferHandle) (span : BufferSpan)
  : HostIO a (Result ResourceError Bytes) visits [FS]

proc freeze (a : Auth) (buffer : BufferHandle) (span : BufferSpan)
  : HostIO a (Result ResourceError Bytes) visits [FS]

proc thaw (a : Auth) (buffer : BufferHandle) (start : Int) (bytes : Bytes)
  : HostIO a (Result ResourceError BufferSpan) visits [FS]

proc writeAll (a : Auth) (file : Resource ResourceKind.FsHandle) (fileOffset : Int)
  (buffer : BufferHandle) (span : BufferSpan)
  : HostIO a (Result ResourceError Unit) visits [FS]
```

`BufferWindow = MkBufferWindow Int Int` remains the public raw request
descriptor: its fields are caller-chosen and carry no authority. The capacity
used to admit that request is always the constructor-private capacity stored in
the supplied `BufferHandle`, never a caller-supplied capacity or a value derived
from `BufferWindow`.

No pointer, borrowed slice, file descriptor, mutable reference, or backing
region crosses the boundary. `spanBytes` (also called `freeze`) validates a
current span and may copy that bounded span to immutable `Bytes`; it cannot
expose the backing region. A `BufferSpan` carries a constructor-private
structural `Nat` attempt budget equal to its byte length. User code can neither
forge the budget nor choose a different one.

Every `BufferSpan` has an exact buffer-acquisition binding. A successful
`readAt`, `readNext`, or `thaw` binds the span it mints to the buffer
acquisition used by that call. An acquisition is one resource lifetime:
closing a buffer and later acquiring another starts a different acquisition,
regardless of internal storage reuse. User code can neither forge nor
project the binding. A remainder span derived by checked library code
preserves the original binding.

`spanBytes`/`freeze`, `writeAt`, and `writeNext` accept a span only with the
exact buffer acquisition to which it is bound. A different acquisition
returns `InvalidBounds`, even when capacity, start, length, and live-window
shape all match. Existing host-width admission retains precedence for
`writeAt`, so a foreign-span `writeAt` whose file offset is rejected there
still returns `InvalidOffset`. Span validity is decided before copying or
exposing bytes and before any backend write. Acquisition mismatch and numeric
live-window invalidity deliberately share `InvalidBounds`: both mean that the
span is not valid for the supplied buffer, and no relative ordering between
those two same-identity failures is public. If the acquisition matches, the
existing resource errors retain their identities; in particular, using the
span with that exact acquisition after it closes returns `Closed`.

The two explicitly positioned transfers and the two transfers in order
are homed in `Capability.System.IO`:

```text
readAt file fileOffset bufferHandle window
writeAt file fileOffset bufferHandle span
readNext file bufferHandle window
writeNext file bufferHandle span
```

For a positive admitted request, each wrapper projects the exact
`Resource ResourceKind.Buffer` from `bufferHandle` and invokes exactly one
constructor-private host operation. `spanBytes`/`freeze`, `writeAll`, and
bracket settlement use that same private projection; settlement releases the
exact acquisition stored in the handle. These existing operations keep their
host resource tokens and wire layouts. The host repeats its existing
resource-kind, liveness, rights, and range validation as defense in depth; the
checked handle does not replace those checks.

`fileOffset` is nonnegative, and target offset-plus-length arithmetic is checked
for overflow before host I/O. The host-width limit for `readAt` and `writeAt`
`fileOffset`, for `fileOffset` plus the effective transfer length, and for a
`setLength` length is the host's largest representable file offset: `2^63 − 1`
on the Linux reference host, whose `off_t` is signed 64-bit. A value above
this limit returns `InvalidOffset` at its existing check: before dispatch for
the file offset or `setLength` length, and before backend I/O for the sum.
A value at or below the limit passes the width check but does not guarantee
success; an I/O refusal by the backend (for example `EFBIG`) is reported as
`ResourceHostIO`. `readAt` and `writeAt` use only their explicit offset;
neither uses nor moves the opening's position. There is no seek primitive
or vectored I/O in this API.

A new opening has its own position, initially zero. `readNext` and
`writeNext` transfer at that position and advance it by the number of
octets transferred. Refusal and `ReadEof` leave it unchanged. A second
opening of the same object has an independent position. A standard stream
held with `withStandardStream` is not a new opening: its position is
shared (§1.18). `setLength` neither uses nor moves the position.

`readNext` requires `READ` and admits its window as `readAt` does.
`writeNext` requires `WRITE` and admits its span as `writeAt` does. Neither
has a file-offset check. The read retains the buffer-tail cap and the
checked zero-effective result; the write retains the exact span-acquisition
check. Both apply to regular files as well as to pipes and terminals. For
a positive admitted request the host makes one read or write in order,
with the progress partition of §1.7.2. On a positive read, `ReadEof` says
this read found the end; a terminal can supply more octets later. A
positive otherwise valid `readAt` or `writeAt` on a pipe still returns
`ResourceHostIO (IOError.Other 29)` on Linux (`ESPIPE`) and transfers no
octets.

The host operations are `FsReadNext` (`0x031E`) and `FsWriteNext` (`0x031F`),
both labeled `FS`. They use `ResourceStreamReadRequestV1` and
`ResourceStreamWriteRequestV1`, respectively, with an `FsHandle` in the
stream field and no file offset. The existing Process operations
`ResourceStreamRead` (`0x0408`) and `ResourceStreamWrite` (`0x0409`) keep
their codes, layouts and kinds. In the export check, each new operation
uses both an `FsHandle` acquisition and a buffer acquisition, as
`FsReadAt` and `FsWriteAt` do.

`setLength` and `sync` are explicit imports from `Capability.System.IO`.
Both operate on a live `ResourceWriteCreate` handle (any creation policy)
or a live `ResourceWriteExisting` handle, require `WRITE`, and report host
I/O failures as `ResourceHostIO` in `ResourceError`. Other handle modes are
refused with `RightNotHeld` before backend access. `setLength` rejects a
negative or host-width-unrepresentable length with `InvalidOffset` before
dispatch. It sets the extent to `length`, preserving the retained prefix and
zero-filling any extension.

sync asks the host to flush the file's data and metadata (fsync(2)) and
returns the host's outcome. Durability after machine failure is the kernel
and filesystem's contract and is not tested by Ken.

Every FsHandle descriptor is created with close-on-exec, and no Ken operation
clears that flag. Only `FsOpenStandardStream` (§1.18) duplicates a descriptor:
it makes a new FsHandle from one of the program's own standard streams.
Inheritance into a child is decided only by the spawn plan (§1.11), which
starts the child with exactly {0, 1, 2}; the plan's closefrom step and the
per-descriptor flag are independent, as for sockets (§1.13).
The host ABI has no descriptor-inheritance query, inheritance setter or
operation that duplicates any other descriptor.

Derived `readAt` admits a raw `BufferWindow` in this exact order:

1. Validate that `fileOffset` is nonnegative and representable at the host
   width. Failure returns `InvalidOffset` before inspecting the window, so this
   identity has precedence over a simultaneous window fault or closed-endpoint
   request.
2. Project the acquisition capacity from `BufferHandle`. Reject a negative
   `start`, a negative `length`, or `start > capacity` as `InvalidBounds`.
3. Compute `effective = min(length, capacity - start)`. This subtraction is
   nonnegative because step 2 has established `start ≤ capacity`.
4. If and only if `effective = 0`, return `ReadProgress.ReadEof` from
   checked code without emitting a private read operation or visiting
   the host. Thus
   `start = capacity` is an admitted closed endpoint: at capacity `8`, the raw
   request `(start = 8, length = 4)` returns `ReadProgress.ReadEof`
   without a host visit, while `start = 9` returns `InvalidBounds`.
5. Otherwise invoke the positive-length private read operation with the exact
   resource stored in the handle and the range `(start, effective)`.
   Offset-plus-effective overflow returns `InvalidOffset` before host I/O.

Consequently a start in the closed range `0 ≤ start ≤ capacity` with a length
beyond the available tail is capped to that tail, producing ordinary short
progress when the effective range is positive. A zero raw length and an
in-range closed endpoint are the two ways to derive a zero-effective
`ReadProgress.ReadEof`; neither may invoke a positive-length
primitive. A caller-supplied capacity is never consulted.

A mutating read invalidates the prior live window before the host operation.
Positive success installs exactly the bytes actually read. EOF or error leaves
the live window empty, so a short read cannot make stale bytes current.

`thaw`, in `Capability.System.Buffer` next to `freeze`, copies immutable
`Bytes` into an existing buffer and returns a span over that copy. Let
`length` be the number of input bytes. Before any host call, checked code
requires `start ≥ 0`, `length ≥ 1`, and `start + length ≤ capacity`, using
the capacity stored in the handle. A failed check returns `InvalidBounds`;
no range is clamped, and equality at the upper bound is admitted. An
admitted use of a handle after its bracket has settled returns `Closed`.

On success, the copy replaces the buffer's single live window with exactly
`[start, start + length)`. The answer is a span bound to that
acquisition, starting at `start`, with byte length and structural `Nat`
attempt budget both equal to `length`. As for `readAt`, the span comes with
the host's answer and only after host success. Its start and length are those
of the admitted request; no caller and no field of the host's reply
supplies them. A prior span outside the new live window
returns `InvalidBounds` when used with that buffer. Refusal changes neither
the bytes nor the live window and mints no span. This operation exposes no
backing region.

The resource/buffer host-op inventory appends `BufferThaw` (`0x040A`). The
request carries the start and bytes with the buffer in the `Target` role.
The host rechecks range admission before copying and returns `Unit` on
success; each execution lane makes the span from the admitted request. No
theorem about the span's length follows from the text of `thaw`. No
existing operation code or wire layout changes. `BufferThaw` is `NativeTested`:
it executes on the checked interpreter and on the native lane. The native
request carries the buffer resource in the `Target` role, the start, and the
bytes as a borrowed slice that the host copies before returning. A natively
built program copies the same range, refuses the same inadmissible ranges
before any host call, and reports the same `Closed` and `InvalidBounds`
outcomes as the checked interpreter. The previous represented-unavailable
refusal no longer applies.

#### 1.7.2 The exact progress partition

Progress is represented by operation-specific closed sums:

```text
data ReadProgress
  = ReadSome BufferSpan TransferCount
  | ReadEof

data WriteProgress
  = Wrote TransferCount
```

These are two complete, scoped checked families: source matches
`ReadProgress.ReadSome`, `ReadProgress.ReadEof` and
`WriteProgress.Wrote` at their exact constructor identities. Bare
`ReadSome`, `ReadEof` and `Wrote` are not reserved by these families;
constructor declarations in the family above retain their original
checked IDs.

`TransferCount` is constructor-private, strictly positive, and bounded by the
effective request: the post-validation length after any in-range tail cap. For
`readAt` and `readNext`, this is the post-cap window length; for `writeAt` and
`writeNext`, it is the remaining input-span length. For a count `n`,
`0 < n ≤ effective request` and its remaining request budget is
`effective request - n`; the raw caller-requested
length is not a progress bound after capping. Thus a tail-capped `readAt` with
raw request 8, effective request 4, and count and span length 4 has remaining
request budget 0 and total request budget `count + remaining = 4`. It has an
`Int` projection. `ReadProgress.ReadSome`'s `BufferSpan` and count are
minted together, and the span length equals the count by construction.
`Complete` and `Partial` are derived comparisons between the count and effective
request; they are not runtime constructors or statuses. The checked view of a
count carries its positivity and upper-bound witnesses; user code cannot detach
those witnesses from the value or construct a count that violates them. The
downstream proof therefore eliminates the checked result structure rather than
postulating a fact about an arbitrary `Int`.

For a positive effective request, the partition is exact:

| Host observation | Result |
|---|---|
| read returns zero | `ReadProgress.ReadEof` |
| read returns `0 < n ≤ effective request` | `ReadProgress.ReadSome span n`, including a short read |
| write returns `0 < n ≤ effective request` | `WriteProgress.Wrote n`, including a short write |
| write returns zero | error `NoProgress`, never `WriteProgress.Wrote` |

`NoProgress` is the surface identity for the write-zero condition (also called
`WriteZero` at a host boundary); it is not a successful progress value.

The following are errors, never progress: `Revoked`, `Closed`,
`MalformedResource`, `ResourceKindMismatch`, `RightNotHeld`, invalid
offset/window/bounds, buffer-limit or allocation failure,
unsupported/nonblocking posture, and host I/O failure. `Revoked` means an
otherwise well-formed, live, sufficiently-righted operation lost at `62 §4.2`'s
admission boundary; it is not an alias for a neighbouring error. `Interrupted`
is a named error unless a separately specified and tested backend retry policy
consumes it internally. `WouldBlock` is not a progress status or an error:
it is the `Nonblocking.WouldBlock` outcome of §1.13.4's nonblocking
operations, and the blocking operations never return it. PX9 may refine
error payloads but must not change this progress partition or collapse the
`Revoked` identity.

The private positive-transfer contracts re-exposed by the checked wrappers
include these propositions (`remaining` and `effective_request` denote the
`Int` budgets fixed above):

- **write positivity/bounds:** successful `writeAt` or `writeNext` on
  positive remaining bytes yields `WriteProgress.Wrote n` with
  `And (IsTrue (leq_int 1 n)) (IsTrue (leq_int n remaining))`;
- **read positivity/bounds:** successful `readAt` or `readNext` on a positive
  effective request yields either `ReadProgress.ReadEof` or
  `ReadProgress.ReadSome span n` with
  `And (IsTrue (leq_int 1 n)) (IsTrue (leq_int n effective_request))`
  and `Equal Int (length span) n`;
- **position and bounds:** `readAt` and `writeAt` use the explicit nonnegative
  file offset and an overflow-checked effective range; `readNext` and
  `writeNext` use the opening's position and the admitted buffer range; and
- **tail capping:** a request that starts in range but extends beyond the buffer
  tail uses the capped effective range for every progress bound and remaining
  request budget, while an out-of-range start fails.

The positivity propositions are reasonable-from contracts of the opaque
runtime operation. They are fixed, audited primitive guarantees rather than a
fresh `Axiom` at each caller. In particular, the `writeAll` proof below consumes
write positivity; it does not assume progress from a runtime hope.

#### 1.7.3 Derived `writeAll` and its theorem

`writeAll` is transparent checked Ken code, not a host primitive. It takes a
positioned file handle, `BufferHandle`, and `BufferSpan`, derives structural
`Nat` fuel from the span's constructor-private attempt budget, and calls
`writeAt` until the span is empty or the first transfer error occurs. The fuel
is never caller-supplied.

Let `B` be the initial span's bytes, `L` its byte length, and
`n₁, …, nₖ` the counts returned by successful primitive calls in source order.
Let `N = n₁ + … + nₖ`. The required theorem is the conjunction of:

1. **termination:** `writeAll` performs at most `L` primitive calls and always
   returns;
2. **exact-prefix invariant:** after every successful-call prefix,
   `And (IsTrue (leq_int 0 N)) (IsTrue (leq_int N L))` holds, the file offset
   and span start have both advanced by `N`, the remaining length is `L - N`,
   and the bytes written are exactly `B[0..N)`;
3. **success completeness:** `writeAll` returns success only when
   `Equal Int N L`, so
   the entire input span has been written;
4. **first-error preservation:** if the next primitive call returns transfer
   error `e`, including `NoProgress`, `writeAll` returns that same first `e`
   after exactly the prefix `B[0..N)` and makes no claim about bytes after that
   prefix; and
5. **all-success corollary:** if every primitive call succeeds, `writeAll`
   returns success and writes all of `B`.

The executable helper matches the structural budget. Empty input succeeds
without a host call. In the `Suc fuel` branch it performs one positive-length
`writeAt`; `WriteProgress.Wrote n` advances offset and span by `n`,
decreases remaining bytes strictly, and recurses with `fuel`; an error
returns unchanged. Since every successful count is positive and at
most the remaining length, no more than the original byte length
successful steps are possible. Fuel exhaustion with bytes
remaining is excluded by the positivity lemma and is not a user-visible error.

PX8-F must supply real kernel-checked terms that consume the checked
positivity/bounds witnesses and prove strict decrease, fuel sufficiency,
success-implies-full-transfer, and error-prefix preservation. None may be an
`Axiom` or a postulated `writeAll` theorem. Ward owns the resource-lifetime
property of `71 §2.3`; it is not the termination proof.

The conformance route has four independently reaching observations:

1. all full writes return success with the whole span written;
2. at least one positive short write still reaches success with exact prefix
   accounting;
3. a write-zero reaches and returns `NoProgress`; and
4. a mid-stream transfer error returns that exact error after the exact written
   prefix.

Each seed must prove that its named branch was reached. A suite-green result or
an output shared by a different branch is not evidence for this contract.

### 1.8 Error classification: honest retry and the single `Revoked` identity (PX9)

The cross-domain error surface (`System.Error`,
`../../docs/program/10-linux-abi-completion.md §4`, PX9) carries two
**normative** classification properties. Each is stated as a relation a
conformance seed can discriminate, and PX9's kernel-checked laws (the foundation
deliverable) are their executable witness — not prose. Two relations name the
model: `error_transience` classifies an error identity as `Transient` or
`Permanent`; `retry_guidance` maps a transience and an operation's idempotence
to a retry verdict.

**(1) Transience does not imply retry-safety.** Transience is a property of the
**error identity**; idempotence is a property of the **operation**. They are
orthogonal, and a `RetryAdvised` verdict is obtainable **only** from the pair
`(Transient, Idempotent)`. In particular `retry_guidance Transient
NonIdempotent = RetryUnsafeNonIdempotent`, never `RetryAdvised`. The
load-bearing form is negative: **there is no spec-blessed
`retryable : error → Bool`.** A retry verdict that reads only the error and does
not consume the operation's idempotence is non-conformant — "the error is
transient" is not, by itself, permission to retry. The honest corollary, and
the reason the negative form matters: `error_transience Revoked = Permanent` —
a revoked authority is gone, so retry cannot help, and `Revoked` is never
`Transient`.

**(2) `Revoked` is a single identity.** The path-level
`IOError.Revoked` (§1.3.1) and the delivered resource-token and
Process-host `ResourceHostIO IOError.Revoked` (§1.3.1, §1.11) carry
**one** semantic denial: an otherwise well-formed, live,
sufficiently-righted operation that lost at the `../60-security/62 §4.2`
admission boundary. The host-boundary revoked of the progress/error
partition (§1.7.2) retains that cause. The successor
`ResourceError.Revoked` is a type-local projection of the same identity,
not a third current checked constructor or a different denial. A conforming
error surface exposes exactly **one** `Revoked` identity, classified
`Permanent`. The `ABI-REVOKE` unification preserves it rather than
collapsing it into `CapabilityDenied`, `Closed`, or an unrelated host-I/O
cause, which §1.7.2 already forbids. The Process-host projection stays
`ResourceHostIO IOError.Revoked` even when the ordinary resource-token
projection changes; it is not such a collapse.

These are behavioral contracts on the error surface, introducing no kernel
feature: PX9's type and laws are re-checked Ken (the foundation deliverable),
and this section is the normative source those laws witness. The conformance
seed (`../../conformance/surface/ffi-io/`) discriminates each property against
its non-conformant counterpart — a `retryable`-from-transience-alone
implementation, and a `Revoked = Transient` or triplicated-`Revoked` surface.

(3) `Unsupported` is host inability, probed once. `IOError.Unsupported`
means that this host cannot provide a facility the operation requires; it
is not an authority denial, an object-state error or an input error, and
`error_transience IOError.Unsupported = Permanent`. For each facility
below, the host decides availability at most once per process, on the
first operation that needs it, by a probe that performs none of the
operation's effects. While the probe has found its facility absent, each
listed operation returns `IOError.Unsupported` in its existing error
form before using the facility, with no fallback, whatever errno the
kernel or a policy such as seccomp gave the probe; a policy's `EPERM` at
the probe gives `Unsupported`, not `Other 1`. If a probe fails without
establishing absence, the current operation stops at that facility check and
reports the probe's error through the operation's existing error mapping. No
availability verdict is cached, and the next operation that needs the
facility probes again. An operation whose facility is present behaves as if
no probe existed.

| Facility | Needed by |
|---|---|
| process descriptors (`pidfd_open`, `pidfd_send_signal`, `waitid(P_PIDFD)`) | `ProcessSpawn` |
| `statx` | `FsMetadata`, `FsHandleMetadata`; `FsReadDirectoryBatch` only for an entry whose type the read did not report |
| `/proc/self/fd`, describing this process | `FsChangeMode`, `FsSetTimes`; recursive `FsRemoveDirectory`; `NetListen`, `NetConnect`, `NetDatagramBind` and `NetDatagramSendTo` on a Unix address |
| close-on-exec stream sockets, one facility per address family | `NetListen` and `NetConnect` on an address of that family |
| `accept4` | `NetAccept` |
| close-on-exec datagram sockets, one facility per address family | `NetDatagramBind` on an address of that family |

Descriptor closure in a spawned child is performed by the C library's
spawn machinery, whose mechanism Ken does not observe, so it is not
probed. A policy that denies a host call outside this table reaches that
operation's ordinary error mapping.

(4) `EPERM` and `EACCES` are different causes. For every host operation, a
failure with errno `EACCES` is `IOError.PermissionDenied`, and one with errno
`EPERM` is `IOError.Other 1`. A refusal that Ken makes itself, with no errno,
keeps its named cause. Item (3) decides a facility probe first.

### 1.9 Memory mappings as opaque runtime-owned regions and bounded views (ABI-S6)

A **mapping** — anonymous or file-backed — is a third runtime resource kind
beside `FsHandle` and `Buffer`, exposed to Ken **only** as an opaque
runtime-owned region and bounded byte views. The opacity is **absolute**: no raw
address, host pointer, or page reference ever reaches a Ken value or the resource
token. Every access is a **bounded-view copy** — bytes out of, or caller bytes
into, a bounds-checked window — never a mutable pointer into the region. Access
is **window-direct**: a mapping exposes no separate view token. `Buffer`'s
`BufferSpan` (`§1.7.1`) earns its keep only because `readAt` **caps** — the
actually transferred subrange can be smaller than the request
(`ReadProgress.ReadSome BufferSpan _`, `§1.7.2`) — so a minted token
must carry what was actually read.
A mapping does **not** cap: it bounds-checks each window against a fixed extent
and rejects an out-of-range one (below), so a live window's subrange **is** the
window and no span carries an invariant the window does not. This is the
mapping/lifetime/bounded-access substrate L2-8 MMIO later builds on, and it is
what keeps raw pointers out of application Ken
(`../../docs/program/10-linux-abi-completion.md §4`, §6).

At this ABI-S6 stage, the closed Ken resource-kind inventory is
`ResourceKind.FsHandle | ResourceKind.Buffer | ResourceKind.Mapping`;
§1.11 extends that inventory with four child-process kinds. A
wrong-kind live token reports `ResourceKindMismatch` (`§1.7`) with the `Mapping`
wire tag (Ken's `ResourceKind.Mapping` constructor) in the offending
position, under the same non-degenerate accept/reject discipline (a mapping
token to a buffer- or file-only operation, and the reverse, reject;
same-kind controls succeed).

**Acquisition and lifetime.** An opaque, constructor-private `MappingHandle` is
acquired **only** through the public `withMapping` bracket — its sole producer —
mirroring `withBuffer` (`§1.7.1`) and the `FsHandle` real-syscall-backed
acquire/release pattern (`§1.3.1`):

```ken
data MappingHandle = PrivateMappingHandle (Resource ResourceKind.Mapping) MappingExtent
```

`PrivateMappingHandle` and its field projections are absent from the public name
map: checked user code can neither forge a resource/extent pairing, project the
raw `Resource ResourceKind.Mapping`, nor construct a handle outside
`withMapping`. The handle may be copied as an ordinary checked value, but every
copy denotes the same acquisition and becomes invalid when the bracket
settles — the runtime invalidates escaped copies exactly as for file and buffer
resources. Lifetime is
bracket-scoped; a use after settle, or after revocation at the
`../60-security/62 §4.2` admission boundary, yields the single `Revoked`
identity, classified `Permanent` (`§1.8`): a revoked mapping is gone, and retry
cannot restore it.

**Source, offset, protection, and views.** `withMapping` takes the mapping
source — anonymous with a length, or a file `Resource ResourceKind.FsHandle`
with a length (the mapping starts at file offset 0) — and a requested
protection (`MappingProt.ReadOnly` or `MappingProt.ReadWrite`). Ken
observes only the opaque `MappingHandle`, an immutable `MappingWindow`
(offset, length) naming a read subrange, and the scalar extent. A read view
(`mapBytes`) copies a window's bytes out; a write view (`mapWrite offset bytes`)
copies the caller's `bytes` into the subrange `[offset, offset + len bytes)`. The
two are **asymmetric by design**: a read's extent is the requested length, so the
read window carries it; a write's extent is its **payload**, so `mapWrite` takes
only an `offset` and derives the range from `len bytes` — there is no
independent, separately-checked write-window length. Such a length would be
redundant (the payload already fixes the extent) and, under MAP_PRIVATE COW
(below), a write range wider than its payload is incoherent — nothing would fill
the excess. Both a read window and a
write range are bounds-checked against the fixed extent; an out-of-range one is a
fail-visible `ResourceError`, **never clamped** and never an unchecked access.
Liveness is re-checked at **each** access: a `mapBytes`/`mapWrite` on a mapping
used after the bracket
settles, or after revocation at the `../60-security/62 §4.2` admission boundary,
yields the single `Revoked` identity, `Permanent` (`§1.8`). Because the check
lives at the access op, there is no separate view token to invalidate and no
mint-then-consume gap. The public checked API has these shapes:

```ken
proc withMapping (a : Auth) (e : Type) (r : Type)
  (source : MappingSource) (prot : MappingProt)
  (body : MappingHandle -> HostIO a (ResourceBodyResult e r))
  : HostIO a (Result ResourceError (ResourceBracketResult e r)) visits [FS]

proc mapBytes (a : Auth) (mapping : MappingHandle) (window : MappingWindow)
  : HostIO a (Result ResourceError Bytes) visits [FS]

proc mapWrite (a : Auth) (mapping : MappingHandle) (offset : Int) (bytes : Bytes)
  : HostIO a (Result ResourceError Unit) visits [FS]
```

where the read window `MappingWindow = MkMappingWindow Int Int` (offset, length),
`MappingSource = Anonymous Int | FileBacked (Resource ResourceKind.FsHandle) Int`
(each a length; a `FileBacked` mapping starts at file offset 0), and
`MappingProt = ReadOnly | ReadWrite`. These are checked, scoped cases:
source selects only `MappingProt.ReadOnly` or `MappingProt.ReadWrite`.
The bare `ReadOnly` is a level of `Auth` (`33 §3.2.1`), another
constructor of another type, and no protection. The bare `ReadWrite` is
not a name of the floor. A `MappingProt.ReadOnly` mapping
refuses `mapWrite` with a fail-visible `ResourceError`.

**Mapping package home (Increment 2b).** `Capability.System.Mapping`
is the explicit-import home for exactly eight checked pre-source names:
`MappingHandle`, `MappingWindow`, `MkMappingWindow`, `MappingSource`,
`Anonymous`, `FileBacked`, `mapBytes` and `mapWrite`. The
`MappingWindow` and `MappingSource` exports include their complete
public constructor families; importing the abstract `MappingHandle`
type does **not** reveal `PrivateMappingHandle` or its fields. The
separate bracket operation `withMapping` remains homed at
`Capability.System.Resource`, and `MappingProt` remains a scoped
floor family (§30 §4). These homes reuse the checked identities
rather than making new types or widening the floor. Strict isolated
source imports the home to name its exports; the package does not
switch any CLI resolution route.

**The surface is 1:1 with the frozen wire — no validate-and-discard parameter.**
Every checked parameter of the mapping surface passes through to a frozen-wire
field; none is checked and then dropped. Census: `Anonymous`'s length and a
mapping's protection are the allocate op's fields; a `FileBacked` mapping's
resource and length are the file-acquire op's fields; the read window's offset
and length are the read op's fields; `mapWrite`'s offset and bytes are the write
op's fields. The file-acquire wire is **offset-less** (it maps from file offset
0), so `FileBacked` carries a length and **no offset**: a mapping at a non-zero
file offset is not expressible, and is deliberately not a checked-then-discarded
surface field — were one ever needed it is a wire extension, not a surface
parameter. This is why each op is a **single unconditional wire visit** that
returns its response directly, with **no in-body response transform**: a checked
parameter the wire drops would force exactly such a transform, which the native
lowering cannot carry. (The three ABI-S6 surface corrections — the read
view-token, the write-window length, and this file offset — are one defect, a
validate-and-discard parameter absent from the frozen wire, closed by this rule
rather than per symptom.)

**MAP_PRIVATE isolation — file mappings are copy-on-write.** A file-backed
mapping is **private**: writes through a write view are **process-local and never
reach the backing file**. This preserves the D4 denotation (it is not a new
choice here). Shared mappings whose writes are visible to the file or to other
processes (`MAP_SHARED`) are **out of scope**, and a conforming surface exposes
no such mode. The observable consequence a conformance seed can pin: a program
that `mapWrite`s through a file mapping and then reads the same file through the
ordinary `§1.3`/`§1.7` API observes the **original** file bytes, not its private
writes.

**Page-accounting — normative and host-independent.** The `Mapping` resource kind
is charged in a **fixed canonical granule of 4096 bytes (4 KiB)**: a mapping of
`n` bytes charges `ceil(n / 4096) * 4096` against the mapping accounting, and a
zero-length mapping is not admitted. This granule is **spec-normative and
host-independent** — it is **never** read from `sysconf(_SC_PAGESIZE)` or any
host page size, and the native and interpreted paths charge the **identical**
canonical value, so a program's mapping accounting is deterministic and portable
and a conformance seed can pin it exactly (a 1-byte mapping charges 4096; a
4097-byte mapping charges 8192). It is normative precisely because its purpose is
cross-host conformance determinism, which is unachievable if the granule tracks
the host; 4 KiB is chosen as the conventional minimum page size and the familiar
canonical value. It is a pure **accounting** quantity: the runtime still maps
with the host's real page size, but that host size is invisible to Ken. `Buffer`
accounting stays **byte-granular** (`§1.7`) — page-rounding is specific to the
`Mapping` kind.

A conformance seed (`../../conformance/surface/ffi-io/seed-mapping.md`)
discriminates the load-bearing properties against their non-conforming
counterparts: the copy-on-write isolation against a `MAP_SHARED`/write-through
surface, the 4 KiB page-rounding against a host-page-derived or byte-granular
rule, and the opacity/bounds discipline against an address-exposing or unchecked
view.

### 1.10 Terminal and signal disposition at the executable edge (ABI-S5)

The existing `proc is_terminal (stream : ConsoleStream) : IO Bool visits [Console]`
returns `True` exactly when that stream's descriptor is a terminal, and `False`
otherwise. It is total: its result is `Bool`, not `Result IOError Bool`. This
states the already-shipped Console operation, not a new operation or a new
capability.

At process startup, both lanes leave open standard streams as they are and
replace each closed descriptor among 0, 1 and 2 with `/dev/null` opened for
reading and writing. This happens before obtaining the working directory or
opening any capability root. If native startup cannot make the replacement,
it exits with status 1 before running the Ken program. A positive
`ConsoleOp.Read` on standard input replaced this way answers `Eof`.

The signal posture depends on the executable path. In `ken run`, the CLI parent
re-executes a worker child, and the Ken program runs in the worker. Rust's
startup ignores SIGPIPE before `main` in both parent and worker. Rust's
stack-overflow guard catches SIGSEGV and SIGBUS in both; the worker chains a
fault recorder over those actions. In the C-started native artifact, Ken's
entry posture ignores SIGPIPE, but does not catch SIGSEGV or SIGBUS. An internal
caught signal 33 in the threaded worker is glibc's reservation, not a
Ken-established disposition or public signal contract. The fatal re-raise
paths terminate the process; they leave no live edge state for a child.

Ignoring SIGPIPE allows a write to a stdout pipe whose reader has gone to
reach the existing `IOError.BrokenPipe` result path, rather than terminating
the program by SIGPIPE. C startup leaves the inherited signal mask unchanged.
A native program may add blocks while a signal claim is live; release
removes only the blocks that claim added (§1.16.7; [claim owner]). The
claim keeps the inherited dispositions for the five claimable signals.
The [native posture test] covers execution without a claim; the
[signal-claim tests] check child masks and disposition after release.
The CLI parent's termination re-raise still resets the disposition
as specified below.

**Worker masks.** Let `M0` be the inherited mask and `FIVE` the set of
claimable signals. Before spawning any threads, the worker saves `M0`
and blocks `FIVE` on its main thread. The lifeline thread inherits that
mask. The `ken-elaboration` thread, which runs the program, restores
`M0` before running it and adds blocks only while a claim is live.
The worker's main and lifeline threads block `FIVE` for their whole
lives. Transient threads created by the program thread and joined
within one host operation inherit its mask, including any live claims.
A runtime thread that can outlive a host operation must be created
from a thread that blocks `FIVE`.

**Parent forwarding.** The single-threaded CLI parent starts the
worker before adding any signal blocks, so the worker inherits `M0`.
The parent then blocks `F = FIVE` minus `M0` and waits without polling
for either a signal in `F` on its signalfd or the worker's exit. It
forwards each signal it reads to the unreaped worker as a
process-directed signal. The worker's pid cannot be reused before it
is reaped; `ESRCH` after worker exit is ignored. The parent leaves `F`
blocked on normal exit. If it re-raises the worker's terminating
signal, it sets that signal to `SIG_DFL`, unblocks it if it belongs to
`F`, then raises it. The parent-death lifeline remains independent of
forwarding; in particular, forwarding cannot replace it for SIGKILL.
Claim releases synchronize with forwarding as described under Release fence.

Signals blocked by the launcher are not forwarded and stay pending
in the parent. The parent forwards a signal in `F` even if its
inherited disposition is `SIG_IGN`: a blocked signal can still be
read from the descriptor. Without a claim, an unblocked signal in
`FIVE` reaches the worker's program thread by its inherited disposition;
an inherited ignore is still an ignore.

**Release fence.** In `ken run`, settling a claim in the worker synchronizes
with the parent's forwarding. Before draining the claim's descriptor, the
worker sends the parent the claim's signal set and waits for its
acknowledgement. The parent first forwards every signal it has pending, then
discards the claim's signals it reads, forwarding all others. After closing
the descriptor and before unblocking the added set, the worker sends the
parent a completion and waits again. The parent discards the claim's signals
it has pending, stops discarding, and acknowledges. If the parent has exited,
each wait ends at once, and the lifeline then ends the worker. While only the
parent is stopped, a release waits until it continues. The worker stays in the
parent's process group, so job control acts on both as one job.

**Delivery boundaries.** A signal sent to both parent and worker, for example
a terminal's process-group SIGINT, a kill to the process group, or a send to
each process, can reach the worker once directly and once by forwarding. While
a claim blocks it, standard signals coalesce only while pending, so the claim
may read one or two deliveries of one send. A program should treat either as
the same request, not count sends from takes. After a claim's release, no
forwarded copy reaches the worker of a send made before the claim's descriptor
was drained. A send made after that drain and before the unblock follows the
worker's disposition at unblock (§1.16.7). Its forwarded copy, if any, either
coalesces with it or arrives later as any other unclaimed signal does. A
pid-directed send to the worker is unaffected by forwarding.
A thread-directed signal aimed at the worker's main or lifeline thread
stays pending on that thread and is not readable by the program
thread's claim. In-process embedding has no `ken run` mask or forwarding
posture. For reliable process-directed delivery there, every other
thread must block the five claimable signals.

**Spawn inheritance.** A spawned child inherits the spawning thread's
mask, except that signals a live claim added to that mask are removed
(§1.16.7). This preserves all launcher blocks and leaves the mask it
would have inherited without a claim. Without any claim-added bits,
inherit the mask unchanged: there is no blanket empty-mask reset and
no `SETSIGMASK` spawn action. If there are claim-added bits, use
`SETSIGMASK` to install just the mask with those bits removed.
Dispositions Ken established return to `SIG_DFL` in the child. This
requires an explicit SIGPIPE reset on both paths: an ignored action
survives `exec`. Caught SIGSEGV/SIGBUS actions on the `ken run` path
return to `SIG_DFL` automatically on `exec`; the artifact has no such
caught actions. The glibc-internal caught signal 33 likewise resets on
`exec` and is not a Ken setting. PX10 explicitly resets SIGPIPE rather
than relying on a particular Rust runtime's spawn choice.

#### 1.10.1 Effective-root startup admission

For a checked program, interpreter and native startup use the effective
user ID observed once at startup. This check does not use the real user ID
or any other privilege predicate. If the effective user ID is nonzero, this
check passes regardless of the header marker. If it is zero, the check
passes only if the checked header contains `RootExecution Allow`
(`33 §3.2.1`). Passing this check does not waive any other startup or
authority check.

This check precedes construction of `ProcessContext`, minting or
installing any capability grant, or performing any program effect. If
admission fails, `main` does not run. The canonical terminal outcome is
`TerminalErrorV1::RootExecutionDenied`, with exit status `1` through the
shared process-exit mapping. It is not a host effect: the effect trace,
filesystem delta, and program stdout and stderr are empty. A tool diagnostic
from the invoking runner is outside that program observation.

### 1.11 Bracketed child spawn plans and wait (PX10-SPAWN-PLAN-WAIT)

> **Section 1.11 status: Process and stream operations native.**
> The Architect's AC-0 on `40fa3de6c` measured the host descriptor and
> signal mechanisms for the first interpreter slice; the Spec Leader
> ruled the public contract. The checked interpreter implements the
> plan, spawn, pipe and wait operations. The landed
> `effect_abi_v1.catalog` marks all six Process operations and both
> `ResourceStreamRead` and `ResourceStreamWrite` native. The PX10 seed's
> `process-spawn-passes-argv-and-environment` client calls neither
> `ProcessSignal` nor `ResourceStreamWrite`; its Process and pipe path
> also uses native `BufferAllocate`, `BufferFreeze` and
> `ResourceRelease`, and invokes no unavailable clock, entropy or FS
> operation. A `Process` declaration alone no longer entails a
> typed native-build availability refusal. The named
> `rt_native_settlement_placement_key.rs::f_argv_env_pipe_matches_fresh_interpreter`
> row compares native and fresh-interpreter exit, terminal and effect
> observations on its own generated child-probe argv-env pipe input.
> That row uses a stated deployment profile raising Invocation Words
> from the starter's 256 to 320; with 48 Invocation Nodes in place of
> the starter's 64, `r_nodes_argv_refuses_on_fewer_invocation_nodes`
> measures the same program building and running natively, then ending
> in typed Invocation Nodes capacity exhaustion.
> Its fixture and argument list differ from the `px10-argv-env` seed,
> so this is bounded parity evidence for the same operation path, not
> execution of that exact seed or parity for all Process programs.
> This status correction claims no exact-seed native execution,
> official conformance-runner execution, new CI, publication or
> landing, or trust measurement. The first PX10 slice added no axiom
> or kernel rule; trust growth remains an operator stop.

#### 1.11.1 A pure plan and its closed initial descriptor targets

`SpawnPlan` is a public type of immutable, pure Ken values. Its
constructor is private: source cannot construct a plan by positional
fields or project a host plan resource from it. Its **public builders**
leave the representation open for later attachments without changing a
public constructor. The first builder
and setters have these checked shapes:

```ken
pub data ChildStdio = ChildPipe | ChildNull | ChildInherit ConsoleStream
export ChildPipe, ChildNull, ChildInherit
pub data ChildExit = Exited UInt8 | Signaled UInt8
export Exited, Signaled

pub fn spawn_plan (program : Bytes) (arguments : List Bytes) : SpawnPlan
pub fn with_environment
  (plan : SpawnPlan) (env : List (Prod Bytes Bytes)) : SpawnPlan
pub fn with_stdin (plan : SpawnPlan) (target : ChildStdio) : SpawnPlan
pub fn with_stdout (plan : SpawnPlan) (target : ChildStdio) : SpawnPlan
pub fn with_stderr (plan : SpawnPlan) (target : ChildStdio) : SpawnPlan
```

`ChildExit` is a scoped, exact checked family: source uses
`ChildExit.Exited` and `ChildExit.Signaled` with their `UInt8`
payloads, not bare `Exited` or `Signaled`. This does not make the
separate `ChildStdio` family a floor admission.

**Child-process package home.**
`Capability.Process.Child` is the explicit-import home for twenty-nine
checked pre-source names: `ChildStdio`, `ChildPipe`, `ChildNull`,
`ChildInherit`, `SpawnPlan`, `spawn_plan`, `with_environment`,
`with_stdin`, `with_stdout`, `with_stderr`, `withChild`, `wait_child`,
`take_stdin`, `take_stdout`, `take_stderr`, `read_pipe`, `write_pipe`,
`close_pipe_write`, `close_pipe_read`, `ChildSignal`, `SignalHangup`,
`SignalInterrupt`, `SignalQuit`, `SignalKill`, `SignalUser1`,
`SignalUser2`, `SignalTerminate`, `SignalContinue` and `signal_child`.
The first twelve were homed in Increment 2b; Increment 3a added
`SpawnPlan`, `with_stderr`, `take_stdin` and `take_stderr` at their
existing IDs. The original signalling addition homed nine names;
`SignalContinue` extends that roster by one (§1.11.4).
The three pipe names reuse their existing prelude IDs, with no
change to §1.11.2's types, lowering or native availability.
The `ChildStdio` export carries its complete three-constructor public
family; `ChildSignal` carries the eight §1.11.4 constructors, and the
`SpawnPlan` export exposes the type without its private constructor.
`ChildExit` and its qualified cases remain in the scoped floor
(§30 §4), not in this package. Other child and pipe operations
described below retain their existing contract; this roster does not
give them an unruled home. Each homed name requires an explicit import
in Strict isolated source; this addition alters neither authority,
trust nor CLI resolution routes.

`spawn_plan` sets the environment to empty and all three child streams to
`ChildNull`. `with_environment` replaces, rather than adds to, the plan's
environment; each stdio builder sets its named target. A plan is inert until
an authorized spawn. The program is a path of bytes passed directly to the
OS, with **no PATH search**. The argument list is passed verbatim, including
its caller-supplied first entry as `argv[0]`; Ken does not synthesize one.
The environment is exactly the plan's entries, not an overlay on the
parent's environment. An empty argument list is invalid when spawning.
Program, argument, key and value bytes containing NUL are invalid; an
environment key is also invalid when empty or containing `=`.

`ChildStdio` has only the three displayed choices. `ChildInherit` names one
of the parent's `ConsoleStream.Stdin`, `ConsoleStream.Stdout`, or
`ConsoleStream.Stderr` values, not an arbitrary host descriptor.
`ChildNull` connects the corresponding child stream to the null device.
`ChildPipe` creates a fresh pipe for that stream: child stdin gives the
parent a **write** end, while child stdout or stderr gives the parent a
**read** end. Unselected streams stay null. The child inherits no other
parent descriptor, even a parent descriptor without close-on-exec. Its
observable descriptor set at start is exactly `{0, 1, 2}`. A descriptor
outside stdin/stdout/stderr or a duplicate descriptor entry in the
host-side plan is invalid. The immutable Ken builders do not expose an
arbitrary descriptor map or a raw descriptor constructor.

The checked prelude retains its internal `ChildInherit Stream`
declaration. Source-name registration presents that same checked stream
family as `ConsoleStream`, with public paths `ConsoleStream.Stdin`,
`ConsoleStream.Stdout` and `ConsoleStream.Stderr`; the source-visible
`ChildInherit ConsoleStream` spelling adds neither a second family nor a
`Stream` source alias. The plan's descriptor behavior is unchanged.

#### 1.11.2 Explicit Process grant and resource lifetime

Spawn, wait and pipe operations declare `visits [Process]`, not `[FS]`.
They obey the ordinary `36 §1.4` effect-row and escape checks. A `Process`
effect is not ambient spawn authority. The program explicitly declares
`program capabilities Process` as well as the existing
`program capabilities FS FullAccess`. Admission rejects a Process declaration
without that full FS declaration. Only a declared Process grant causes
the runner to mint the additional EXECUTE right on its FS capability;
`FS FullAccess` alone does not provide EXECUTE. An attenuated capability
without EXECUTE cannot spawn. The child runs outside Ken's capability
confinement, so this declaration acknowledges the OS authority the child
can exercise; the parent's FS root is **not** a child sandbox.

The public child and pipe operations have these exact checked signatures.
The `Cap a` passed to `withChild` is the existing FS capability; there is
no second Process-capability argument and no `Cap FullAccess` type. The runner
adds EXECUTE to that capability only under the declaration above. A missing
or attenuated EXECUTE right returns
`Err (ResourceHostIO IOError.CapabilityDenied)` before the child starts.

```ken
proc withChild (a : Auth) (e : Type) (r : Type)
    (cap : Cap a) (plan : SpawnPlan)
    (body : Resource ResourceKind.ChildProcess -> HostIO a (ResourceBodyResult e r))
  : HostIO a (Result ResourceError (ResourceBracketResult e r)) visits [Process]

proc take_stdin (a : Auth) (child : Resource ResourceKind.ChildProcess)
  : HostIO a (Result ResourceError (Resource ResourceKind.PipeWrite)) visits [Process]
proc take_stdout (a : Auth) (child : Resource ResourceKind.ChildProcess)
  : HostIO a (Result ResourceError (Resource ResourceKind.PipeRead)) visits [Process]
proc take_stderr (a : Auth) (child : Resource ResourceKind.ChildProcess)
  : HostIO a (Result ResourceError (Resource ResourceKind.PipeRead)) visits [Process]

proc read_pipe (a : Auth) (pipe : Resource ResourceKind.PipeRead)
    (buffer : BufferHandle) (window : BufferWindow)
  : HostIO a (Result ResourceError ReadProgress) visits [Process]
proc write_pipe (a : Auth) (pipe : Resource ResourceKind.PipeWrite)
    (buffer : BufferHandle) (span : BufferSpan)
  : HostIO a (Result ResourceError WriteProgress) visits [Process]

proc close_pipe_write (a : Auth) (pipe : Resource ResourceKind.PipeWrite)
  : HostIO a (Result ResourceError Unit) visits [Process]
proc close_pipe_read (a : Auth) (pipe : Resource ResourceKind.PipeRead)
  : HostIO a (Result ResourceError Unit) visits [Process]

proc wait_child (a : Auth) (child : Resource ResourceKind.ChildProcess)
  : HostIO a (Result ResourceError ChildExit) visits [Process]
```

`withChild` is the sole public child-acquisition route. It uses the pure
plan to start one child and passes the live child resource to its body;
the private host plan resource never reaches source. Plan admission or
spawn failure skips the body, releases the private plan, and creates no
child. On success the result uses the existing `ResourceBracketResult`
four-way distinction between body success/error and release error.
Pipe endpoints are resources owned by the child bracket. The body
obtains ends only through the three fixed-direction `take_*`
operations: `take_stdin` yields `PipeWrite`, while `take_stdout` and
`take_stderr` yield `PipeRead`. Each selected `ChildPipe` end can be taken
**once**. Taking it again, or taking a `ChildNull` or `ChildInherit` end,
returns `Err (ResourceHostIO IOError.InvalidInput)`. No take accepts an
arbitrary descriptor index. The resource kinds are
`ResourceKind.SpawnPlan` for the host-side encoded plan,
`ResourceKind.ChildProcess` for the live child, `ResourceKind.PipeRead`
for a parent stdout/stderr end, and `ResourceKind.PipeWrite` for a parent
stdin end. Together with `ResourceKind.FsHandle`,
`ResourceKind.Buffer`, and `ResourceKind.Mapping`, these are the complete
seven-kind inventory of this slice. All seven constructors are scoped
`ResourceKind.C` paths; none is a bare reserved name. `read_pipe` uses
an existing `BufferHandle` and admitted `BufferWindow`, yielding
`ReadProgress.ReadSome` with a bounded span and count or
`ReadProgress.ReadEof`. `write_pipe` uses a `BufferSpan` from that
same buffer acquisition and returns `WriteProgress.Wrote` with the
actual count; a short write remains the caller's work. Neither
exposes a raw file descriptor or pointer. A pipe client also needs the
existing `withBuffer` bracket and its `[FS]` effect, so its combined
row is `[FS, Process]`. A write after the child closes its read end
returns `Err (ResourceHostIO IOError.BrokenPipe)` without terminating
the Ken edge by SIGPIPE.

`close_pipe_write` lets a child reading stdin see EOF before a wait;
`close_pipe_read` is the symmetric early close. Both are non-idempotent:
closing an end invalidates every copy, and a repeated close returns
`Closed`. The bracket still owns and settles an end closed early by the
body. `wait_child` blocks until the child exits or is killed by a signal,
returning `ChildExit.Exited code` or `ChildExit.Signaled signal`,
with the observed code or signal number as `UInt8`. Its successful
result is cached: another `wait_child` on that live child returns the
same `ChildExit`. Stopped and
continued states are not wait results. At bracket settlement, taken and
untaken pipe ends are released **before** the child, in reverse
acquisition order; an unwaited child is reaped. On terminal-error
finalization an unreaped child is killed and reaped, not left as a
zombie. Revoking the originating grant does **not** signal the child;
later plan, child and pipe host operations retain `IOError.Revoked` via
`ResourceHostIO`. After settlement, resource use returns `Closed`.

#### 1.11.3 Process errors and the inherited signal boundary

The existing `Capability.System.Error` surface extends its operation
classification with `ProcessOp ProcessOperation` and its resource
classification with `ProcessResource (Option Bytes)`. The public
`ProcessOperation` constructors and the catalog-side lift are:

```ken
export ProcessOperation, SpawnChild, TakePipe, ReadPipe, WritePipe, ClosePipe, WaitChild, SignalChild

data ProcessOperation = SpawnChild | TakePipe | ReadPipe | WritePipe | ClosePipe | WaitChild | SignalChild

pub fn process_error_to_system
    (operation : ProcessOperation) (program : Option Bytes) (cause : IOError)
  : SystemError =
  MkSystemError (ProcessOp operation) (ProcessResource program) cause NoSafeContext
```

When known, `ProcessResource` carries the program bytes; it does not
expose a raw pid or fd. The public Process operations return the existing
`ResourceError` family: a host-I/O failure uses `ResourceHostIO IOError`.
Only that cause is passed to `process_error_to_system` with the operation
identity. `Closed`, `ResourceKindMismatch`, and `InvalidBounds` remain
resource-discipline errors, not `SystemError` causes. There is no parallel
`SpawnError` family or a new `Revoked` identity. Causes use the already
checked `IOError` identities:

- `IOError.NotFound` for ENOENT;
- `IOError.PermissionDenied` for EACCES;
- `IOError.InvalidInput` for a malformed plan: NUL in program,
  argument or environment bytes; an empty or `=`-containing key;
  duplicate/invalid descriptor entries; or empty argv at spawn;
- `IOError.CapabilityDenied` when EXECUTE is absent;
- `IOError.Revoked` when the originating grant was revoked;
- `IOError.BrokenPipe` when writing to a closed pipe; and
- `IOError.Other errno` for other failures, including EPERM, ENOEXEC,
  E2BIG, ETXTBSY and ECHILD.

The child begins with SIGPIPE at `SIG_DFL`: the spawn path explicitly
resets Ken's ignored SIGPIPE, rather than relying on a particular Rust
runtime. Its signal mask is inherited from the **spawning thread**, not
cleared, except that signals a live claim added to that thread's mask
are removed (§1.16.7). Other inherited dispositions that Ken did not
establish remain inherited as in §1.10; caught actions reset on exec.
No post-fork Ken callback or Ken code runs before exec. The public
contract is the observed descriptor, signal, result and authority
boundary, not a requirement to expose the host's spawn machinery.

A SIGCHLD disposition of `SIG_IGN` or `SA_NOCLDWAIT`, whether set by
the launcher or foreign code in the process, can cause the OS to
auto-reap the child. Then `wait_child` can return ECHILD as
`Err (ResourceHostIO (IOError.Other 10))` instead of a `ChildExit`;
Ken does not reset SIGCHLD or promise a successful wait under that
disposition. This residual does not permit changing §1.10's
inherited-disposition rule.

A child that can be held is identified by a process descriptor acquired
immediately after spawn and retained through settlement; `wait_child`
and terminal-error kill use that identity, never the raw process number.
If pidfd support is unavailable, `withChild` returns
`Err (ResourceHostIO IOError.Unsupported)` before creating a child,
with no PID fallback. If descriptor acquisition reports that the OS
has already auto-reaped the child, spawn still succeeds: the body
runs, its pipes remain usable, `wait_child` returns
`Err (ResourceHostIO (IOError.Other 10))`, and terminal settlement
sends no signal. A narrow identity residual remains only under a
SIGCHLD `SIG_IGN` or `SA_NOCLDWAIT` at any time from `posix_spawn`
returning through descriptor acquisition or during mint-failure
cleanup, whether established by the launcher or by foreign code:
if the child exits and an unrelated process reuses its PID before
identity acquisition, Ken could hold the unrelated process instead.
This requires the kernel's cyclic PID allocator to wrap the entire
PID space within that interval; Ken does not reset SIGCHLD to
suppress it.

If descriptor acquisition fails for any reason other than an
already-reaped child (ESRCH), spawn returns
`Err (ResourceHostIO (IOError.Other errno))` and sends SIGKILL to the
new child by its process number. This mint-failure cleanup is the
product's one raw-number signal. Spawn then waits for the child unless
SIGCHLD auto-reaps, in which case the OS reaps it. The child may have
begun executing; effects it has already performed are not undone.
This is consistent with `SpawnChild` being `NonIdempotent`: retrying
spawn may duplicate those effects. Under the SIGCHLD auto-reap
precondition above, the raw-number signal shares descriptor
acquisition's PID-reuse residual: if the child has been reaped and
its number reused, the signal may reach an unrelated process.

Outside that residual, the AC-1 observations include an
argv/environment echo through a stdout
pipe followed by `ChildExit.Exited 0`, and a self-SIGTERM child yielding
`ChildExit.Signaled 15`, under the checked interpreter. AC-2 observes the live
child's three descriptors, default SIGPIPE and inherited mask while a
non-CLOEXEC parent descriptor is present. Deny-by-default descriptors
and SIGPIPE reset are independent obligations: removing either must
change its corresponding live-child observation. In this slice a native
build refuses a `Process`-declaring program before object emission, so
these are interpreter observations; native parity is an obligation of
the successor slice.

Native Process parity, cwd attachments, credentials, namespaces,
cgroups, rlimits, PATH search, process groups and non-blocking wait
are successor work, not implicit fields or behaviors of this first
slice.

#### 1.11.4 Signalling a held child (PX10 Increment 2)

`Capability.Process.Child` exports one closed, eight-constructor
`ChildSignal` family and the following effectful operation:

```ken
pub data ChildSignal = SignalHangup | SignalInterrupt | SignalQuit | SignalKill | SignalUser1 | SignalUser2 | SignalTerminate | SignalContinue
export SignalHangup, SignalInterrupt, SignalQuit, SignalKill, SignalUser1, SignalUser2, SignalTerminate, SignalContinue

proc signal_child (a : Auth) (child : Resource ResourceKind.ChildProcess) (sig : ChildSignal)
  : HostIO a (Result ResourceError Unit) visits [Process]
```

In constructor order, the Linux signal numbers are **1, 2, 3, 9, 10, 12,
15 and 18**. `SignalContinue` sends SIGCONT. `ChildExit.Signaled` reports
numbers in the same Linux numbering for signals that end a child.
The family does not include STOP, TSTP, TTIN or TTOU: a
stopped child is not a `wait_child` result, so a wait or normal
settlement could block indefinitely. Signal zero probes liveness
without a useful Ken PID meaning and is excluded. CHLD, PIPE,
ALRM, WINCH, synchronous-fault and real-time signals have no ruled
use and are excluded. Expanding this family requires a later ruling;
it does not require a change to `signal_child`'s type.

The **held `ChildProcess` resource**, not a process identifier or a
second capability argument, supplies authority. Only `withChild`
acquires one; that bracket already requires an explicitly declared
Process grant and the EXECUTE right. No Ken source path can supply a
raw PID. The host operation is `ProcessSignal` (ABI code `0x0606`),
with **Target** resource admission and **no capability requirement**
at the host leaf; the resource admission checks the originating
grant's revocation before delivery. A revoked grant returns
`Err (ResourceHostIO IOError.Revoked)` without sending a signal.
Its Process effect row remains explicit despite the resource-based
authority. Delivery uses the held process descriptor, never a
raw-PID fallback or a signal to an unrelated process.

For a live child, including one that has exited but has not yet
been waited, signalling returns `Ok Unit`. An already-exited child's
signal is discarded by the OS; `wait_child` still reports its actual
exit, and a race between the signal and exit is decided by that
wait result. A child whose successful wait result is cached instead
returns `Err (ResourceHostIO (IOError.Other 3))` (ESRCH), decided
from the cache without a host signalling syscall. An already
auto-reaped child (`ReapedAtSpawn`, or later kernel ESRCH) returns
the same `Other 3` error. Use after the bracket has settled returns
`Closed`, not ESRCH. None of these arms grants authority to signal
any other process.

`SignalContinue` uses the same held child, admission checks, and post-exit
outcomes as the other signals; no additional right is required. It resumes a
stopped child, so a pending terminating signal can take effect. The resume
itself is not a `wait_child` result and does not promise termination. The host
delivers SIGCONT to a running child too: the default action leaves its
execution state unchanged, but a child that catches the signal can observe
delivery.

`Capability.System.Error` classifies the new
`ProcessOperation.SignalChild` as `NonIdempotent` beside the
`Idempotent` `WaitChild`: delivering a signal again can be observed,
for example by a child counting `SignalUser1`. No new grant,
capability kind, postulate or kernel rule is introduced. The
interpreter and native parity of this operation belong to the
separately reviewed Runtime half; the CV-owned conformance seed
checks black-box signal-and-wait and cached-wait outcomes. Neither
that seed nor the Runtime candidate is validated by this Spec child.

#### 1.11.5 Changing the program's own niceness

`Capability.Process.Child` exports `change_niceness`:

```text
proc change_niceness (a : Auth) (cap : Cap a) (change : Int)
  : HostIO a (Result ResourceError Unit) visits [Process]
```

It adds `change` to the niceness of the program and cuts the sum to -20 to
19. Every `Int` is accepted. The system is asked each time, also for a
change of 0. A child that is started afterwards begins with the new value;
one that runs already keeps its own.

It needs the EXECUTE right of a declared Process grant, as `withChild`
does. Without it the answer is `Err (ResourceHostIO IOError.CapabilityDenied)`,
and after revocation `Err (ResourceHostIO IOError.Revoked)`; nothing is
changed then. The operation names no process and reaches no program that
runs already.

The system decides whether the number may go down. On Linux a user without
that privilege gets `Err (ResourceHostIO IOError.PermissionDenied)`, and
the value stays. A change upwards cannot be taken back by such a user.

Linux keeps the niceness per thread. All host operations of a program run
on one thread, and the value is that thread's. Other threads of the process
that runs the program can have another one, so what a tool such as `ps`
shows for the process can differ.

The host operation is `ProcessChangeNiceness` (`0x0607`), with label
`Process`. It is not idempotent. It has no `ProcessOperation` case; a
program reports the cause itself.

### 1.12 Strict isolated I/O vocabulary (Increment 3a)

> **Increment 3a status: specified, not an implementation or route gate.**
> The exact-base AC-0 census on `f3c016f89` identified source-written
> names blocked at the Strict entry; the Architect's floor analysis and
> Steward admission `evt_36xwaa64spemr` classify the exact checked IDs.
> Their package tests, assembled-candidate review, official conformance,
> CI and landed trust are separate evidence, not established here.

The four added Child homes and the six names held since Increment 2 are
resolved as follows. H means an existing checked pre-source identity
published by an ordinary catalog unit; B means a scoped floor family,
**not** a package home. These are source-availability changes, not new
operations or a change to any existing type, capability, effect row or
native artifact leaf. The `read` and `wall_now` operations keep their
existing Console and Clock effect rows, and `host_clock` remains the
Clock-to-HostIO lift.

| Written name | Strict source path | Existing checked role |
|---|---|---|
| `SpawnPlan` | H: import `Capability.Process.Child (SpawnPlan)` | Public plan type; constructor remains private. |
| `with_stderr` | H: import `Capability.Process.Child (with_stderr)` | Pure setter alongside `with_stdin` and `with_stdout`. |
| `take_stdin` | H: import `Capability.Process.Child (take_stdin)` | Parent write end of child stdin. |
| `take_stderr` | H: import `Capability.Process.Child (take_stderr)` | Parent read end of child stderr. |
| `read` | H: import `Capability.Console.Text (read)` | `ConsoleStream → Int → IO (Result IOError ReadResult)`, `visits [Console]`. |
| `ReadResult` | B: `ReadResult` without import | Exact checked Console read result type. |
| `Chunk` | B: `ReadResult.Chunk` | Carries the bytes read; bare `Chunk` is not reserved. |
| `Eof` | B: `ReadResult.Eof` | End-of-input case; bare `Eof` is not reserved. |
| `wall_now` | H: import `Capability.Time.WallClock (wall_now)` | `ClockIO Instant` action, `visits [Clock]`. |
| `host_clock` | H: import `Capability.Process.Exit (host_clock)` | `(a : Auth) (r : Type) (action : ClockIO r) : HostIO a r visits [Clock]`. |

The `ReadResult` family is exactly `Chunk Bytes | Eof`; its public
constructors use only the scoped paths shown. The native Console-read
reply is built with those same checked constructor IDs, so an imported
lookalike family cannot replace it. `Capability.Console.Text` already
homes `write` and `IO`, `Capability.Time.WallClock` has the wall-clock
helpers, and `Capability.Process.Exit` already homes the other HostIO
lifts. An H home requires both the package-home mapping and its unit's
public export; a mapping row alone is not an importable interface.
For each H name a Strict isolated client with its import accepts and
the same client without the import refuses `UnboundName`. Floor names
need no import; their qualified public cases resolve at the original
constructor IDs, with a same-spelled source family unable to replace
the native response. The CLI's `check`, `run` and `native-build` route
switches belong to Increment 3b, not this vocabulary slice.

`read stream n` performs at most one read, of at most `n` octets and
never more than 65536. The size is an unbounded `Int`, and no size is
refused for being too large. A negative `n` returns
`Err IOError.InvalidInput` without reading, whatever the stream. For any
other `n`, a stream other than `ConsoleStream.Stdin` returns
`Err IOError.Unsupported`. `n = 0` returns an empty `Chunk` without
reading, so it does not report end of input. For `n > 0`, `Chunk` holds
at least one octet and may hold fewer than asked for, and `Eof` reports
end of input. A caller that needs all the input reads until `Eof`.

The existing exact checked FS result carriers `FileKind` (`KFile`,
`KDirectory`, `KSymlink`, `KOther`, `KFifo`, `KSocket`, `KBlockDevice`,
`KCharDevice`), `FileMetadata` and `DirEntry` (`MkDirEntry Bytes FileKind`)
also enter the scoped floor. Native metadata and directory replies select
their checked constructors; source uses only `FileKind.KFile` and its seven
sibling qualified cases, `FileMetadata.MkFileMetadata` and
`DirEntry.MkDirEntry`.
`FileOperation` has fifteen exact checked path-operation cases and is named
by source in `Capability.System.Error` (§33 §3.3). It moved from that
package home to the scoped floor in Increment 3a. Its complete cases
are available as `FileOperation.OpReadFile`, `FileOperation.OpWriteFile`,
`FileOperation.OpAppendFile`, `FileOperation.OpMetadata`,
`FileOperation.OpReadDirectory`, `FileOperation.OpCreateDirectory`,
`FileOperation.OpRemoveFile`, `FileOperation.OpRemoveDirectory`,
`FileOperation.OpRename`, `FileOperation.OpChangeMode`,
`FileOperation.OpReadLink`, `FileOperation.OpCreateSymbolicLink`,
`FileOperation.OpCreateHardLink`, `FileOperation.OpSetTimes`, and
`FileOperation.OpChangeOwner`.
`FileOperation` names only path operations; handle operations report through
`ResourceError` and have no `FileOperation` case.
`FileTime` is a scoped operand family with the exact cases
`FileTime.Unchanged`, `FileTime.Now`, and `FileTime.At` (carrying `Instant`).
Only these six I/O family names enter the counted floor from this
section; none of their constructor leaves joins bare protected B.
`StateOp.Get` and `StateOp.Put` are likewise scoped (§36 §4.2).
The fourteen prior path-operation cases keep their native stable-symbol
leaves and runtime IDs. `OpCreateSymbolicLink` and `OpCreateHardLink`
follow `OpReadLink` in that order; `OpSetTimes` follows `OpCreateHardLink`,
and `OpChangeOwner` is appended after `OpSetTimes`. The six retired leaves
have no stable symbol or runtime ID.

`FileMetadata` grows in place, retaining its scoped-floor family and the
qualified `FileMetadata.MkFileMetadata` constructor. The complete
constructor shape, in field order, is:

```text
MkFileMetadata Int FileKind (Option Int) (Option Int) Int Int (Option Int)
  (Option Instant) (Option Instant) (Option Instant) (Option Instant)
  (Option Int) (Option Int) (Option Int) Int (Option Int) (Option Int)
```

`Data.Filesystem.Metadata` has one reader for each field, with a checked law
that it returns that field. A program that reads fields through the package
does not change when the record grows; one that matches on the constructor
does.

Both `file_metadata` and `resourceMetadata` obtain all fields from one
Linux `statx` result for an already-opened file or handle. The fields are,
in order:

1. Size in bytes (`Int`), required from `STATX_SIZE`.
2. Kind (`FileKind`), required from `STATX_TYPE`: `KFile` for a regular
   file, `KDirectory`, `KSymlink`, `KFifo`, `KSocket`, `KBlockDevice` and
   `KCharDevice` for the type each one names, and `KOther` for a type that
   the host does not name. `readDirectoryBatch` reports the same kinds.
3. Mode (`Option Int`): `stx_mode & 0o7777` when `STATX_MODE` is set,
   regardless of file kind.
4. Hard-link count (`Option Int`), reported by `STATX_NLINK`.
5. Device major number (`Int`).
6. Device minor number (`Int`).
7. Inode number (`Option Int`), reported by `STATX_INO`.
8. Modification time (`Option Instant`), reported by `STATX_MTIME`.
9. Status-change time (`Option Instant`), reported by `STATX_CTIME`.
10. Access time (`Option Instant`), reported by `STATX_ATIME`.
11. Birth time (`Option Instant`), reported by `STATX_BTIME`.
12. Owner's numeric user id (`Option Int`), reported by `STATX_UID`.
13. Numeric group id (`Option Int`), reported by `STATX_GID`.
14. Allocated blocks (`Option Int`), reported by `STATX_BLOCKS`. The unit is
    512 bytes, whatever field 15 is.
15. Preferred size in bytes of one read or write (`Int`).
16. Major number of the device that a device node stands for (`Option Int`).
17. Minor number of the same device (`Option Int`).

Fields 5, 6 and 15 are not optional: `statx` supplies them without
availability bits. Fields 16 and 17 have no bit either. `statx` defines them
only for a device node, so both are `Some` when the kind is `KBlockDevice`
or `KCharDevice`, and both are `None` for every other kind. For each other
optional field, `Some` carries the value exactly when its corresponding bit
is set in the returned mask; otherwise it is `None`. No zero or value from
another field substitutes for absence.
The mask itself and all other `statx` fields are outside this carrier.

Each reported time uses the existing `Instant` in the same unit and epoch
as `wall_now`: signed nanoseconds since the Unix epoch, computed exactly
as `tv_sec * 1_000_000_000 + tv_nsec`. If either required bit is missing,
or a reported time has `tv_nsec` outside `[0, 1_000_000_000)`, the operation
fails without returning a partial or fabricated record. `file_metadata`
returns a `FileError` with `FileOperation.OpMetadata`, `Some path`, and
`IOError.Unsupported`; `resourceMetadata` returns
`ResourceHostIO IOError.Unsupported`.

A metadata open requires no read access to the final entry and does not
wait for a FIFO writer. On an operand without a trailing `/` or `/.`,
`file_metadata` describes a final symlink itself under either policy.
An unsuffixed `ResourceOpenMode.ResourceMetadata` open holds the final
symlink itself under `NoFollow` and opens its target under
`FollowWithinScope`. With either suffix, both forms act as directory-requiring
opens: `NoFollow` denies the link, and `FollowWithinScope` follows it
subject to the policy below. A non-directory target gives `NotDirectory`.

The grant's symlink policy (`33 §3.2.1`) applies to every earlier component,
including for `CreatePolicy.CreateNew` and `CreatePolicy.CreateNewPrivate`.
It also applies to a final symlink when the operation opens what the path
names: reads, directory opens, `change_mode`, `set_times`, `change_owner`,
`append_file`, writes other than `CreatePolicy.CreateNew` or
`CreatePolicy.CreateNewPrivate`, the metadata cases just listed, and
`read_link` with a trailing `/` or `/.`.
Where such an operand has either suffix, the result of resolution must be
a directory.

- Under `NoFollow` the operation returns `CapabilityDenied`.
- Under `FollowWithinScope`, a relative link text is resolved from the
  directory that holds the link. Under a root other than a declared `/`
  (§1.12.1), an absolute text or a `..` that would leave the FS root is
  `CapabilityDenied`, and nothing outside the root is opened. More than
  40 symlinks in one path is the host's own `ELOOP`. A symlink in a
  sticky, world-writable directory is followed only if the effective user
  or that directory's owner owns it; otherwise the answer is
  `PermissionDenied`.
- Under either policy, if the host cannot tell whether an entry on the way
  is a symlink, or cannot read its text or owner when needed, the operation
  answers with that error. Section 1.12.1 specifies when the host follows
  a link without interpreting its text.

If an operand or the text of a followed link ends in `/.`, any operation
that opens, describes, or changes the mode, the times, or the ownership of
what the path names also requires permission to search that directory;
without it the answer is `PermissionDenied`.

A `..` in the text of a followed link requires permission to search the
directory it leaves; without that permission the answer is `PermissionDenied`,
as for a last `/.`. Under a root other than a declared `/`, this check
comes before checking whether the step would leave the FS root. For `..`
in an operand, see §1.12.1.

Under a root other than a declared `/`, the operand `.` and a followed
link that resolves to the FS root name the same directory. An empty
operand counts as `.`. Once the usual authority and access checks pass,
opening the root for read or listing succeeds, metadata describes it,
and `change_mode`, `set_times`, and `change_owner` act on it. Reading file
bytes from it returns `IsDirectory`, and writes to it return
`InvalidInput`. A write through a followed link that resolves to an
already held directory below the root returns `IsDirectory`.

The root is held from the program's start. Under a root other than a
declared `/`, an operand that names no entry (empty, `.`, `./`, `./.`)
looks nothing up. Describing the root, or changing its mode, its times,
or its ownership, through such an operand therefore requires no
permission to search it, even where the operand ends in `/.`.
If a program takes that permission from its own root, an operation that
looks up a name in the root, also that of a link back to it, answers
`PermissionDenied`.
`change_mode` on `.` can still give the permission back.

`create_directory`, `create_private_directory`, `remove_file`,
`remove_directory`, `rename_file` (on both operands), `create_symbolic_link`,
`create_hard_link` (on both path operands), and writes using
`CreatePolicy.CreateNew` or `CreatePolicy.CreateNewPrivate` act on the final
entry itself (`Entry`) under either policy. This never follows the final
symlink, even with a trailing `/` or `/.`; the operation's own suffix rules
still apply. Without a suffix, creating over a symlink is `AlreadyExists`,
even if it dangles; removing or renaming one leaves the entry it leads to
alone; and `remove_directory` on one is `NotDirectory`, recursive or not.

`change_entry_mode` acts on the final entry itself under either policy:
a symlink gives `IOError.Unsupported`, or `NotDirectory` with a trailing `/`
or `/.`. It accepts the FS root.

`set_times (a : Auth) (cap : Cap a) (path : Bytes) (accessed : FileTime)
(modified : FileTime) : FS a (Result FileError Unit)` visits `FS` and sets
the access and the modification time of one entry in one host call. It
requires `FullAccess` and the write right. `FileTime.Unchanged` leaves a time as
it is, and `FileTime.At t` sets it to `t`. `FileTime.Now` has the host's
clock set it when the call is made; that time may be slightly earlier than
a `wall_now` reading taken before the call. If either time is set, the host
also sets the status-change time to now. With both `Unchanged`, the path is
still resolved and nothing is changed.

A final symlink is put to the grant's policy, as for `change_mode`.
`set_entry_times` has the same type and rules, but acts on the final entry
itself under either policy: it sets the times of a symlink, not of what the
symlink leads to. With a trailing `/` or `/.`, a symlink gives it
`NotDirectory`. Both accept the FS root.

`Instant` is the signed count of nanoseconds of `file_metadata`. If its
whole seconds, rounded down, do not fit in 64 signed bits, the answer is
`InvalidInput`, before any right is checked or the path is looked at. A file
system may hold a smaller range or coarser steps. The host then cuts the
time to that range or step and reports success; a program that must know
reads the times back.

The host decides who may set times. On Linux the owner of an entry may set
any, whatever its mode. Another user may only set both to `FileTime.Now`,
and needs write permission on the entry; without it the answer is
`PermissionDenied`. Any other change by another user gives
`IOError.Other 1`. Errors carry `FileOperation.OpSetTimes` and `Some path`;
`Capability.System.Error` classifies the operation as `NonIdempotent`. The
host operation, labeled `FS`, is `FsSetTimes` (`0x031B`), with the canonical
request `FsSetTimes { path, accessed, modified, entry }`.

The checked operation `SetTimes cap path accessed modified entry` is
appended to `FSOp` after the hard-link operation. Its `Bool` flag is
`False` for `set_times` and `True` for `set_entry_times`.

`change_owner (a : Auth) (cap : Cap a) (path : Bytes) (owner : Option Int)
(group : Option Int) : FS a (Result FileError Unit)` visits `FS` and sets
the numeric owner and group of one entry in one host call. It requires
`FullAccess` and the change-owner right. `None` leaves a number as it is. A
final symlink is put to the grant's policy, as for `change_mode`.
`change_entry_owner` has the same type and rules, but acts on the final
entry itself under either policy: it changes a symlink, not what the
symlink leads to. With a trailing `/` or `/.`, a symlink gives it
`NotDirectory`. Both accept the FS root.

A number below 0 or above 4294967294 gives `InvalidInput`, before any right
is checked or the path is looked at. 4294967295 is no number here, because
Linux uses it for "leave it".

**The host decides who may change what.** Ken has no model of users, of
privileges or of user namespaces. The numbers are those of the user
namespace of the process, as in fields 12 and 13 of `FileMetadata`. On
Linux, a process without privilege may give an entry that it owns to a
group that it is in, and may name the numbers that the entry has. Any
other change gives `IOError.Other 1`. A number that the user namespace
does not have gives `InvalidInput`.

The host call is made even if both numbers are `None`. **On Linux, every
successful call clears the set-user bit of a regular file, and its
set-group bit if its group may execute it**, whether or not a number
changed. A directory keeps both. Each successful call sets the
status-change time. The answer does not report the bits: a program that
must know reads the mode, and one that wants them sets the mode after the
owner.

Errors carry `FileOperation.OpChangeOwner` and `Some path`;
`Capability.System.Error` classifies the operation as `Idempotent`. The
host operation, labeled `FS`, is `FsChangeOwner` (`0x031C`), with the
canonical request `FsChangeOwner { path, owner, group, entry }`. The
checked operation `ChangeOwner cap path owner group entry` is appended
to `FSOp` last. Its `Bool` flag is `False` for `change_owner` and `True`
for `change_entry_owner`.

`read_link (a : Auth) (cap : Cap a) (path : Bytes) : FS a (Result FileError
Bytes)` visits `FS` and answers with every octet of the symlink's text,
neither decoded nor resolved. It requires at least `ReadOnly` authority and
the metadata right, not the read right or any other right. On an operand
without a trailing `/` or `/.`, it reads the final entry itself under either
policy without looking at what the text names. A dangling symlink or one
leading out of the FS root is read like any other. Earlier components obey
the same rules as for `file_metadata`.

With either suffix, `read_link` follows a final symlink as `file_metadata`
does, including the search requirement for `/.`. An entry that is not a
symlink, including the FS root, gives `InvalidInput`; a non-directory with
such a suffix gives `NotDirectory`. A missing entry gives `NotFound`. If
the host cannot give the whole text, it returns an error, never a prefix.
Errors carry `FileOperation.OpReadLink` and `Some path` with the original
operand; `Capability.System.Error` classifies this operation as `Idempotent`.

The returned text is data and carries no authority: used as an operand,
it is resolved under the grant like any other path. A program that follows
links by hand this way does not get the sticky-directory owner check for
the link whose text it read.

`create_symbolic_link (a : Auth) (cap : Cap a) (text : Bytes) (path : Bytes)`
and `create_hard_link (a : Auth) (cap : Cap a) (existing : Bytes) (path : Bytes)`
visit `FS` and answer `Result FileError Unit`. Both require `FullAccess` and make
one entry, `path`. They never replace an entry: one that is there, also a
dangling symlink, gives `AlreadyExists`. A missing parent gives `NotFound`.
Earlier components obey the same rules as for `create_directory`.

`create_symbolic_link` requires the create right. It stores every octet of
`text`, neither decoded nor resolved. The text may be absolute, lead out
of the FS root, or name nothing. A text with a zero byte gives
`InvalidInput`; an empty one, or one too long for the host, gives the host's
error. **The text gives no authority:** a Ken operation that follows the
link later is held to its own grant. Another program that follows it is
not, nor is a later run whose FS root is named through it.

`create_hard_link` requires the read, write and create rights: a second
name passes on both the reading and the writing of the file. `existing`
and `path` both lie under the FS root. A final symlink at `existing` gets
the second name itself, and what it leads to is not looked at. A
directory, and two names on different file systems, give the host's error.
The host's `EPERM` and `EXDEV` are `IOError.Other 1` and
`IOError.Other 18`, respectively.

With a trailing `/`, `path` gives `AlreadyExists` if an entry is there and
`NotFound` if not: nothing is created. `existing` with a trailing `/` gives
`NotDirectory` for an entry that is no directory, also for a symlink that
leads to one. Either operand with a trailing `/.`, and the FS root, give
`InvalidInput`. Errors carry the operation's case, and `Some path` for a
symbolic link or `Some existing` for a hard link.
`Capability.System.Error` classifies both operations as `NonIdempotent`.

The host operations, labeled `FS`, are `FsCreateSymbolicLink` (`0x0319`)
and `FsCreateHardLink` (`0x031A`). Their checked operations are appended
to `FSOp` in that order after the standard-stream operation (§1.18).
Both resolve the parent of each path operand and share the
`FsRenameRequestV1` layout of a capability and two byte strings. Their
canonical requests are `FsCreateSymbolicLink { text, path }` and
`FsCreateHardLink { existing, path }`, respectively. The host
creation call receives a trailing `/` on `path` and answers for that name
without a separate lookup. The host hard-link call does not receive a
trailing `/` on `existing` and does not follow the final symlink there.

Sixteen checked FS wrappers (`append_file`, `change_mode`,
`change_entry_mode`, `create_directory`, `create_private_directory`,
`remove_directory`, `remove_file`, `rename_file`, `file_metadata`,
`read_link`, `create_symbolic_link`, `create_hard_link`, `set_times`,
`set_entry_times`, `change_owner`, and `change_entry_owner`) are homed in
`Capability.Filesystem.Authority`;
`writeAt` and `writeAll` in `Capability.System.IO`; `freeze` in
`Capability.System.Buffer`;
`resourceMetadata` in `Capability.System.Resource`; `flush` and
`is_terminal` in `Capability.Console.Text`; and `intToChar` beside
`charToInt` in `Core.Classes.LawfulClasses` (§30 §4). Each retains its
checked type, capability and effect contract. None is a new floor
member. `FileOperation` and the five other scoped families receive
no package-home row. Neither `Core.Logic.And` nor
`Core.Logic.Conjunction` becomes the distinct pre-source `And`
identity; Conjunction's exported `And` is its own checked definition
(§30 §4). `StateOp` and `resp_state` enter the floor via §36 §4.2,
not via a package home. Per-name Strict-entry pins and held non-exact
shapes are recorded in §30 §4; no host operation constructor or State
signature is homed by analogy.

#### 1.12.1 The whole file system

The whole-file-system rule applies only when the declared FS root is
absolute and names no folder: `/`, also written `//` or `/.`. The host
chooses this rule once from the root written in the program header,
not from the identity of any opened directory. The rule changes name
resolution, not the authority, rights, or symlink policy in the grant.

Under this rule:

- An absolute operand starts at `/`. Every other operand starts at the
  **start folder**, the working directory held open from the program's
  start. `.` and the empty operand name this folder. A rename or move
  does not replace it with a directory at its old name. A directory
  open with no named path component (§1.14.1) uses the folder selected
  by these rules.
- An operand that names no entry opens, describes and changes its
  folder as an operand naming that folder would. Reading file bytes
  from it returns `IsDirectory`. `/` looks nothing up. `.`, `./`, `./.`
  and the empty operand require permission to search the start folder;
  without it the answer is `PermissionDenied`, so `change_mode` on `.`
  cannot give that permission back.
- A `..` is allowed in an operand and in a followed link's text. The
  host looks it up in the directory where the walk stands, so it
  requires search permission there and follows that directory's current
  parent. The parent of `/` is `/`. If a host `chroot` leaves the start
  folder outside `/`, `..` has the host's ordinary behavior there.
- An absolute link text starts at `/`. The grant's link policy, the
  limit of 40 links, and the owner check in sticky, world-writable
  directories (§1.12) remain in force. When the walk is to follow a link
  on the proc file system, the host follows it directly rather than
  interpreting its text as a pathname. For example, a proc link to a
  pipe can have text that does not name any file. Operations on a final
  entry itself do not start following it.
- An operand ending in `/`, `.` or `..` with no final entry name cannot
  be made, removed, renamed or linked: the result is `InvalidInput`.
  Writing to a directory named this way gives `IsDirectory`. The empty
  operand behaves as `.`. The operation's existing suffix rules still
  apply to a named entry.
- If the start folder cannot be held, the program still starts. An
  operand that needs that folder returns the error from trying to hold
  it; an absolute operand does not need it.

For every other root, including an omitted root, the existing rules
remain. An omitted root holds the start folder as the root. Admitted
operands start at the grant's root. An absolute operand, a `..` in an operand, an
absolute link text, or a `..` in a link text that would leave the root
is `CapabilityDenied`; nothing outside the root is opened.

The child of a directory bracket (§1.14.3) always uses the latter rules,
even if its opened directory is `/`. Opening the bracket itself
resolves its operand by the outer capability's rule. Unix socket path
resolution, resolution of the `Resolve` table and of the declared root,
and the system's lookup when starting a program are unchanged.

A path still takes one walk: the walk holds the folder where it stands,
and the operation uses the result of that walk without resolving the
name a second time. A declaration of `/` expresses whole-file-system
scope, not confinement to a smaller tree.

### 1.13 Typed stream sockets (PX11 first slice)

> **PX11 status: specified; stream-socket native parity is PX11 Inc2.**
> The seven `Net` stream host operations are `NativeTested`: they
> execute on the checked interpreter and on the native lane, and a
> declared `Net` grant no longer refuses a native build. The four
> datagram operations of §1.13.1 and three option-family operations of
> §1.13.2 are also `NativeTested`. The §1.13.3 resolver operation is also
> `NativeTested`, and so are the five nonblocking operations of
> §1.13.4. No seed execution, official conformance, CI, publication,
> landing or trusted-base measurement is claimed by this Spec addition.

`SocketAddress` is a closed, opaque three-arm type: IPv4 carries four
`UInt8` octets and a `UInt16` port; IPv6 carries sixteen `UInt8`
octets and a `UInt16` port; Unix carries an **absolute pathname** as
`Bytes`. Checked smart constructors provide those three cases, while
the representation constructors remain private. The IPv6 scope ID and
flowinfo are zero in this slice; scoped link-local addresses are a
successor. A Unix path starts with `/`, contains no zero byte, and is
2–107 bytes long: Linux's 108-byte `sun_path` includes the terminating
zero. An invalid path returns `IOError.InvalidInput` without creating
a socket. The host validates a decoded address again before any socket
syscall. Neither a relative Unix path nor the abstract namespace is
admitted: abstract names lack this slice's filesystem-scoped authority
model. No arbitrary address-family number, raw `sockaddr` pointer,
implicit character decoding or truncated path enters Ken. The
abstract namespace needs its own authority class in a successor.

`SocketAddress` is a prelude-floor identity (`30-taxonomy §4`), so
`Capability.System.Error` names it without importing this home. The
`Capability.Net.Stream` home exposes the three smart constructors,
re-exports that same `SocketAddress` identity, and provides the socket
resource operations below and a closed shutdown-direction family.
`ResourceKind` gains the two scoped cases `ResourceKind.SocketListener`
and `ResourceKind.SocketStream`. The datagram and readiness-set kinds
follow in §1.13.1 and §1.16. The contract shapes are:

```ken
pub fn socket_ipv4 (octets : Vec UInt8 4) (port : UInt16) : SocketAddress
pub fn socket_ipv6 (octets : Vec UInt8 16) (port : UInt16) : SocketAddress
pub fn socket_unix_path (path : Bytes) : Result IOError SocketAddress

pub data SocketShutdown = ShutdownRead | ShutdownWrite | ShutdownBoth
export ShutdownRead, ShutdownWrite, ShutdownBoth
pub data SocketTarget = ListeningSocket (Resource ResourceKind.SocketListener)
  | ConnectedSocket (Resource ResourceKind.SocketStream)
export ListeningSocket, ConnectedSocket

proc with_socket_listener (a : Auth) (e : Type) (r : Type)
    (cap : Cap a) (address : SocketAddress)
    (body : Resource ResourceKind.SocketListener
      -> HostIO a (ResourceBodyResult e r))
  : HostIO a (Result ResourceError (ResourceBracketResult e r)) visits [Net]
proc with_socket_accept (a : Auth) (e : Type) (r : Type)
    (listener : Resource ResourceKind.SocketListener)
    (body : Resource ResourceKind.SocketStream
      -> HostIO a (ResourceBodyResult e r))
  : HostIO a (Result ResourceError (ResourceBracketResult e r)) visits [Net]
proc with_socket_connection (a : Auth) (e : Type) (r : Type)
    (cap : Cap a) (address : SocketAddress)
    (body : Resource ResourceKind.SocketStream
      -> HostIO a (ResourceBodyResult e r))
  : HostIO a (Result ResourceError (ResourceBracketResult e r)) visits [Net]
proc receive_socket (a : Auth) (stream : Resource ResourceKind.SocketStream)
    (buffer : BufferHandle) (window : BufferWindow)
  : HostIO a (Result ResourceError ReadProgress) visits [Net]
proc send_socket (a : Auth) (stream : Resource ResourceKind.SocketStream)
    (buffer : BufferHandle) (span : BufferSpan)
  : HostIO a (Result ResourceError WriteProgress) visits [Net]
proc shutdown_socket (a : Auth) (stream : Resource ResourceKind.SocketStream)
    (how : SocketShutdown)
  : HostIO a (Result ResourceError Unit) visits [Net]
proc close_socket (a : Auth) (stream : Resource ResourceKind.SocketStream)
  : HostIO a (Result ResourceError Unit) visits [Net]
proc socket_local_address (a : Auth) (target : SocketTarget)
  : HostIO a (Result ResourceError SocketAddress) visits [Net]
```

A program declares its network authority with the header form
`program capabilities Net <class>+`, where `<class>` is exactly one of
`Loopback`, `Inet` or `Unix`. The `+` is grammar metanotation requiring
at least one class, not a source token. Thus
`program capabilities Net Loopback` is a complete single-class form;
no other class member, including `FullAccess`, is admitted as a `Net` class.
The runner mints those declared classes onto the existing `Cap a`, not
a separate `Cap_Net` value. `Loopback` permits
IPv4 `127.0.0.0/8` and IPv6 `::1`; `Inet` covers all IPv4/IPv6
addresses and implies `Loopback`; `Unix` covers absolute Unix paths
beneath the FS root of the presented `Cap a`. Both listen and connect
use the address's class; `0.0.0.0` and `::` need `Inet`, not `Loopback`.
A `Unix` declaration also requires `FS FullAccess`; `Loopback` and `Inet`
do not. At `NetListen` and `NetConnect` acquisition, an address outside
the held class returns `ResourceHostIO IOError.CapabilityDenied`, and
a revoked grant returns `ResourceHostIO IOError.Revoked`, before any
socket syscall. The listener or stream retains the originating grant's
provenance.

For Unix acquisition, a path outside the presented capability's FS root,
a `..` component, or a symbolic link at any component returns
`ResourceHostIO IOError.CapabilityDenied` before any socket syscall.
With no explicit FS root, the execution-start cwd is the root; root `/`
admits paths reached without symlinks. A spelling that reaches the root
only through a symbolic link is outside it. An empty or final-dot socket
name and a listener's final component longer than 82 bytes return
`IOError.InvalidInput`; a missing parent returns `IOError.NotFound`,
and a non-directory parent returns `IOError.NotDirectory`. Resolution needs
search permission on the root and on each directory below it that the path
goes through, and never read permission. Missing search permission on any
of them returns `IOError.PermissionDenied`, as does a listener whose parent
directory does not permit writing. A deleted root returns
`IOError.CapabilityDenied`.

On a revoked originating grant, `NetAccept`, `NetReceive`, `NetSend`,
`NetShutdown` and `NetLocalAddress` return the delivered FS/Net
resource-token carrier `ResourceHostIO IOError.Revoked` before any
guarded host leaf. They are not Process host operations (§62 §4.1).
After unification, their successor projection is
`ResourceError.Revoked`; it is not a current checked constructor or a
thirteenth member of the present `ResourceError` family. Bracket
settlement still uses `ResourceRelease`. The
`a : Auth` argument and `HostIO a` are the existing authority-indexed
carrier; Net-class
membership is checked on the decoded address at admission, not
inferred from a string or from the effect row alone.

The checked wrappers for the seven stream host operations, and `close_socket`,
declare `visits [Net]`; the existing §36 §1.4 escape check rejects a caller
without `Net` in its row. Acquiring a
listener or connected stream also takes `Cap a`, and acceptance is
confined to an already-held listener. A listener bound to IPv4 or IPv6
port zero reports its OS-assigned port through `socket_local_address`;
a Unix listener reports the validated address it was acquired with,
not the host-internal pinned descriptor spelling. For a stream accepted
from a Unix listener, `socket_local_address` returns that listener's
validated address. Peer-address readback is not part of this slice. Each
bracket settles
its acquired resource via the existing `ResourceRelease`, even when
the body returns an error; the bracket's result retains the existing
four-way body/release distinction. A Unix pathname created by bind is
**not** unlinked on release: deleting it is a separate FS act. Listener
and stream resources are opaque and expose no raw descriptor. The
backend uses blocking stream sockets, with no implicit `SO_REUSEADDR`
or other option; the only options are §1.13.2's typed families, set
by an explicit call or acquisition. A connection failure closes the
newly created socket before returning the error.

`close_socket` is exposed by `Capability.Net.Stream` next to
`shutdown_socket`. It uses the existing `ResourceRelease` for a
`SocketStream`, not a new Net host operation, and runs on the checked
interpreter and native lanes. The first close succeeds and releases the
descriptor inside the bracket body, so the peer can read `ReadEof` before
the bracket settles, after any queued bytes. The close is non-idempotent:
it invalidates every copy of that stream resource. A repeated close or a
later admitted use of the closed stream returns `Closed`. An admitted use
here is one that reaches host stream validation. As in §1.7.1, receive
window checks come first: a negative start or length, or a start beyond
capacity, returns `InvalidBounds` before resource resolution. An admitted
window with zero effective length still returns `Ok ReadEof` (or
`Ok (Completed ReadEof)` for `receive_socket_nonblocking`, §1.13.4), even
after close, without a host call or Net event.

The bracket still owns settlement and treats the already-closed stream as
settled, so an otherwise successful body ends with `ResourceBracketOk`, not
a release error. The public `release` operation remains restricted to
`FsHandle`.

`receive_socket` and `send_socket` have their own `Net` operation
identities rather than reusing the Process-labelled
`ResourceStreamRead`/`ResourceStreamWrite` codes. They reuse those
operations' buffer bounds, replies and progress partition (§1.7.2).
Receive with a zero effective bound or a host zero result yields
`ReadProgress.ReadEof`; positive progress returns exactly the live
span and count, never more than the admitted `BufferWindow`. Send
returns `WriteProgress.Wrote` with a positive count not exceeding the
admitted `BufferSpan`; a short send leaves the remainder to the
caller, while a zero send yields `NoProgress`. Sending on a closed
peer returns `ResourceHostIO IOError.BrokenPipe` without SIGPIPE
terminating Ken (`MSG_NOSIGNAL`). After `ShutdownWrite` and queued
bytes have been received, the peer sees `ReadEof`; `ShutdownRead` and
`ShutdownBoth` choose their corresponding directions. `withBuffer`
still carries `[FS]`, so a socket client acquiring its own buffer
needs the combined `[FS, Net]` row, even though the transfer itself
carries only `[Net]`.

Every listener, outbound stream and accepted stream descriptor is
created with close-on-exec (`SOCK_CLOEXEC` or `accept4` with that flag),
without a descriptor-inheritance window. An exec'd PX10 child sees
none of those sockets; PX10's independent closefrom step is not a
substitute for the close-on-exec property on each descriptor.

`Capability.System.Error` keeps its canonical `IOError` family and
extends the existing operation and resource sums, without a parallel
socket-error family:

```ken
pub data SocketOperation = ListenSocket | AcceptSocket | ConnectSocket
  | ReceiveSocket | SendSocket | ShutdownSocket | LocalSocketAddress
  | CloseSocket | BindSocket | SetSocketOption | GetSocketOption
  | ResolveName
pub data Operation = FilesystemOp FileOperation
  | ProcessOp ProcessOperation | SocketOp SocketOperation
  | ReadinessOp ReadinessOperation
pub data ResourceRef = FilesystemResource (Option Bytes)
  | ProcessResource (Option Bytes) | SocketResource (Option SocketAddress)
  | ReadinessResource

pub fn socket_error_to_system
    (operation : SocketOperation) (address : Option SocketAddress)
    (cause : IOError) : SystemError =
  MkSystemError (SocketOp operation) (SocketResource address)
    cause NoSafeContext
```

The operation identity distinguishes the seven stream operations, the
datagram bind of §1.13.1 (`BindSocket`), the option set and get of
§1.13.2 (`SetSocketOption` and `GetSocketOption`), §1.13.3's name
resolution (`ResolveName`, last in the sum) and resource closure;
`LocalSocketAddress`, `SetSocketOption`, `GetSocketOption` and
`ResolveName` are idempotent, while the other socket operations,
including close, are non-idempotent for retry classification. The
address is carried when known, never a raw fd;
accepted peers need not disclose their remote address. Only a
`ResourceHostIO` cause lifts into this envelope. `Closed`,
`ResourceKindMismatch` and `InvalidBounds` remain resource errors.
Connecting to an absent Unix pathname returns `IOError.NotFound` and
lifts with `SocketOp ConnectSocket` and `SocketResource (Some address)`;
connect to an existing endpoint refusing the connection maps
`ECONNREFUSED` to `IOError.Other 111`. `EADDRINUSE`, `ECONNRESET` and
`ENOTCONN` map to `IOError.Other 98`, `Other 104` and `Other 107`.
No new `IOError` constructor or trust-bearing rule is introduced.

The seven stream host operations are `NetListen`, `NetAccept`,
`NetConnect`, `NetReceive`, `NetSend`, `NetShutdown` and
`NetLocalAddress`. Their host-family codes are `0x0701` through `0x0707`
in that order; the four datagram operations of §1.13.1 follow at
`0x0708` through `0x070B`, and the three option-family operations of
§1.13.2 at `0x070C` through `0x070E`. The separate nonblocking stream
and datagram operations of §1.13.4 continue the `Net` codes at `0x070F`
through `0x0713`.
`ResourceKind.SocketListener` and `ResourceKind.SocketStream` are new
opaque resource kinds; resource release uses the existing operation.
All seven stream operations are `NativeTested` and execute on both the
interpreter and native lanes. A declared Net grant no longer triggers a
native-build refusal. Per-call nonblocking operations are specified in
§1.13.4; they do not introduce a resource-level nonblocking mode.
A system resolver source (§1.13.3) and abstract Unix names remain
subsequent work. Bracketed readiness sets are specified in §1.16.
No new kernel rule or trusted postulate is authorized. Any required trust
growth is an operator stop.

#### 1.13.1 Typed datagram sockets (PX11-DATAGRAM-SOCKETS)

> **Status: specified; datagram-socket native parity is PX11 Inc B.** The
> four datagram operations are `NativeTested`: they execute on the checked
> interpreter and native lanes. A declared `Net` grant no longer refuses a
> native build. No seed execution, official conformance, CI, publication,
> landing or trusted-base measurement is claimed by this Spec addition.

A datagram socket binds to a typed `SocketAddress`, sends one bounded
datagram to a typed peer, and receives one datagram together with its
sender's address. It reuses §1.13's `SocketAddress` identity and smart
constructors, `Net` classes, FS-root rule and bracket release. The
`Capability.Net.Datagram` home re-exports `SocketAddress`, `socket_ipv4`,
`socket_ipv6` and `socket_unix_path`, and provides the operations below.
`ResourceKind` gains the opaque scoped case `ResourceKind.SocketDatagram`.
The contract shapes are:

```ken
pub data DatagramFit = WholeDatagram | TruncatedDatagram
export WholeDatagram, TruncatedDatagram
pub data DatagramReceipt = EmptyDatagram (Option SocketAddress)
  | ReceivedDatagram BufferSpan TransferCount DatagramFit (Option SocketAddress)
export EmptyDatagram, ReceivedDatagram

proc with_datagram_socket (a : Auth) (e : Type) (r : Type)
    (cap : Cap a) (address : SocketAddress)
    (body : Resource ResourceKind.SocketDatagram
      -> HostIO a (ResourceBodyResult e r))
  : HostIO a (Result ResourceError (ResourceBracketResult e r)) visits [Net]
proc send_datagram (a : Auth) (socket : Resource ResourceKind.SocketDatagram)
    (peer : SocketAddress) (buffer : BufferHandle) (span : BufferSpan)
  : HostIO a (Result ResourceError Unit) visits [Net]
proc receive_datagram (a : Auth) (socket : Resource ResourceKind.SocketDatagram)
    (buffer : BufferHandle) (window : BufferWindow)
  : HostIO a (Result ResourceError DatagramReceipt) visits [Net]
proc datagram_local_address (a : Auth)
    (socket : Resource ResourceKind.SocketDatagram)
  : HostIO a (Result ResourceError SocketAddress) visits [Net]
```

The four host operations are `NetDatagramBind`, `NetDatagramSendTo`,
`NetDatagramReceiveFrom` and `NetDatagramLocalAddress`, with host-family
codes `0x0708` through `0x070B` in that order. They are carried on the
existing FSOp carrier under the `Net` row label, as the stream operations
are. All four declare `visits [Net]`. Release is the existing
`ResourceRelease`. A separate local-address operation exists because an
IPv4 or IPv6 socket bound to port zero can learn its port only by readback,
and widening `SocketTarget` or `NetLocalAddress` would change a stream
operation.

**Bind.** `with_datagram_socket` is the only datagram acquisition, so every
`Resource ResourceKind.SocketDatagram` is bound; there is no datagram
connect and no unbound or unconnected receive state, and no typed error
for one is added. Bind takes `Cap a` and checks the address's `Net` class
exactly as `NetListen` does: `Loopback`, `Inet` and `Unix`, where a `Unix`
declaration also needs `FS FullAccess`. An address outside the held class is
`ResourceHostIO IOError.CapabilityDenied`, and a revoked grant is
`ResourceHostIO IOError.Revoked`, both before any socket syscall. A Unix
path is resolved by §1.13's rules with the same errors: outside the root,
a `..` component or a symbolic link at any component is `CapabilityDenied`;
an empty or final-dot name is `InvalidInput`; a missing parent is
`NotFound`; a non-directory parent is `NotDirectory`. A refused bind leaves
no inode. The socket is `SOCK_DGRAM | SOCK_CLOEXEC`, blocking, with no
option set; a failure after `socket()` closes it. The resource retains the
originating grant's provenance, and release does not unlink the pathname.

A datagram Unix bind uses the spelling
`/proc/<pid>/fd/<parent fd>/<leaf>`, with the pid as `/proc` names this
process, not `/proc/self/...`, so the name the kernel records is unique
among live processes. The leaf is at most 79 bytes: the prefix takes at
most 28 of the 107 `sun_path` bytes (six for `/proc/`, seven pid digits,
four for `/fd/`, ten descriptor digits and a slash). A longer leaf is
`IOError.InvalidInput`. The socket keeps its pinned parent directory open
until release, so the descriptor number inside a live socket's name cannot
be reused by another live bind in the same process.

**Send.** `send_datagram` takes no `Cap`; the peer is admitted against the
socket's retained grant. An IP peer outside the held class is
`CapabilityDenied`, and a revoked grant is `Revoked`. A Unix peer is
admitted by the stream connect rule: §1.13's root resolution and symlink
refusal, then the leaf is pinned `O_PATH | O_NOFOLLOW` and the datagram is
sent to that pinned descriptor's `/proc/self/fd` spelling, which is the
destination only and is never observable. A peer whose family differs
from the socket's bound family is `IOError.InvalidInput`. A datagram is
atomic: the whole effective span is sent as one datagram or an error is
returned, so the result is `Unit`, not `WriteProgress`. The payload
maximum is 65507 bytes for every family, the IPv4 UDP maximum applied
uniformly; a larger effective span is `IOError.InvalidInput`. An empty
effective span is `ResourceError.InvalidBounds` by the shared buffer
check; sending an empty datagram is outside this slice. Every refusal in
this paragraph precedes any syscall. The send uses `MSG_NOSIGNAL`; other
OS failures map through the host's canonical identity mapping to
`IOError.Other errno`, as for streams.

**Receive.** `receive_datagram` blocks for one datagram, received with
`recvfrom` and `MSG_TRUNC` so the host learns its true length. The
delivered bytes are the prefix that fits the effective window, returned
as `ReceivedDatagram` with the live span and `TransferCount` (delivered,
effective). Its fit is `TruncatedDatagram` exactly when the true length
exceeds the effective window, and `WholeDatagram` otherwise; the kernel
discards the excess. Truncation is a typed field of a successful receipt,
not an error, because the datagram was consumed and its prefix delivered.
A received zero-length datagram is `EmptyDatagram` with its sender. A zero
effective window is `ResourceError.InvalidBounds` without a host call; it
cannot be `ReadEof`, because a datagram socket has no end of stream.
See §1.13.4 for the separate nonblocking receive and §1.16 for
readiness. This operation remains blocking.

**Local address.** `datagram_local_address` returns the OS-assigned port
for an IP bind to port zero, and for a Unix socket the validated address
it was bound with.

**Sender identity.** An IPv4 sender is `Some` of its address and port. An
IPv6 sender is `Some` with its flowinfo dropped, because flowinfo is not
part of the address identity; a sender with a nonzero scope ID is `None`,
because this slice's `SocketAddress` has no scope. For Unix, the host keeps
a per-process table from each live datagram socket's exact kernel-recorded
name to the validated `SocketAddress` it was bound with. An entry is added
at bind. At release, its name enters a per-process record of released
names. The record keys each released name to the one validated address
every release of that name carried, or marks the name conflicting once
two releases of it carried different validated addresses. A received Unix
sender name equal to a live entry is reported as that validated address
only when the name has no released record or its record carries that
same address. The record lasts for the process lifetime: a datagram a
released bind sent can stay queued at a live receiver for as long as that
receiver lives, so forgetting a name could attribute it to a later bind.
Its memory grows by one entry per distinct released name, holding the
name and at most one validated address; releasing a name again under the
same address adds nothing. Release and receive consult it by name, not
by scanning it. A later bind can record the same name as a released
one, because it can reuse the released bind's parent descriptor number
with the same leaf. A datagram queued before the release still carries
that name, and the host cannot tell the two senders apart. Otherwise a
sender name that validates as a `SocketAddress` Unix path (absolute, 2–107
bytes, no zero byte) is reported as that path. A kernel-recorded `/proc`
spelling reported this way names no sender a reply can reach: its
descriptor component is a symbolic link, so Unix admission refuses a send
to it with `CapabilityDenied`. The cost of this rule: a live socket whose
name a released bind with a different validated address recorded earlier
in the process is reported by its kernel-recorded spelling for its
lifetime. An unnamed sender, an abstract name or a
name that does not validate is `None`.

The residual: a Unix `SocketAddress` names a filesystem path, not a
socket, and the host does not track a path after bind. A reported Unix
sender names the path at which the sending socket was bound. It is either a
table entry's validated address or the kernel-recorded name as spelled.
This includes another process that binds the unlinked location of a live
entry through this process's `/proc` spelling: its datagrams are reported
by this socket's validated address, which names the same location. A later
FS act can change what that path reaches. Suppose the sender's socket file
is unlinked, or a directory on its path is renamed or replaced, and the
path is then bound again, by this process or another, while the sender is
live or after its release. A reply sent to the reported address then
reaches the socket that holds the path when the reply is sent, not the
sender. Apart from such later FS acts, a reported Unix sender always names
the path at which the sending socket was bound.

**Kinds and errors.** A stream or listener resource passed where a
datagram resource is required is excluded statically by the kind index; at
the host it is the existing `ResourceKindMismatch`, and a released socket
is the existing `Closed`. `Capability.System.Error`'s `SocketOperation`
gains one constructor, `BindSocket`, last in both the data declaration and
the export list, and non-idempotent. Send, receive, local address and close
reuse `SendSocket`, `ReceiveSocket`, `LocalSocketAddress` (idempotent) and
`CloseSocket`. `SocketResource` carries the bound address for bind,
receive and local address, and the peer for send. No new `IOError`
constructor is added.

**Native parity.** The four datagram operations, with codes 1800–1803,
are `NativeTested` on the checked interpreter and native lanes. The
previous represented-unavailable `N0001` refusal no longer applies. No
new kernel rule or trusted postulate is authorized.

#### 1.13.2 Typed socket option families (PX11-SOCKET-OPTION-FAMILIES)

> **Status: specified; socket-option native parity is PX11 Inc A.** The
> three option-family operations are `NativeTested`: they execute on the
> checked interpreter and native lanes. A declared `Net` grant no longer
> refuses a native build. No seed execution, official conformance, CI,
> publication, landing or trusted-base measurement is claimed by this Spec
> addition.

A socket option is a member of a closed, typed family; there is no integer
`(level, optname)` form anywhere in the surface. Two options are settable
and readable, and one is a bind-time property given by its own listener
acquisition:

- `NoDelay` (`TCP_NODELAY`): a `Bool` on an IPv4 or IPv6
  `Resource ResourceKind.SocketStream`, outbound or accepted. Its client
  need is interactive request and response latency (Nagle's algorithm).
- `KeepAlive` (`SO_KEEPALIVE`): a `Bool` on an IPv4 or IPv6
  `Resource ResourceKind.SocketStream` only. Its client need is detecting a
  dead network peer on an idle connection. It is refused on a Unix stream
  even though Linux accepts it there: a Unix peer's death is reported by
  the kernel without probes, so a readback of `True` would claim liveness
  probing that does not exist.
- Address reuse (`SO_REUSEADDR`): a bind-time property of an IPv4 or IPv6
  listener, acquired with `with_reusable_socket_listener`. Its client need
  is a server restarting onto its own port while earlier connections sit in
  `TIME_WAIT`. It is not a member of the settable family and has no
  readback: whether a listener reuses its address is fixed by which
  acquisition the program called, so a readback would only echo that.

Address reuse is an acquisition, not a settable option, because Linux
rebinds a port held in `TIME_WAIT` only when both the socket that left
`TIME_WAIT` and the rebinding socket carry `SO_REUSEADDR`, and the
rebinding socket needs it before `bind()`. Every listener resource is
already bound and listening when its body first sees it, so a set
operation on a listener could never make that listener's own bind
succeed. A datagram socket has no option family in this slice: no client
need is named (broadcast and multicast are out of scope) and UDP has no
`TIME_WAIT`.

The `Capability.Net.Option` home publishes these identities, in this
export order, and re-exports nothing; a client imports `SocketAddress` and
its smart constructors from `Capability.Net.Stream`. The contract shapes
are:

```ken
pub data StreamOption = NoDelay | KeepAlive
export NoDelay, KeepAlive

proc with_reusable_socket_listener (a : Auth) (e : Type) (r : Type)
    (cap : Cap a) (address : SocketAddress)
    (body : Resource ResourceKind.SocketListener
      -> HostIO a (ResourceBodyResult e r))
  : HostIO a (Result ResourceError (ResourceBracketResult e r)) visits [Net]
proc set_stream_option (a : Auth) (stream : Resource ResourceKind.SocketStream)
    (option : StreamOption) (enabled : Bool)
  : HostIO a (Result ResourceError Unit) visits [Net]
proc stream_option (a : Auth) (stream : Resource ResourceKind.SocketStream)
    (option : StreamOption)
  : HostIO a (Result ResourceError Bool) visits [Net]
```

The two settable families share both their resource kind and their value
type, so they are one operation pair over the closed `StreamOption` sum. A
later family with a different kind or value type gets its own typed pair,
not a wider sum. The target is the stream resource itself, not a sum over
listener, stream and datagram: every listener and datagram member of such
a sum would be a call that can only refuse. An option call on a listener
or a datagram socket is therefore excluded by type.

The three host operations are `NetListenReusable`, `NetStreamOptionSet`
and `NetStreamOptionGet`, with host-family codes `0x070C` through `0x070E`
in that order. They are carried on the existing FSOp carrier under the
`Net` row label, and all three declare `visits [Net]`. The option's wire
code is 0 for `NoDelay` and 1 for `KeepAlive`; a code above 1 is
`ResourceHostIO IOError.InvalidInput` before any syscall, as a shutdown
direction above 2 is.

**Reusable listener.** `with_reusable_socket_listener` is
`with_socket_listener` with `SO_REUSEADDR` set to 1 after `socket()` and
before `bind()`. Everything else is identical: the address's `Net` class,
the revoked-grant check, the bracket and its release, close-on-exec and
the `SOMAXCONN` backlog. A Unix address is `ResourceHostIO
IOError.InvalidInput` after the `Net` grant is admitted and before any
syscall, including root resolution, so a refused Unix listen leaves no
inode; `SO_REUSEADDR` has no bind effect on a Unix socket. A reusable
listener rebinds a port held by a closed connection only when that
connection was accepted from a reusable listener, and it never rebinds a
live listener's port. Address in use remains `IOError.Other 98`.
`with_socket_listener` is unchanged and still sets no option.

**Set and get.** `set_stream_option` sets the option to `enabled` (1 or 0).
`stream_option` reads the kernel's value with `getsockopt` and returns
`True` exactly when it is nonzero; it is never a host-cached copy of the
last set. A fresh stream reads `False` for both options. On a Unix stream
either option, set or get, is `ResourceHostIO IOError.InvalidInput` before
any syscall. A released stream is the existing `Closed`, and a wrong kind
at the host is the existing `ResourceKindMismatch`, which checked Ken
excludes statically. On a revoked originating grant, set and get return
`ResourceHostIO IOError.Revoked` before any guarded host leaf, as the
stream operations do. Other OS failures map through the host's canonical
identity mapping, as for streams: if a host call returns `ENOTSUP`, it maps
to `IOError.Unsupported`; an errno with no named identity maps to
`IOError.Other errno`.

**Family record.** Each listener and stream resource records whether it
is IP or Unix. The record is set at acquisition from the checked address
for `NetListen`, `NetListenReusable` and `NetConnect`, and an accepted
stream copies its listener's record. The option fit check reads only that
record and never the descriptor.

**Errors.** `Capability.System.Error`'s `SocketOperation` gains
`SetSocketOption` and `GetSocketOption`, appended after `BindSocket` in
both the data declaration and the export list. Both are idempotent:
repeating a set to the same value leaves the same state.
`with_reusable_socket_listener` reuses `ListenSocket`. No new `IOError`
constructor is added.

**Native parity.** The three option-family operations, with codes
1804–1806, are `NativeTested` on the checked interpreter and native lanes.
The previous represented-unavailable `N0001` refusal no longer applies.
No new kernel rule, trusted postulate or host facility is authorized;
`setsockopt` and `getsockopt` ride the existing socket facilities.

#### 1.13.3 Injected name resolver (PX11-INJECTED-RESOLVER)

> **Status: specified; `NativeTested` on the checked interpreter and native
> lanes (PX11-NATIVE-RESOLVER-PARITY).** No seed execution, official
> conformance, CI, publication, landing or trusted-base measurement is claimed
> by this Spec addition.

A program turns a host name into socket addresses only through a resolver
its manifest declares. Resolution is a service boundary, not a syscall, so
the resolver has its own capability family and row label, `Resolve`,
separate from `Net`. The declaration names the resolver's trust source:

```ken
program capabilities FS ReadOnly, Net Loopback, Resolve Table "./hosts.table"
```

`Table` is the only source in this slice. Its path takes the FS-root
declared forms (absolute, `./` or `~/`), resolved against the
execution-start cwd and home directory. Any other source word is refused at
parse time. `Resolve` needs no `Net` class and no particular FS authority:
the runner reads the table, and the program never does. The runner mints
the resolver onto the existing `Cap a`, as it mints `Net` classes. A
program whose row performs `Resolve` without declaring it is refused at
admission, before `main`.

**Grant time.** When the runner mints the capability, it reads the table
file once and fixes its parsed contents, or its load failure, for the run.
Later changes to the file are never seen. A native artifact's starter reads the
table at the same point, when it mints the root capability before `main`, from
the declared spelling its entrypoint plan binds. A program can name any readable
file, including a host's hosts file. It then gets a snapshot taken at grant
time, not a system resolver.

**Table format.** The file is at most 65536 bytes, split into lines on LF.
A `#` starts a comment that runs to the end of its line. Fields are
separated by one or more space or tab bytes, and a line with no fields is
skipped. Every other line is an address followed by one or more names. An
address is an IPv4 dotted quad of four decimal octets 0–255 without leading
zeros, or an IPv6 address in RFC 4291 §2.2 text form without a zone index
or prefix length. A name is 1–253 bytes of ASCII letters, digits, `.`, `-`
and `_`. A table with any line outside these rules, or a larger file, fails
to load as a whole.

The `Capability.Net.Resolve` home publishes one operation and re-exports
nothing:

```ken
proc resolve_name (a : Auth) (cap : Cap a) (name : Bytes) (port : UInt16)
  : HostIO a (Result ResourceError (List SocketAddress)) visits [Resolve]
```

**Resolution.** Names compare ASCII case-insensitively, with no other
normalisation. The answer lists, in file order, the address of every line
that carries the name in any position, once per line, each with the
requested port. An IPv6 answer has zero scope and flowinfo. No answer is a
Unix address. These are checked in order:

1. A revoked originating grant returns `ResourceHostIO IOError.Revoked`.
2. A capability without a resolver grant returns
   `ResourceHostIO IOError.CapabilityDenied`.
3. A name outside the name rule returns
   `ResourceHostIO IOError.InvalidInput`.
4. A table that failed to load returns its fixed failure. A file the
   runner could not read gives that read's I/O identity. A malformed or
   oversized file gives `InvalidInput`.
5. A name the table does not carry returns
   `ResourceHostIO IOError.NotFound`.
6. Otherwise the result is the non-empty list.

Resolution creates no socket and makes no network request.

The host operation is `ResolveName`, with host-family code `0x0801`, the
first operation of the `Resolve` family. It is carried on the existing FSOp
carrier under the `Resolve` row label, as the `Process` and `Net`
operations are. `Capability.System.Error`'s `SocketOperation` gains
`ResolveName`, last in both the data declaration and the export list, and
idempotent. Its envelope carries `SocketResource None`. No new `IOError`
constructor is added.

**Native parity.** A native build of a program that calls `resolve_name`
succeeds. Its artifact answers as the interpreter does, with the same addresses
in the same order, each with the requested port, and the same result for checks
1 to 6. The previous represented-unavailable `N0001` refusal no longer applies.
The native reply carries the answer as a count-prefixed list of IPv4 and IPv6
addresses. No new kernel rule, trusted postulate or host facility is authorized.
A program that only declares `Resolve` still builds and runs natively, and its
starter still reads the table once.

A system source, a host resolver library or a live name server, is
subsequent work, because its answers cannot be fixed at grant time or
pinned without live DNS. No new kernel rule, trusted postulate or host
facility is authorized.

#### 1.13.4 Per-call nonblocking sockets (PX12-NONBLOCKING Inc A)

> **Status: contract specified for host, interpreter and native lanes.**
> Architect AC-0 `evt_2as5012690knp` reports scratch Linux socket probes
> and a checked outcome/bracket composition on base `ca20ff477`. These
> are not evidence of an assembled candidate, official seed execution,
> CI, landing or a measured trusted-base delta. Readiness modes and
> re-arm are not part of this increment.

`Nonblocking` is a scoped, checked prelude family (§30 §4). Both
`Capability.Net.Stream` and `Capability.Net.Datagram` re-export the same
identity and its two constructors, `Nonblocking.Completed` and
`Nonblocking.WouldBlock`. The new procedures require their respective
package imports in Strict isolated source. The first three have the
`Capability.Net.Stream` home and the last two the
`Capability.Net.Datagram` home:

```ken
data Nonblocking a = Completed a | WouldBlock

proc receive_socket_nonblocking (a : Auth) (stream : Resource ResourceKind.SocketStream)
    (buffer : BufferHandle) (window : BufferWindow)
  : HostIO a (Result ResourceError (Nonblocking ReadProgress)) visits [Net]
proc send_socket_nonblocking (a : Auth) (stream : Resource ResourceKind.SocketStream)
    (buffer : BufferHandle) (span : BufferSpan)
  : HostIO a (Result ResourceError (Nonblocking WriteProgress)) visits [Net]
proc with_socket_accept_nonblocking (a : Auth) (e : Type) (r : Type)
    (listener : Resource ResourceKind.SocketListener)
    (body : Resource ResourceKind.SocketStream -> HostIO a (ResourceBodyResult e r))
  : HostIO a (Result ResourceError (Nonblocking (ResourceBracketResult e r))) visits [Net]
proc send_datagram_nonblocking (a : Auth) (socket : Resource ResourceKind.SocketDatagram)
    (peer : SocketAddress) (buffer : BufferHandle) (span : BufferSpan)
  : HostIO a (Result ResourceError (Nonblocking Unit)) visits [Net]
proc receive_datagram_nonblocking (a : Auth) (socket : Resource ResourceKind.SocketDatagram)
    (buffer : BufferHandle) (window : BufferWindow)
  : HostIO a (Result ResourceError (Nonblocking DatagramReceipt)) visits [Net]
```

Each procedure has the authority and operands of its blocking counterpart:
`receive_socket`, `send_socket`, `with_socket_accept`, `send_datagram` or
`receive_datagram`, respectively. Each uses the existing FSOp carrier
under `Net`, with no new capability. Nonblocking applies only to the
one transfer or accept, not to the resource or the bracket body. On the
same resource the existing blocking operations still block as before.
No existing operation, code or wire encoding changes. Connect remains
blocking.

**Admission and outcomes.** Apply the counterpart's resource admission,
kind, retained-grant and revocation checks, Net-class and peer admission,
buffer bounds and provenance checks, and, where applicable, the 65507-byte
payload cap and family-match check before the transfer. The same refusal
has the same error and cannot yield `WouldBlock`. For a host result the
counterpart would return as `Ok v`, return `Ok (Nonblocking.Completed v)`
(with the checked type argument). Return `Ok` of `Nonblocking.WouldBlock`
when the one transfer or accept syscall fails with raw `EAGAIN` or
`EWOULDBLOCK` and, for accept, restoration of the listener flags succeeds.
Decide this in the leaf from the raw errno, before
`io_error_identity_v1`; never infer it from `IOError.Other 11`. Map other
errors as in the counterpart. `WouldBlock` transfers no bytes, sends no
datagram and accepts no connection. Reissuing the same call is permitted,
subject to ordinary admission again; for example, a client can reissue
after a readiness report. `WouldBlock` is neither a §1.7.2 progress case
nor an error identity, has no `error_transience` or retry classification,
and never lifts into `SystemError`. Actual I/O errors reuse `AcceptSocket`,
`ReceiveSocket` or `SendSocket` with their existing resource context and
idempotence. No `IOError` or `SocketOperation` case is added.

**Transfers and buffer windows.** Stream receive uses `recv` with
`MSG_DONTWAIT`; stream send uses `send` with `MSG_NOSIGNAL | MSG_DONTWAIT`.
Datagram send uses `sendto` with `MSG_NOSIGNAL | MSG_DONTWAIT`, including
§1.13.1's pinned-peer path for Unix. Datagram receive uses `recvfrom` with
`MSG_TRUNC | MSG_DONTWAIT`, preserving the counterpart's truncation and
sender rules. For a dispatched receive, the host clears the buffer's live
window before calling the syscall, as for the blocking counterpart.
`WouldBlock` installs no new window. The stream wrapper's zero effective
receive window still short-circuits: it returns `Completed ReadEof`
without a host call or Net event. A host stream receive result of zero
also gives `Completed ReadEof`; positive progress gives `Completed` of
the counterpart's `ReadSome` span and count. A zero effective datagram
window is still `InvalidBounds` without a call. A received empty datagram
is `Completed` of `EmptyDatagram` with its sender, not `WouldBlock`.
An empty effective send span stays subject to the counterpart's bounds
check. A host stream send of zero is still `NoProgress`, not `Completed`
or `WouldBlock`; a positive short send gives `Completed (Wrote n)` and
leaves the remainder to the caller. An admitted datagram send transfers
the whole datagram atomically and gives `Completed Unit`, or returns
`WouldBlock` or an error, never short progress.

**Accept and settlement.** Admit the listener and require `accept4` as
in blocking accept. The host reads the listener's file status flags,
sets `O_NONBLOCK` for one `accept4` with `SOCK_CLOEXEC`, then restores the
saved flags before returning, regardless of the accept result. The
listener descriptor is uniquely owned, close-on-exec and never duplicated;
the executor is single-threaded, so no other observer sees the temporary
flag. The accepted descriptor is itself blocking and close-on-exec.
A failure to read or set flags is an I/O error, not `WouldBlock`. A
failure to restore the flags takes precedence over the accept result:
report the restore error and close any descriptor acquired by that call
without minting a resource. This is a residual: if restoration failed on
a live owned listener, it could remain nonblocking and a later blocking
accept could report `IOError.Other 11`. There is no further recovery here.

On `WouldBlock`, the host records only `[(Target, listener)]`, mints no
stream, runs no body and emits no stream release. On completion, the
acquisition binds the accepted `SocketStream` at role `File`, and the
`Completed` arm of `with_socket_accept_nonblocking` runs the body and
settles the stream via `ResourceRelease`, as the blocking accept does.
Wrap a successful settlement's
`ResourceBracketResult` in `Completed`, preserving its body and release
cases; a settlement `Err` stays `Err`. The exported lifetime plan for
that stream is bound at `NetAcceptNonblocking`, role `File`; the listener
still requires its own acquisition. The new transfer operations are uses
of the same acquired stream or datagram and buffer, not acquisitions or
new resource-binding roles.

**Host and checked replies.** Append the new `HostOpV1` operations after
`ReadinessWait` in the following order. The request shapes reuse the
corresponding blocking operands. `FileBufferSpan` carries the span origin
alongside the socket and target buffer. The `NetSendNonblocking` row
lists that origin explicitly as a request operand; it is not a second
field in the wire encoding.

| Host operation | Code (decimal) | Wire request tag | Resource inputs | Request operands | Completed reply |
|---|---|---|---|---|---|
| `NetAcceptNonblocking` | `0x070F` (1807) | 64 | `Target(listener)` | none | `ResourceAcquired` (`SocketStream`) |
| `NetReceiveNonblocking` | `0x0710` (1808) | 65 | `FileBuffer` | `buffer_start`, `length` | `ReadProgress` |
| `NetSendNonblocking` | `0x0711` (1809) | 66 | `FileBufferSpan` | `buffer_start`, `length`, span origin | `WriteProgress` |
| `NetDatagramSendToNonblocking` | `0x0712` (1810) | 67 | `FileBufferSpan` | `buffer_start`, `length`, `peer` | `Unit` |
| `NetDatagramReceiveFromNonblocking` | `0x0713` (1811) | 68 | `FileBuffer` | `buffer_start`, `length` | `DatagramReceipt` |

The successful wire reply uses the counterpart's existing reply variant
on completion, or the new nullary `CanonicalReplyV1::WouldBlock` at the
next free reply tag, 21. The reply shape check admits that variant only
for these five operations. Append the checked `FSOp` constructors after
`PrivateReadinessWait`, in the same order, with the counterpart operands
and corresponding `fs_resp` entries:

| Private constructor | `fs_resp` |
|---|---|
| `PrivateNetAcceptNonblocking` | `Result ResourceError (Nonblocking (Resource ResourceKind.SocketStream))` |
| `PrivateNetReceiveNonblocking` | `Result ResourceError (Nonblocking ReadProgress)` |
| `PrivateNetSendNonblocking` | `Result ResourceError (Nonblocking WriteProgress)` |
| `PrivateNetDatagramSendToNonblocking` | `Result ResourceError (Nonblocking Unit)` |
| `PrivateNetDatagramReceiveFromNonblocking` | `Result ResourceError (Nonblocking DatagramReceipt)` |

The interpreter reifies the nullary reply as `Ok` of
`Nonblocking.WouldBlock X`, and a valid completed reply as `Ok` of
`Nonblocking.Completed X v`, using the checked prelude constructor IDs in
`[Completed, WouldBlock]` order, not lookup by name. `X` is the respective
`fs_resp` payload inside `Nonblocking`. These constructors are registered
beside `ReadProgress` before `FSOp` and `fs_resp`; the operation
constructors remain private.

**Native lane and integration.** These host operations are nonambient
and `NativeTested`. Each C ABI request reuses its blocking counterpart's
record and decodes to its own nonblocking request. The completed reply
uses the counterpart's reply tag; `WouldBlock` has reply tag 14 with a
zero detail word. The native decoder admits those two tags and the two
error tags, checks a payload only under the completed tag, and builds
`Nonblocking.Completed` or `Nonblocking.WouldBlock` under `Ok` from the
checked constructor IDs. A native program reports the same outcomes as
the checked interpreter.

As in §1.16.4, deliver the host operations, checked surface and package
homes together. Reconcile the op and lane inventories, shape and wire
codecs, C ABI catalog and probe, lifetime plans, checked ID inventories,
positionally zipped `FSOp` names and fields, `fs_resp`, the private hide
list, and Strict homes. Derive the inventories rather than adding literal
operation or resource-kind count pins. No new kernel rule, trusted
postulate, resource kind or readiness mode is authorized.

### 1.14 Bracketed directory batches (ABI-S2)

> **ABI-S2 status: contract specified.** Architect AC-0 `evt_1d1tqakxsz753`
> and its amendment `evt_1gs7gppsm39mj` are based on `5bc385c1c`.
> The Architect reported the exact-base retirement sweep and found that
> public `withResource` forwards its mode to `PrivateFsOpen` and passes a
> raw `FsHandle` to its body. The amendment therefore replaces the proposed
> mode extension with a private acquisition and uses the existing host
> rights check as a second boundary. This is design evidence, not an
> assembled run, official conformance, CI or landing.

#### 1.14.1 Acquisition and isolation

`withDirectory` is an explicit import from `Capability.Filesystem.Authority`.
`readDirectoryBatch` is an explicit import from `Capability.System.IO` beside
`readAt`. Their checked signatures are:

```text
proc withDirectory (a : Auth) (e : Type) (r : Type) (cap : Cap a) (path : Bytes)
  (body : DirectoryHandle -> HostIO a (ResourceBodyResult e r))
  : HostIO a (Result FileError (ResourceBracketResult e r)) visits [FS]

proc readDirectoryBatch (a : Auth) (dir : DirectoryHandle)
  : HostIO a (Result ResourceError DirectoryProgress) visits [FS]
```

`DirectoryHandle` is a scoped floor type wrapping
`Resource ResourceKind.FsHandle`. Its `PrivateDirectoryHandle` constructor
and raw-resource projection are private under both bare and qualified paths.
`withDirectory` is the only source acquisition route. It uses the private
`PrivateFsOpenDirectory` checked operation with the capability and path,
not `withResource`. The after-open step is also private. Acquisition failure
skips the body; success passes the wrapped handle to the body and uses the
existing resource bracket settlement and release rules. Copies refer to the
same acquisition and do not survive settlement as live handles.

Directory acquisition does not change `ResourceOpenMode`, its four
constructors, or the ordinary `FsOpen` ABI. No public mode or other public
selector opens a directory through generic `withResource`. There is no new
`ResourceKind`.

The distinct `FsOpenDirectory` host operation requires `Enumerate` at
`AUTH_READ_ONLY`, and opens the directory under the existing path resolution
and confinement rules. Directory open errors carry
`FileOperation.OpReadDirectory` and `Some path`. In both the interpreter
and native lanes, opening a regular file this way returns
`MkFileError FileOperation.OpReadDirectory (Some path) IOError.NotDirectory`.
The tag comes from the operation, not an open-mode value.

For a target with no named path component, a read or a directory open
reopens the held root handle for reading with `O_DIRECTORY`, and an operation
that only describes the root uses the held handle as it is. Neither resolves
a path component or adds symlink exposure.

The host grants exactly `ENUMERATE` to the directory `FsHandle`. Batch reads
require that right on the held handle; they take no new capability argument.
Independently of source typing, only `FsReadDirectoryBatch` and
`ResourceRelease` may accept `ENUMERATE` alone. The host refuses other
`FsHandle` operations on a directory handle with `ResourceError.RightNotHeld`.
A batch read on any other `FsHandle` refuses with that same error. The
host reports both the required and held rights:

| Operation and handle | Exact host error |
|---|---|
| `FsReadAt` on a directory handle holding only `ENUMERATE` | `RightNotHeld { required: READ, held: ENUMERATE }` |
| `FsReadDirectoryBatch` (the host operation behind `readDirectoryBatch`) on a `Read` handle opened with a capability that lacks the metadata right | `RightNotHeld { required: ENUMERATE, held: READ }` |

No other source operation can advance or reset the directory stream position.

#### 1.14.2 Batches and end

`DirectoryProgress` is a scoped floor family with precisely two public
cases: `DirectoryProgress.DirectoryEntries (List DirEntry)` and
`DirectoryProgress.DirectoryEnd`. `PrivateFsReadDirectoryBatch` is a private
operation on the wrapped raw handle. Its response is
`Result ResourceError DirectoryProgress`.

Both lanes use the same host primitive on the held descriptor. Each
`DirectoryEntries` batch contains the filtered entries from exactly one
kernel `getdents64` fill, of at most 32768 bytes of kernel records. The bound
is on the records in a fill, not the directory's size or an entry count.
The operation omits `.` and `..` and skips fills with no entries left after
filtering. An `ENOENT` when looking up the kind of an entry omits only that
entry. The end-of-fill check still runs after the omission: if the fill is
exhausted and has any retained entries, return that batch before reading
another fill.

Thus a batch has at least one entry. A zero-byte fill yields `DirectoryEnd`,
not an empty entries batch. So does `ENOENT` from reading the directory
itself, as on Linux when the directory has been removed. Other read or
entry-status errors remain errors. End is sticky: once
`readDirectoryBatch` returns `DirectoryEnd`, every later admitted call on
that live handle returns `DirectoryEnd` without consulting the filesystem.
An error is not sticky: it does not mark the stream ended, and a later
admitted call may return entries, `DirectoryEnd`, or an error. Before End,
reading continues at the descriptor's position rather than reopening the
path.

Order is unspecified. If a traversal of an unmodified directory reaches
`DirectoryEnd` without any batch-call errors, its concatenated batches
contain every entry other than `.` and `..` exactly once. After an error,
a retry need not recover entries consumed before the failed call returned.
Entries created or removed during reading may or may not appear.

At the host boundary the batch reply discriminates entries from end
explicitly; a zero count in the entries case or any entries in the end case
is invalid. Native results retain `DIRECTORY_LIST` for the list inside
`DirectoryEntries`, reusing the existing `DirEntry` and `FileKind` carriers.
The end case is nullary. Host failures use the existing `ResourceError`
family, not an end marker.

The whole-list `read_directory` source operation, its `FSOp` constructor
`ReadDirectory`, and the host operation `FsReadDirectory` (`0x0305`) are
retired in this same change. Neither new host operation reuses `0x0305`.
There is no compatibility alias or bounded whole-list replacement.
`FileOperation.OpReadDirectory` remains as the directory-open error tag.

#### 1.14.3 A capability at a directory

`withCapabilityAt` and `withEntryCapabilityAt` are explicit imports from
`Capability.Filesystem.Authority`. Both have the following checked type:

```text
proc withCapabilityAt (a : Auth) (e : Type) (r : Type) (cap : Cap a) (path : Bytes)
  (body : Cap a -> HostIO a (ResourceBodyResult e r))
  : HostIO a (Result FileError (ResourceBracketResult e r)) visits [FS]
```

Opening requires at least `ReadOnly` and the metadata right. It does not
require permission to read or search the directory being opened, as for
an FS root. An operand that names no entry (`.`) opens the same directory.
`withCapabilityAt` resolves a final link under the grant's policy as
`change_mode` does. `withEntryCapabilityAt` acts on the final entry itself;
a link gives `NotDirectory`. Either operation gives `NotDirectory` for
anything it opens that is not a directory. Opening errors carry
`FileOperation.OpReadDirectory` and `Some path`. Acquisition failure skips
the body; success passes the inner capability to the body and uses the
existing resource bracket settlement and release rules.

The inner capability has the same authority `a` and the rights of `cap`
without EXECUTE. Its root is the opened directory, its link policy is
`NoFollow` regardless of the policy of `cap`, and it has no Net grant or
resolver. It treats the opened directory as its FS root (§1.12) for every
operation: `.` names it, and a `..` component or an absolute name gives
`CapabilityDenied`. Resolution starts at the held directory and refuses
a link it would have to follow. The root denotes the directory, not its
name; even if that directory is renamed or moved, the root is unchanged
(`62 §3.3`). Errors name the path the program gave, relative to the inner
root for relative operands.

After the bracket, every use of the inner capability in a host operation
fails with `IOError.Revoked` in the applicable error family (§1.3.1).
This includes copies returned or otherwise retained by the body. No
copy can come to stand for another directory. Revoking the grant of
`cap` also revokes the inner capability.

`rename_file` and `create_hard_link` still take one capability: both names
must lie below its root. There is no operation between two roots.

The host operation is `FsEnterDirectory` (`0x031D`), labeled `FS`, with
request `FsEnterDirectory { path, entry }`. It is classified `Idempotent`.
Append its checked operation last to `FSOp`. There is no new `ResourceKind`
or `FileOperation`.

### 1.15 Monotonic clock, deadline sleep and kernel entropy

> **Status: contract-pinned (RT-CLOCK-OP-NATIVE-PROMOTION).** Architect
> AC-0 `evt_4zbmaff96r9wv` rules the contract on `b9c1853d6`;
> implementation and assembled evidence are separate.

In Strict source, import `monotonic_now` and `sleep_until` from
`Capability.Time.Monotonic`, `EntropyIO` and `random_bytes` from
`Capability.System.Entropy`, and `host_entropy` from
`Capability.Process.Exit`, which also homes `host_clock`. These names
are not ambient floor bindings. Clock operations visit `Clock`, and
`random_bytes` visits `Entropy`; neither effect grants FS authority.

`monotonic_now` returns a `MonotonicInstant` containing the `Int` count of
nanoseconds elapsed since a process-wide baseline. Readings are nonnegative
and do not decrease within a process. The epoch is otherwise unspecified:
a reading or `Deadline` has no meaning outside its originating process.
Programs should derive deadlines from readings in that process. These
are host properties, not Ken theorems about external readings.

The floor admits the exact checked types `MonotonicInstant` and `Deadline`.
`MonotonicInstant.MkMonotonicInstant` wraps an `Int`, and
`Deadline.MkDeadline` wraps a `MonotonicInstant`. Only the qualified
constructors resolve at those checked identities. The native monotonic
reply selects the exact checked instant constructor; native sleep reads
both exact checked constructors, not their spellings.

`sleep_until` takes a `Deadline`. Its nanosecond operand `d` must satisfy
`0 ≤ d < 2^64`. With an admitted operand, sleep returns `Unit` only once
that same clock reads at or past `d`. An already reached deadline returns
without suspending. Sleep is uncancellable. A claimed signal stays
pending during sleep and does not end it; an unclaimed signal follows
its disposition. A program that must notice a signal while waiting uses
`readiness_wait` on a set holding a registered signal claim, with the
same deadline (§1.16.7). Outside the domain, both lanes refuse the effect
with the same terminal class and no `ClockSleepUntil` trace event. There
is no successful return for an out-of-domain deadline.

`random_bytes` takes an `Int` count `n` and returns `Result IOError Bytes`.
For `0 ≤ n ≤ MAX_ENTROPY_REQUEST_BYTES_V1` (1024 bytes), success returns
exactly `n` bytes from the kernel CSPRNG, including empty `Bytes` for
zero. A negative or over-bound count returns `Err` with
`IOError.InvalidInput`, rather than truncating or supplying bytes. For a
negative count, both lanes must record the same event or neither must
record an event. If the kernel source cannot supply the full admitted
count, the result is `Err` with `IOError.Unsupported` and no bytes. There is
no fallback, substitute userspace PRNG, or retry on another source.
Returned bytes are runtime observations, not a proof of unpredictability
or a broader cryptographic guarantee.

### 1.16 Bracketed readiness sets and deadline waits

> **Status: contract-pinned (PX12-READINESS-WAIT).** Architect AC-0
> `evt_3jzm3s5nnjrrb` is a reading ruling on `8a3349741`, not compiled
> declaration evidence. Clarification `evt_3dp1jsk39tkcg` on `91b0a750`
> supersedes the wait order, report masks and registration bounds.
> Inc A landed at `56b358555`. Inc B is specified below; this contract
> is not evidence of its implementation or execution.
> `PX12-NATIVE-READINESS-PARITY` makes `ReadinessOpen`,
> `ReadinessRegister`, `ReadinessDeregister` and `ReadinessWait`
> `NativeTested` on the checked interpreter and native lanes.
> `ReadinessRearm` is also `NativeTested` (§1.16.4).
> `RT-NATIVE-EVENT-COUNTER-TIMER-PARITY` specifies `NativeTested` counter
> operations in increment A (§1.16.5) and timer operations in increment B
> (§1.16.6). See §1.16.7 for signal claims and §1.13.4 for nonblocking
> socket operations. This roster does not establish either increment's
> parity acceptance results.

Inc A covers `SocketStream`, `SocketListener` and `SocketDatagram` on
the host and checked interpreter. The types already include the child
interest in Inc A, but registration of a held `ChildProcess` then
returns `ResourceHostIO IOError.Unsupported` after resource admission.
Child registration, the known-exit sweep and the system-error context
below are Inc B, on landed Inc A. The native lane refused the four new
operations in both increments; `PX12-NATIVE-READINESS-PARITY` makes them
native (§1.16.4).

#### 1.16.1 Public types and operations

In Strict source, import the readiness interface from
`Capability.System.Readiness`, which exports the checked prelude
identities. The public contract shapes are:

```ken
data ReadinessInterest = ReadableInterest | WritableInterest
  | PeerClosedInterest | ChildExitedInterest
data ReadinessMode = LevelTriggered | EdgeTriggered | OneShot
data ReadinessEvent = MemberReady UInt16 ReadinessInterest | MemberReleased UInt16
data ReadinessOutcome = ReadinessReady ReadinessEvent (List ReadinessEvent) | ReadinessExpired

proc with_readiness_set (a : Auth) (e : Type) (r : Type)
  (body : Resource ResourceKind.ReadinessSet -> HostIO a (ResourceBodyResult e r))
  : HostIO a (Result ResourceError (ResourceBracketResult e r)) visits [FS]
proc readiness_register (a : Auth) (set : Resource ResourceKind.ReadinessSet)
  (kind : ResourceKind) (member : Resource kind) (interest : ReadinessInterest)
  (mode : ReadinessMode) (tag : UInt16)
  : HostIO a (Result ResourceError Unit) visits [FS]
proc readiness_deregister (a : Auth) (set : Resource ResourceKind.ReadinessSet) (tag : UInt16)
  : HostIO a (Result ResourceError Unit) visits [FS]
proc readiness_wait (a : Auth) (set : Resource ResourceKind.ReadinessSet) (deadline : Deadline)
  : HostIO a (Result ResourceError ReadinessOutcome) visits [FS]
proc readiness_rearm (a : Auth) (set : Resource ResourceKind.ReadinessSet) (tag : UInt16)
  : HostIO a (Result ResourceError Unit) visits [FS]
```

A readiness set confers no authority of its own. Its operations visit
`[FS]`, like resource release and the buffer operations; there is no new
row label, header capability or program admission rule. Acquisition of
members still visits `[Net]` or `[Process]` as before. A member keeps its
own bracket and release: registration observes the member, but does not
own it.

`ResourceKind.ReadinessSet` is appended after `SocketDatagram`, extending
§1.13's ten-kind inventory. `ResourceKindV1::ReadinessSet` has wire tag
10. The host owner is `ResourceOwnerV1::ReadinessSet { epoll: OwnedFd,
registrations: BTreeMap<u16, ReadinessRegistrationV1> }`. Each tag maps
to a record of the member's full opaque `ResourceTokenV1` (slot and
generation), trace identity, kind, interest and mode.

The `Readiness` host operation family is `0x09`. The original four
operations follow `ResolveName` in `HostOpV1`. `PX12-NONBLOCKING` Inc B
appends `ReadinessRearm` after `NetDatagramReceiveFromNonblocking`; it
does not move the original four.

| Host operation | Code | Resource inputs | Request operands |
|---|---|---|---|
| `ReadinessOpen` | `0x0901` | none | none |
| `ReadinessRegister` | `0x0902` | `ReadinessMember { set, member }` | member kind, interest, mode, tag |
| `ReadinessDeregister` | `0x0903` | `Target(set)` | tag |
| `ReadinessWait` | `0x0904` | `Target(set)` | deadline nanoseconds |
| `ReadinessRearm` | `0x0905` | `Target(set)` | tag (`u16`) |

The `ReadinessRegister` mode byte uses the `ReadinessModeV1` codes:
`LevelTriggered` is 0, `EdgeTriggered` is 1 and `OneShot` is 2. Any other
byte is refused with `EffectTraceWireError`, not coerced. The canonical
request `ReadinessRearm { tag: u16 }` uses wire tag 69 followed by its
`u16` operand. Its success reply uses the same unit shape as
`ReadinessDeregister`.

`ResourceInputsV1::ReadinessMember` is the new two-resource shape for
registration. `ReadinessOpen` acquires the set with
`epoll_create1(EPOLL_CLOEXEC)`. `with_readiness_set` acquires through
`PrivateReadinessOpen` and settles through the existing
`PrivateBracketRelease a ResourceKind.ReadinessSet`, following the
existing `private_net_after_acquire` bracket pattern. The host release
is `ResourceRelease` with kind `ReadinessSet`; no new release operation
is required. The existing request and reply tags and resource inputs
remain unchanged.

The first four private `FSOp` constructors follow `PrivateResolveName`,
in the same order as their host operation rows. `PrivateReadinessRearm`
is appended after the `PX12-NONBLOCKING` Inc A private constructors.
Their respective `fs_resp` types are:

| Private `FSOp` constructor and operands | `fs_resp` |
|---|---|
| `PrivateReadinessOpen` | `Result ResourceError (Resource ResourceKind.ReadinessSet)` |
| `PrivateReadinessRegister set kind member interest mode tag` | `Result ResourceError Unit` |
| `PrivateReadinessDeregister set tag` | `Result ResourceError Unit` |
| `PrivateReadinessWait set deadline` | `Result ResourceError ReadinessOutcome` |
| `PrivateReadinessRearm set tag` | `Result ResourceError Unit` |

`readiness_rearm a set tag` uses `PrivateReadinessRearm a set tag`.
The prelude registers `ReadinessInterest`, `ReadinessMode`,
`ReadinessEvent` and `ReadinessOutcome`; `PreludeResourceIds` carries
checked IDs in `px12_*` arrays beside `px11_*`. `px12_mode_ids` holds the
three mode IDs in declaration order, retaining the checked ID for
`LevelTriggered` at position 0. The interpreter decodes a mode by its
checked ID's position, not by its name, and refuses any other ID.
`px12_op_ids` appends the checked `PrivateReadinessRearm` ID after the
original four, paired with `ReadinessRearm`. Interpreter replies
likewise use exact checked constructor identities.

#### 1.16.2 Registration, interests and release

Register one interest per member per set, under a caller-chosen `UInt16`
tag. Readiness means the corresponding operation will not block, subject
to the pipe-write span bound below; it need not succeed. For example, the
read interest means that receive on a socket or accept on a listener can
return. A stream can also report peer closure; a child can report exit
from Inc B.

| Interest | Admitted kinds | Registered epoll bit | Report mask intersects |
|---|---|---|---|
| `ReadableInterest` | `SocketStream`, `SocketListener`, `SocketDatagram`, `PipeRead`, `EventCounter`, `MonotonicTimer`, `SignalClaim` | `EPOLLIN` | `EPOLLIN`, `EPOLLERR`, `EPOLLHUP` |
| `WritableInterest` | `SocketStream`, `SocketDatagram`, `PipeWrite` | `EPOLLOUT` | `EPOLLOUT`, `EPOLLERR`, `EPOLLHUP` |
| `PeerClosedInterest` | `SocketStream`, `PipeRead` | `EPOLLRDHUP` | `EPOLLRDHUP`, `EPOLLERR`, `EPOLLHUP` |
| `ChildExitedInterest` | `ChildProcess` (accepted from Inc B) | `EPOLLIN` on the held pidfd | `EPOLLIN`, `EPOLLERR`, `EPOLLHUP` |

The host chooses the interest bit from the table. It reports `EPOLLERR` and
`EPOLLHUP` for every interest because the kernel can deliver them even
when they were not requested: the corresponding operation can return
at once on error or hangup, and a stream in error has lost its peer.
Ignoring either bit could keep a level-triggered wait seeing the same
unreported condition until expiry. The ruling has no deterministic
loopback witness for `EPOLLERR` without `EPOLLHUP` or the registered bit
on a peer-closure or listener registration; this is a coverage gap.

**Pipe ends.** The registered bit and report mask are determined by the
interest, not the kind. On `PipeRead`, `ReadableInterest` reports
pending data or writer closure. After closure, `read_pipe` returns any
remaining bytes before `ReadProgress.ReadEof`. `PeerClosedInterest`
still registers `EPOLLRDHUP`, but a pipe never raises that bit. It
reports writer closure through `EPOLLHUP`, which epoll delivers without
an explicit request. This interest does not report on data alone: all
writers must close, including any grandchild that still holds a copy of
the child's stdout or stderr write end.

On `PipeWrite`, reader closure reports through `EPOLLERR` alongside
`EPOLLOUT`. After a writable report, an admitted `write_pipe` with a span
of at most 4,096 bytes (Linux `PIPE_BUF`) writes the whole span without
blocking if the reader is still open. If the reader is gone, the write
returns `ResourceHostIO IOError.BrokenPipe` at once, without `SIGPIPE`.
A longer span may block once it fills the available capacity. This bound
qualifies the readiness promise, not the contract of `write_pipe`.

Pipe members remain `LevelTriggered` only: there is no nonblocking pipe
transfer.

Mode changes the registered mask, not the interest's report mask:

| Mode | Registered epoll mask |
|---|---|
| `LevelTriggered` | interest bit |
| `EdgeTriggered` | interest bit plus `EPOLLET` |
| `OneShot` | interest bit plus `EPOLLONESHOT`, without `EPOLLET` |

- `LevelTriggered` reports a member on successive waits while it stays
  ready.
- `EdgeTriggered` reports a readiness transition after registration or
  after the last report. A member that stays ready with no new arrival
  is not reported again. After each report, drain with the fitting
  nonblocking operation until it returns `WouldBlock`. A new arrival
  after the drain is reported.
- `OneShot` reports an ordinary `MemberReady tag interest` and does not
  report the member as ready again until re-armed, even if more data
  arrives. Releasing an armed or fired member still produces one
  `MemberReleased tag` and retires the registration under §1.16.3.
  There is no new event constructor.

The host relies on epoll's arm state, not a separate fired flag. The
wait sweep returns before polling, so it does not disarm a one-shot
registration. A poll can take an event for each registration, and the
interest's report mask includes every bit that can deliver a one-shot
readiness event for that registration. The wait therefore does not
consume a one-shot arm without reporting its delivered event.

Registration checks and acts in this order:

1. Admit the set and member through existing resource admission, including
   the member's originating grant. A released set or member is `Closed`;
   a revoked originating grant is `ResourceHostIO IOError.Revoked`.
   Existing kind checks apply to the supplied resource tokens.
2. Refuse a nonregistrable kind with `ResourceHostIO IOError.Unsupported`:
   `FsHandle`, `Buffer`, `Mapping`, `SpawnPlan` and `ReadinessSet`.
   Next refuse an interest that does not fit the admitted kind with
   `ResourceHostIO IOError.InvalidInput`. In particular, `PipeRead`
   refuses `WritableInterest` and `ChildExitedInterest`; `PipeWrite`
   refuses `ReadableInterest`, `PeerClosedInterest` and
   `ChildExitedInterest`. Then check the mode: `LevelTriggered` fits
   any admitted kind; `EdgeTriggered` and `OneShot` fit only
   `SocketStream`, `SocketListener`, `SocketDatagram`, `EventCounter`
   (§1.16.5), `MonotonicTimer` (§1.16.6) and `SignalClaim` (§1.16.7).
   For any other admitted kind, including `PipeRead` and `PipeWrite`,
   these two modes return `ResourceHostIO IOError.InvalidInput`. This
   mode check does not admit a kind or interest refused by the earlier
   checks.
3. Refuse a duplicate tag or a duplicate member in this set with
   `ResourceHostIO IOError.AlreadyExists`. Member identity includes the
   generation: reusing a slot does not make its new member a duplicate
   of the old one.
4. Use the descriptor from the member's owner with
   `epoll_ctl(EPOLL_CTL_ADD, fd, mask, data = tag)`. The preceding checks
   occur before any syscall. A syscall failure retains its I/O identity;
   on success, record the registration and return `Unit`. From Inc B,
   use the child's held pidfd. A `ReapedAtSpawn` child with no held pidfd,
   or a child whose exit is already recorded, is registered without
   `EPOLL_CTL_ADD` and is reported by the wait sweep.

**Bindings.** The event's `resource_bindings` starts with `(Target, set)`
once the set is admitted. `(Member, member)` is appended only after step 2
accepts the member's kind, interest and mode. A step-2 refusal therefore
carries only `[(Target, set)]` and does not call epoll. A step-3 or step-4
outcome, refusal or success, carries `[(Target, set), (Member, member)]`
in that order. Deregistration, re-arm and wait carry `[(Target, set)]`
once the set is admitted.

Deregistration admits only the set, not the member, so it can remove a
member whose originating grant is revoked. An unknown or retired tag
returns `ResourceHostIO IOError.NotFound`. For a registered tag, perform
`EPOLL_CTL_DEL` only if its member is still live and the registration
was installed with `EPOLL_CTL_ADD`, then retire the tag synchronously
and return `Unit`. Skip `EPOLL_CTL_DEL` for a stale member or a child
registered with its exit already known. A deregistered registration is
never reported.

Re-arm acts in this order:

1. Admit the set through ordinary resource admission. The sole binding
   is now `(Target, set)`.
2. An unknown or retired tag returns `ResourceHostIO IOError.NotFound`.
3. A registration whose mode is not `OneShot` returns
   `ResourceHostIO IOError.InvalidInput`.
4. For a released member or a changed member generation, return `Unit`
   without a syscall or tag retirement. The next wait that completes
   the sweep reports `MemberReleased tag` and retires the tag (§1.16.3).
5. Re-admit the live member's originating grant. A revoked grant returns
   `ResourceHostIO IOError.Revoked` before any syscall.
6. Use `epoll_ctl(EPOLL_CTL_MOD, fd, mask, data = tag)` with the held
   member descriptor and the interest bit plus `EPOLLONESHOT`. Return
   `Unit` on success; a failure retains its I/O identity.

Re-arming an already armed member is harmless. Re-arm neither changes
its mode or interest nor requires draining; a member that is still
ready can be reported on the next wait.

Releasing a member does not consult the set. Closing the uniquely owned
descriptor removes it from epoll; the registration remains for the wait
sweep unless deregistered first. For a taken pipe end, this applies both
when `close_pipe_read` or `close_pipe_write` uses `ResourceRelease` and
when the child bracket settles and releases its taken pipe ends before
the child. In a surviving set, the next wait that completes the sweep
reports `MemberReleased tag` once and retires the tag (§1.16.3). An
untaken pipe end is not a resource and cannot be registered. A set
opened inside the child bracket is itself released before child
settlement and cannot report that settlement. Releasing the set closes
the epoll fd and drops all registrations without affecting the members.
At most one registration per live member is allowed in each set. Stale
registrations count toward the total: the distinct `UInt16` tags bound
that total to 65,536, with no additional limit. A wait reports at most
one event per registration and no more than the registration count.

#### 1.16.3 Wait, expiry and cancellation

`ReadinessReady` carries a head and a tail, so a ready result cannot be
empty. The events are in ascending tag order, each tag labeled with its
registered interest if ready, or with `MemberReleased` if no longer live.
There is no separate cancellation error. The two normal outcomes other
than member readiness are deadline expiry (`ReadinessExpired`) and
member release (`MemberReleased` inside a ready result). Errors still
use `ResourceError`. Signal-driven cancellation uses a registered
signal claim (§1.16.7) reported as member readiness, not a new outcome
form.

After admitting the set, a wait checks and acts in this order:

1. Require the §1.15 deadline's nanosecond operand `d` to satisfy
   `0 ≤ d < 2^64`. Otherwise return `ResourceHostIO IOError.InvalidInput`
   without a syscall.
2. In ascending tag order, classify registrations without a syscall or
   retirement. A token whose slot is `Closing`, `Retired` or `Vacant`,
   or whose generation changed, is a released candidate. From Inc B,
   a live `ChildExitedInterest` member whose exit was recorded by
   `ProcessWait`, or that is `ReapedAtSpawn` without a pidfd, is a
   known-exit candidate. Readiness does not reap the child, consume its
   exit status, or synthesize a status for `ReapedAtSpawn`.
3. In ascending tag order, re-admit the originating grant of every live
   member through existing resource admission, including a live child
   with known exit. Released candidates have no live token to admit.
   A revoked grant yields `ResourceHostIO IOError.Revoked` before a
   syscall, sweep result or retirement, leaving the set unchanged.
4. If the classification found any candidates, return `ReadinessReady`
   with exactly those events: `MemberReleased tag` or
   `MemberReady tag ChildExitedInterest`, in tag order. Only now retire
   the released registrations, so each is reported once. Known-exit
   children remain registered as level-triggered members.
5. Otherwise, read the §1.15 monotonic clock. If the first reading is
   at or past `d`, poll once with `epoll_wait` timeout zero. Return the
   reported events as `ReadinessReady` or, if none, `ReadinessExpired`;
   do not poll again. If the reading is before `d`, call `epoll_wait`
   with timeout `ceil((d - now) / 1 ms)` capped at `i32::MAX`.
   In either case `maxevents` is the registration count, at least one.
   Map returned events to their tags and report a tag only if its mask
   intersects the interest's report set. Return any reportable events
   sorted by tag. After a timed wait without a reportable event, read
   the clock again: at or past `d`, expire without another poll;
   before `d`, repeat with the updated remaining timeout. An empty set
   obeys the same rule. `ReadinessExpired` never returns before `d`.
   `EINTR` returns `ResourceHostIO IOError.Interrupted`; this slice has
   no interrupted-wait retry policy.

Thus a released tag beside a revoked live tag stays registered when the
wait returns `Revoked`. After deregistering the revoked tag, the next
wait can report the released tag. A known-exit child also cannot bypass
admission of either its own grant or another live member's grant.

#### 1.16.4 Lane refusal, integration and successors

The `represented_unavailable_lane` check in returned-`Vis` planning and
effect lowering refuses a native build that uses an unavailable lane with
`N0001` (`native.fragment`, `LoweringCause::Fragment`):
`effect <owner>::FSOp.<code> is a represented unavailable lane`.
The `require_native_operation_v1` gate refuses unavailable operations
with `OperationUnavailable`; the native request decoder refuses them
with `Err(-3)`. See §1.16.7 for the separate signal-claim contract.

`ReadinessRearm` (decimal 2309, `0x0905`) is `NativeTested` and uses the
same C ABI request record as `ReadinessDeregister`. The event-counter
and timer native promotions are separate: increment A adds the three
counter operations of §1.16.5; increment B adds the four timer
operations and replaces the Arm request record as in §1.16.6. Each
increment updates its own native operation roster, interpreter exception
entries and refusal controls. Do not add a literal roster-count pin.

**Native parity.** `ReadinessOpen`, `ReadinessRegister`,
`ReadinessDeregister` and `ReadinessWait` (codes `0x0901`–`0x0904` in
that order) are `NativeTested`. The previous represented-unavailable
refusal no longer applies to these four operations. An otherwise
native-eligible program using them must build and report the same
readiness outcomes and errors as the checked interpreter, within the
mode scope below. The native C ABI carries a count-prefixed list of four-byte
events in ascending tag order, with count zero for `ReadinessExpired`.
The native wait request carries whether its deadline is in domain; the
shared executor admits the set before returning `InvalidInput` for an
out-of-domain deadline, as required by §1.16.3 step 1.

`LevelTriggered`, `EdgeTriggered` and `OneShot` all pass through native
registration to the same host fit checks. Registration and the first
readiness report have parity in an otherwise native-eligible program.
`ReadinessRearm` also uses the same one-shot re-arm contract on both lanes;
its native use does not imply support for any other operation used by the
program or amend the socket-drain contract (§1.13.4). No new kernel rule,
trusted postulate or host facility is authorized.

Inc A introduces the host operations and Ken surface together, not in
a host-first split. The AC-0 consumer census applies to hand lists and
exhaustive matches: the op inventory and availability/admission tables,
resource and request shape checks, dispatch and reply reification,
wire request/reply and kind codecs, C ABI catalog/probe and decoder,
checked operation pairs, FS row and perform signatures, lifetime plans
(including the set's release obligation), and native planning and role
inventories. Extend both the inductive constructor fields and the
positionally zipped FSOp name list in the same order, together with the
checked IDs, `fs_resp`, private hide list, Strict package homes and
origin-offset consumers. Use the normal owner insertion for the set,
not the socket-owner insertion. Reconcile exact unavailable-operation,
resource-kind and role rosters, including the Spec and conformance kind
counts, rather than leaving silent omissions. The native-tested and
native consumer rosters gain no rows in Inc A. The later
`PX12-NATIVE-READINESS-PARITY` slice adds the four original readiness
operations to both rosters. Derive inventories where applicable and
add no literal operation or kind count pins.
`PX12-NONBLOCKING` Inc B applies the same census to the appended
operation and the extended mode inventory, including checked mode IDs,
operation pairs and Strict exports.

Inc A of readiness wait uses the `ResourceError` results above without a
system-error context. Inc B of readiness wait extends
`Capability.System.Error` with `Operation.ReadinessOp ReadinessOperation`
and the nullary `ResourceRef.ReadinessResource`. `ReadinessOperation`
has the cases
`OpenReadinessSet`, `RegisterReadiness`, `DeregisterReadiness` and
`WaitReadiness`, in that order. `PX12-NONBLOCKING` Inc B appends
`RearmReadiness`. The original four remain `NonIdempotent`: open
acquires a set, register and deregister change its membership, and wait
can retire a released registration. `RearmReadiness` is `Idempotent`
for retry classification.
To wrap a `ResourceHostIO` cause use `MkSystemError` with the
`ReadinessOp`, `ReadinessResource`, the original `IOError` and
`NoSafeContext`. The set context carries no token or descriptor.
Other `ResourceError` cases remain resource errors, and no `IOError`
case is added.

`PX12-NONBLOCKING` Inc A supplies the nonblocking socket operations
(§1.13), and Inc B uses that surface for `EdgeTriggered` and `OneShot`
registration and one-shot re-arm.

`PX12-PIPE-READINESS` admits `PipeRead` and `PipeWrite` as specified in
§1.16.2 and includes `(ReadinessRegister, Member)` in each pipe's
lifetime plan (§71 §2.3). It does not change the interest bits, report
masks, socket or child events, operations, ABI, wire encoding or native
refusal.

`PX12-EVENTFD` adds registrable event counters as specified in §1.16.5,
`PX12-TIMERFD` adds registrable monotonic timers as specified in
§1.16.6, and `PX12-SIGNALFD` adds registrable signal claims as specified
in §1.16.7. Signal readiness can end a wait; `sleep_until` remains
uncancellable.
`PX12-NATIVE-READINESS-PARITY` adds native lowering of the original four
readiness operations as specified above. The remaining successors do
not change this contract in advance. This slice adds no kernel rule or
trusted postulate.

#### 1.16.5 Event counters

**Kind and public surface.** `ResourceKind.EventCounter` follows
`ReadinessSet` as the twelfth resource kind. `ResourceKindV1::EventCounter`
has wire and C ABI catalog tag 11. Its host owner is
`ResourceOwnerV1::EventCounter(OwnedFd)`, inserted through normal owner
insertion with `RightSet::NONE` and no originating grant, not through
socket-owner insertion. There is no new authority, row label, header
or program-admission rule.

Strict source imports the counter operations from
`Capability.System.Readiness`, which also re-exports the existing
checked prelude `Nonblocking` identity. The counter has no separate
package. Its public operations are:

```ken
proc with_event_counter (a : Auth) (e : Type) (r : Type)
  (body : Resource ResourceKind.EventCounter -> HostIO a (ResourceBodyResult e r))
  : HostIO a (Result ResourceError (ResourceBracketResult e r)) visits [FS]
proc event_counter_add (a : Auth) (counter : Resource ResourceKind.EventCounter) (amount : UInt64)
  : HostIO a (Result ResourceError (Nonblocking Unit)) visits [FS]
proc event_counter_take (a : Auth) (counter : Resource ResourceKind.EventCounter)
  : HostIO a (Result ResourceError (Nonblocking UInt64)) visits [FS]
```

`with_event_counter` acquires through `PrivateEventCounterOpen a` and
settles through `PrivateBracketRelease a ResourceKind.EventCounter`.
`private_event_counter_after_acquire` follows the existing readiness-set
bracket pattern with the counter kind. The host uses existing
`ResourceRelease` for settlement. No separate counter release operation
is added.

**Host and checked operations.** Append these operations in order after
`ReadinessRearm` in `HostOpV1`, in the readiness family `0x09`:

| Host operation | Code | Decimal | Resource inputs | Request operands | Request tag |
|---|---|---|---|---|---|
| `EventCounterOpen` | `0x0906` | 2310 | none | none | 70 |
| `EventCounterAdd` | `0x0907` | 2311 | `Target(counter)` | amount (`u64`) | 71 |
| `EventCounterTake` | `0x0908` | 2312 | `Target(counter)` | none | 72 |

The canonical requests are `EventCounterOpen`,
`EventCounterAdd { amount: u64 }` and `EventCounterTake`. The Add operand
follows the request tag. Open replies `ResourceAcquired` with kind
`EventCounter`. Add replies `Unit` or the existing `WouldBlock` (reply
tag 21). Take replies `EventCount(u64)` or `WouldBlock`. Append
`EventCount` at reply tag 22; neither retired tag 13 nor unused tag 14
is reused. The wire admits `EventCount` only for `EventCounterTake`
and `MonotonicTimerTake` (§1.16.6) and extends the existing `WouldBlock`
request roster, among counter operations, only with Add and Take.
`SignalClaimTake` also joins the `WouldBlock` roster (§1.16.7). The
interpreter uses the same reply restrictions. Existing encodings and
the five nonblocking socket operations' reply shapes are unchanged.

Append the private `FSOp` constructors after `PrivateReadinessRearm`, in
this order:

| Private `FSOp` constructor and operands | `fs_resp` |
|---|---|
| `PrivateEventCounterOpen a` | `Result ResourceError (Resource ResourceKind.EventCounter)` |
| `PrivateEventCounterAdd a counter amount` | `Result ResourceError (Nonblocking Unit)` |
| `PrivateEventCounterTake a counter` | `Result ResourceError (Nonblocking UInt64)` |

`px12_counter_op_ids` carries the three checked constructor identities
beside `px12_op_ids`, paired with the host operations in the order
above. The interpreter decodes `amount` as `UInt64` using `to_u64` on
its integer value and reifies the returned count using the existing
`UInt64` representation (`EvalVal::from(n as i128)`). As before, values
above `i64::MAX` are represented as `BigInt`, and fixed-width
arithmetic on those values remains neutral in the interpreter.

**Counter operations.** The count is in `0..=2^64-2`. Open takes no
initial-value operand: it calls `eventfd(0, EFD_NONBLOCK | EFD_CLOEXEC)`
and retains the I/O identity of any failure. Semaphore mode is out of
scope; a successor would require a separate open operation, not a flag
on this one.

Add checks and acts in this order:

1. Admit the counter through ordinary resource admission. A released
   counter is `Closed`. After admission bind only `(Target, counter)`.
2. Refuse an amount of `0` or `2^64-1` with
   `ResourceHostIO IOError.InvalidInput`, without a syscall. Linux
   rejects `2^64-1`. Although Linux accepts `0`, it does not add work
   and can trigger a new edge report on a nonzero count.
3. Write the eight-byte native-endian amount. Success adds the full
   amount and returns `Ok (Nonblocking.Completed Unit MkUnit)`.
   Overflow leaves the count unchanged and returns
   `Ok (Nonblocking.WouldBlock Unit)`. The host selects `WouldBlock`
   only for raw `EAGAIN` or `EWOULDBLOCK` at the syscall leaf before
   I/O error mapping, as in §1.13.4. Other failures retain their I/O
   identity.

Take admits and binds the counter as Add does, then reads eight bytes.
At zero, raw `EAGAIN` or `EWOULDBLOCK` maps to
`Ok (Nonblocking.WouldBlock UInt64)` at the leaf. A successful eight-byte
read returns `Ok (Nonblocking.Completed UInt64 n)` with
`1 ≤ n ≤ 2^64-2` and resets the count to zero. A successful read with any
other length, including zero bytes, is `ResourceError.InvalidBounds`;
Linux eventfd does not produce such a read. Other syscall failures
retain their I/O identity. `WouldBlock` is a `Nonblocking` outcome,
not an `IOError`; it has no retry classification and is not lifted into
`SystemError`.

**Fit and reports.** `EventCounter` fits `ReadableInterest` in all three
modes: `LevelTriggered`, `EdgeTriggered` and `OneShot`. No other interest
fits an event counter. After admission,
`WritableInterest`, `PeerClosedInterest` and `ChildExitedInterest`
return `ResourceHostIO IOError.InvalidInput` before Member binding or
any syscall. A released counter is `Closed` at admission, as for Add
and Take. `ReadinessSet` and the other unsupported kinds stay
`Unsupported`, and pipes stay `LevelTriggered` only. A counter's
readable registration uses the held descriptor, interest bit
`EPOLLIN` and the existing report mask (`EPOLLIN`, `EPOLLERR`,
`EPOLLHUP`). Linux can report `EPOLLOUT` while the count is below its
limit, but `WritableInterest` is out of scope here.

- `LevelTriggered` reports `MemberReady tag ReadableInterest` while
  the count is nonzero. A fresh or drained counter supplies no readiness
  event. With no other reportable registrations a bounded wait expires.
- `EdgeTriggered` uses `EPOLLIN | EPOLLET`. A successful add is a new
  arrival: an add after a report produces another report even if there
  was no intervening take. Without a new arrival the readiness report
  does not repeat. Take drains the entire count and a subsequent take
  answers `WouldBlock` until a new add succeeds.
- `OneShot` uses `EPOLLIN | EPOLLONESHOT`. After the first ordinary
  `MemberReady` it does not report readiness again until
  `readiness_rearm`, even if the count increases. Re-arm can make the
  next wait report an undrained count.

Closing a registered counter removes its descriptor from epoll. Unless
already deregistered, the registration is reported once as
`MemberReleased tag` and retired by the wait sweep, armed or not, as in
§1.16.3. The member's lifetime plan is specified in spec 71 §2.3.
These rules do not change a prior kind's interests, report masks,
events or wire encoding.

**Error context.** `Capability.System.Error` appends
`OpenEventCounter`, `AddEventCounter` and `TakeEventCounter` to
`ReadinessOperation` after `RearmReadiness`, in that order. Each is
`NonIdempotent`: open acquires, add changes the count and take resets
it. `RearmReadiness` stays `Idempotent`. `ResourceRef` appends a nullary
`EventCounterResource` after `ReadinessResource`; it carries no token
or descriptor. Wrap a `ResourceHostIO` cause with `MkSystemError` using
`ReadinessOp` with the matching case, `EventCounterResource`, the
original `IOError` and `NoSafeContext`. No `IOError` case is added;
other `ResourceError` cases remain resource errors.

**Lane and C ABI (increment A).** All three operations are nonambient
and `NativeTested` with C ABI availability `native`. The shared executor
admits them on both lanes. They require no capability grant and use the
`Fs` effect family (`[FS]`). The C ABI catalog entries after
`ReadinessRearm` use these request records:

| Operation | Code | Request record | Fields |
|---|---|---|---|
| `EventCounterOpen` | `0906` | `UnitRequestV1` | none |
| `EventCounterAdd` | `0907` | `EventCounterAddRequestV1` | `uint64_t counter; uint64_t amount;` |
| `EventCounterTake` | `0908` | `EventCounterTakeRequestV1` | `uint64_t counter;` |

The Add record carries the full `u64` amount range. The shared executor
checks the invalid endpoints after resource admission, not in the ABI
request decoder.

The C discriminator `reply.event_count = 16` encodes `EventCount(n)`
with the exact unsigned `u64` in `HostReplyV1.detail`. This is not
canonical wire tag 22. The native reply decoder admits C tag 16 only for
`EventCounterTake` and `MonotonicTimerTake`; for other operations it is
malformed. C `reply.would_block = 14` is likewise distinct from wire
tag 21. Open's resource reply becomes `Ok` of a token of the checked
`EventCounter` kind. Add's unit reply becomes
`Ok (Nonblocking.Completed Unit MkUnit)`; its WouldBlock reply becomes
`Ok (Nonblocking.WouldBlock Unit)`. Take's count reply becomes
`Ok (Nonblocking.Completed UInt64 n)`, lowering the count as unsigned,
never through a signed cast; its WouldBlock reply becomes
`Ok (Nonblocking.WouldBlock UInt64)`.

In native lowering, build only the selected alternative: the interned
`NonblockingCompleted` has one child, and `NonblockingWouldBlock` is
nullary. Keep the existing resource-error route and operation-local
reply checks. This contract adds no second thread, signal handler,
kernel rule or trusted postulate.

#### 1.16.6 Monotonic timers

**Kind and public surface.** Append `ResourceKind.MonotonicTimer` after
`EventCounter` as the thirteenth resource kind. Its host counterpart,
`ResourceKindV1::MonotonicTimer`, is last in the kind catalog and has wire
and C ABI catalog tag 12 (`resource_kind.MonotonicTimer`). Its owner is
`ResourceOwnerV1::MonotonicTimer(OwnedFd)`. Insert it through normal
owner insertion with `RightSet::NONE` and no originating grant, not
through socket-owner insertion. No new authority, row label, capability,
header or program-admission rule is added.

Strict source imports the four timer operations from
`Capability.System.Readiness`. They use the existing checked `Deadline`
and `Nonblocking` identities. As with `readiness_wait`, a timer expiry
is a clock observation under `[FS]`; direct clock operations
`monotonic_now` and `sleep_until` still visit `[Clock]` (§1.15).

```ken
proc with_monotonic_timer (a : Auth) (e : Type) (r : Type)
  (body : Resource ResourceKind.MonotonicTimer -> HostIO a (ResourceBodyResult e r))
  : HostIO a (Result ResourceError (ResourceBracketResult e r)) visits [FS]
proc monotonic_timer_arm (a : Auth) (timer : Resource ResourceKind.MonotonicTimer)
  (first : Deadline) (period : Option Int)
  : HostIO a (Result ResourceError Unit) visits [FS]
proc monotonic_timer_disarm (a : Auth) (timer : Resource ResourceKind.MonotonicTimer)
  : HostIO a (Result ResourceError Unit) visits [FS]
proc monotonic_timer_take (a : Auth) (timer : Resource ResourceKind.MonotonicTimer)
  : HostIO a (Result ResourceError (Nonblocking UInt64)) visits [FS]
```

`with_monotonic_timer` acquires through `PrivateMonotonicTimerOpen a`.
`private_monotonic_timer_after_acquire` follows the counter bracket and
settles through `PrivateBracketRelease a ResourceKind.MonotonicTimer`.
Settlement uses the existing host `ResourceRelease`, not a new operation.

**Host and checked operations.** Append these operations in order after
`EventCounterTake` in `HostOpV1`, in the readiness family `0x09`:

| Host operation | Code | Decimal | Resource inputs | Request operands | Request tag |
|---|---|---|---|---|---|
| `MonotonicTimerOpen` | `0x0909` | 2313 | none | none | 73 |
| `MonotonicTimerArm` | `0x090A` | 2314 | `Target(timer)` | `first: Option<u64>`, `period: Option<Option<u64>>` | 74 |
| `MonotonicTimerDisarm` | `0x090B` | 2315 | `Target(timer)` | none | 75 |
| `MonotonicTimerTake` | `0x090C` | 2316 | `Target(timer)` | none | 76 |

The canonical requests are `MonotonicTimerOpen`, `MonotonicTimerArm`
with the two operands shown above, `MonotonicTimerDisarm` and
`MonotonicTimerTake`. Arm encodes `first` then `period` after tag 74,
using the existing option encoding at each layer. The other requests
consist of their tag alone. Encode `first` as `Some(d)` for a deadline
payload `0 ≤ d < 2^64` and `None` otherwise. Encode no period as `None`;
a supplied period outside `0 ≤ p < 2^64` as `Some(None)`; and any
supplied period in range as `Some(Some(p))`. Zero is encoded and refused
by the host; it is not converted to an absent period.

Open replies `ResourceAcquired` with kind `MonotonicTimer`; Arm and
Disarm reply `Unit`, never `WouldBlock`. Take uses the `EventCount(u64)`
and `WouldBlock` replies from §1.16.5, including their existing tags
and encodings. Only Take joins those reply admission rosters in the
wire and interpreter. A successful count has the same checked
`Nonblocking.Completed UInt64` representation as the counter's take.

Append the private `FSOp` constructors after `PrivateEventCounterTake`:

| Private `FSOp` constructor and operands | `fs_resp` |
|---|---|
| `PrivateMonotonicTimerOpen a` | `Result ResourceError (Resource ResourceKind.MonotonicTimer)` |
| `PrivateMonotonicTimerArm a timer first period` | `Result ResourceError Unit` |
| `PrivateMonotonicTimerDisarm a timer` | `Result ResourceError Unit` |
| `PrivateMonotonicTimerTake a timer` | `Result ResourceError (Nonblocking UInt64)` |

`px12_timer_op_ids` carries these four checked constructor identities
in order, paired with the corresponding host operations. Append the
checked `MonotonicTimer` identity to `px12_kind_ids`. The interpreter
reads `first` through the existing checked `Deadline` and
`MonotonicInstant` identities. Decode `period` by checked `Option`
identity: `None` has its type argument alone, and `Some` has the type
argument and integer payload. Refuse malformed identities or arities;
use the same unsigned-range conversion as for the deadline payload.

**Timer operations and expiry.** Open uses
`timerfd_create(CLOCK_MONOTONIC, TFD_NONBLOCK | TFD_CLOEXEC)`.
A fresh timer is disarmed and has no unread expiry. A failure retains
its I/O identity. Arm takes an absolute §1.15 process `Deadline`, not a
relative delay or wall-clock time. The optional `Int` period is in
nanoseconds, the same unit as the deadline payload.

Arm checks and acts in this order:

1. Admit the timer through ordinary resource admission. A released
   timer is `Closed`. After admission bind only `(Target, timer)`.
2. Refuse an out-of-range first instant (`first = None` in the request)
   with `ResourceHostIO IOError.InvalidInput` before any syscall.
3. Refuse an out-of-range or zero supplied period (`Some(None)` or
   `Some(Some(0))` in the request) with the same error before any
   syscall. Linux interprets a zero interval as one-shot; `Some 0`
   must not silently become a source `None`.
4. Read the process reading `ken_now` using `monotonic_nanoseconds_v1`,
   then the raw `CLOCK_MONOTONIC` reading `raw_now`. Compute in `i128`
   nanoseconds `abs = max(1, raw_now + d - ken_now)`. Set `it_value` to
   `abs` as a `timespec` and `it_interval` to `p`, or to zero if no
   period was supplied. Call `timerfd_settime` with `TFD_TIMER_ABSTIME`
   and no old-value output. On success return `Unit`; on failure
   retain the I/O identity.

The later raw sample biases the translated deadline no earlier than
`d` on the process clock; the separation of the two samples can delay
it. The positive minimum prevents the Linux absolute-zero encoding
from disarming the timer. The translated value is below
`2^65` nanoseconds and its seconds fit `i64`; the kernel accepts far
values and can saturate them. Successful Arm replaces the earlier
schedule and discards all unread expiries from it.

The expiry instants are `d` alone without a period, or `d`, `d + p`,
`d + 2p`, and so on, on the process clock. An expiry is never earlier
than that clock reaching its instant; there is no upper bound on
lateness. An arm at or before the current reading is due immediately.
Take accounts for the missed instants as well as those since the arm:
for a due one-shot the count is `1`; for a past periodic start, the
number of instants due by a reading `now` is `1 + floor((now - d) / p)`.
This counts instants, not readiness reports. Do not infer an exact
periodic count from a previously sampled time or a wait's return.

Disarm admits and binds as Arm does, then calls `timerfd_settime` with
flags zero, an all-zero `itimerspec` and no old-value output. Success
returns `Unit`, including when already disarmed, and discards unread
expiries. A following Take with no intervening arm answers `WouldBlock`.
Other failures retain their I/O identity.

Take admits and binds as Arm does, then reads eight bytes. With no
unread expiry, it uses §1.16.5's empty-take outcome, mapping raw
`EAGAIN` or `EWOULDBLOCK` at the leaf to
`Ok (Nonblocking.WouldBlock UInt64)` before I/O error mapping (§1.13.4).
A successful eight-byte read returns `Ok (Nonblocking.Completed UInt64 n)`
with a nonzero unsigned 64-bit count and resets the unread count to zero.
A periodic timer keeps running. Any other successful read length is
`ResourceError.InvalidBounds`; Linux does not produce one. Other
syscall failures retain their I/O identity. §1.16.5's `UInt64`
representation and `WouldBlock` error boundary apply unchanged.

**Fit and reports.** Only `ReadableInterest` fits a timer. After
admission, `WritableInterest`, `PeerClosedInterest` and
`ChildExitedInterest` yield `ResourceHostIO IOError.InvalidInput`
before Member binding or a syscall. A released timer is `Closed` at
admission, including for registration. The held timer descriptor uses
the existing `EPOLLIN` interest bit and `EPOLLIN`, `EPOLLERR`,
`EPOLLHUP` report mask. A timer does not raise `EPOLLOUT`. All three
modes fit; Take is its nonblocking drain. Pipes and children remain
`LevelTriggered` only.

- `LevelTriggered` reports `MemberReady tag ReadableInterest` while
  at least one expiry is unread. A fresh, disarmed or drained timer
  supplies no readiness event until an expiry is unread.
- `EdgeTriggered` reports the first unread expiry after registration
  or a take. Unlike successive adds to an event counter, further
  periodic expiries before a take accumulate in the count without
  another edge report. After a take the next expiry produces a new edge.
- `OneShot` reports once, then stays silent for ordinary readiness
  until `readiness_rearm`. Re-arm with expiries still unread makes the
  next wait report readiness. This re-arms the registration, not the
  timer schedule, and does not discard the unread count.

Closing a registered timer removes its descriptor from epoll. Unless
already deregistered, the wait sweep reports `MemberReleased tag` once
and retires the registration (§1.16.3). Spec 71 §2.3 supplies the timer
lifetime plan. Signal-driven cancellation remains out of scope.

**Error context.** In `Capability.System.Error`, append
`OpenMonotonicTimer`, `ArmMonotonicTimer`, `DisarmMonotonicTimer` and
`TakeMonotonicTimer` to `ReadinessOperation` after `TakeEventCounter`,
in that order. Open, Arm and Take are `NonIdempotent`: they acquire,
replace a schedule and discard intervening expiries, or consume the
unread count, respectively. Disarm is `Idempotent`. Append the nullary
`MonotonicTimerResource` after `EventCounterResource` in `ResourceRef`;
it contains no token or descriptor. Wrap `ResourceHostIO` with
`MkSystemError`, using `ReadinessOp` with the matching case,
`MonotonicTimerResource`, the original `IOError` and `NoSafeContext`.
Other `ResourceError` cases remain resource errors; no `IOError` case
is added.

**Lane and C ABI (increment B).** All four operations are nonambient,
require no grant and use the `Fs` family (`[FS]`). They are
`NativeTested`, with C ABI availability `native`, on the same shared
executor as the interpreter. The C ABI catalog entries after
`EventCounterTake` use these request records:

| Operation | Code | Request record | Fields |
|---|---|---|---|
| `MonotonicTimerOpen` | `0909` | `UnitRequestV1` | none |
| `MonotonicTimerArm` | `090A` | `MonotonicTimerArmRequestV1` | `uint64_t timer; uint64_t first; uint64_t first_in_domain; uint64_t period; uint64_t period_kind;` |
| `MonotonicTimerDisarm` | `090B` | `MonotonicTimerRequestV1` | `uint64_t timer;` |
| `MonotonicTimerTake` | `090C` | `MonotonicTimerRequestV1` | `uint64_t timer;` |

The five-field Arm record replaces the old record. There is no second
size-selected form. The C catalog and probe attest the record's size,
alignment and each field offset in the given order. Decode `timer` as
`Target(timer)` and the other fields as the existing canonical operands:

| Discriminant | Required payload | Canonical operand |
|---|---|---|
| `first_in_domain = 1` | any `first` | `first = Some(first)` |
| `first_in_domain = 0` | `first = 0` | `first = None` |
| `period_kind = 0` | `period = 0` | `period = None` |
| `period_kind = 1` | `period = 0` | `period = Some(None)` |
| `period_kind = 2` | any `period`, including zero | `period = Some(Some(period))` |

A wrong record layout, any other discriminant, or a nonzero payload where
zero is required is malformed at the ABI (`Err(-1)`). Valid records with
`first = None`, `period = Some(None)` or `period = Some(Some(0))` are
not ABI errors. Pass those operands to the shared executor: it admits
the resource first, so a released timer returns `Closed` before an
operand could produce `ResourceHostIO IOError.InvalidInput`. An admitted
timer with those operands returns `InvalidInput` before any syscall.

Open's resource reply becomes `Ok` of a token of the checked
`MonotonicTimer` kind. Arm and Disarm accept the unit reply as
`Ok MkUnit` and do not admit WouldBlock. Take uses the C count and
WouldBlock mappings of §1.16.5, with the same unsigned count lowering,
selected alternative and resource-error route. Native code marshals
the request and decodes the reply; the executor alone performs the
§1.16.6 clock translation and returns the kernel's eight-byte count.
There is no native clock resampling, count reconstruction, or counting
of readiness reports. No existing kind's interests, report masks,
events or wire encodings change. No §1.15 clock operation changes, and
no second thread, signal handler, wall clock, kernel rule or trusted
postulate is introduced.

#### 1.16.7 Signal claims

**Kind and public surface.** Append `ResourceKind.SignalClaim` after
`MonotonicTimer` as the fourteenth resource kind. Its host counterpart
`ResourceKindV1::SignalClaim` is last in the kind catalog, with wire and
C ABI catalog tag 13 (`resource_kind.SignalClaim`). The
`ResourceOwnerV1::SignalClaim` owner holds the descriptor and two bit
sets: `claimed` for the signals in the claim and `added` for the signals
newly blocked by it. Insert it through normal owner insertion
with `RightSet::NONE` and no originating grant, not through socket-owner
insertion.

Strict source imports `Signal`, its five constructors and both
procedures from `Capability.System.Readiness`. The prelude declares
`Signal` immediately after `Nonblocking`, before the private `FSOp`
constructors that use it. A claim changes only how the program's own
process receives signals. The claim operations send nothing and touch no
other process, so they visit `[FS]` like the counter and timer, without
a grant. No authority, capability, row label or program-admission
rule is added.

```ken
data Signal = Hangup | Interrupt | User1 | User2 | Terminate

proc with_signal_claim (a : Auth) (e : Type) (r : Type) (signals : List Signal)
  (body : Resource ResourceKind.SignalClaim -> HostIO a (ResourceBodyResult e r))
  : HostIO a (Result ResourceError (ResourceBracketResult e r)) visits [FS]
proc signal_claim_take (a : Auth) (claim : Resource ResourceKind.SignalClaim)
  : HostIO a (Result ResourceError (Nonblocking Signal)) visits [FS]
```

Only these five signals are claimable. The host maps them to `SIGHUP`,
`SIGINT`, `SIGUSR1`, `SIGUSR2` and `SIGTERM` through the OS constants,
not platform-specific numeric literals. There is no numeric claim
operand. Uncatchable `SIGKILL` and `SIGSTOP`, Ken-reserved `SIGPIPE`,
`SIGSEGV`, `SIGBUS`, `SIGABRT` and `SIGCHLD`, and glibc's internal
signals 32 and 33 are unrepresentable as claims, not runtime refusal
cases. Other signals are outside this contract; an unsupported signal
name is not a constructor of `Signal`.

The bracket acquires through `PrivateSignalClaimOpen a signals`.
`private_signal_claim_after_acquire` follows the timer bracket and
settles through `PrivateBracketRelease a ResourceKind.SignalClaim`.
Settlement uses `ResourceRelease`; there is no new release operation.

**Operations and wire.** Append both operations after `MonotonicTimerTake`
in the readiness family `0x09`, in this order:

| Host operation | Code | Decimal | Resource inputs | Request operands | Request tag |
|---|---|---|---|---|---|
| `SignalClaimOpen` | `0x090D` | 2317 | none | `signals: u8` | 77 |
| `SignalClaimTake` | `0x090E` | 2318 | `Target(claim)` | none | 78 |

`SignalV1` indices 0–4 follow the five constructor declarations in
order. The canonical request `SignalClaimOpen { signals: u8 }` carries
one byte after its tag, with bit `i` denoting index `i`. The wire accepts
any byte; the host checks the set. `SignalClaimTake` has only its tag.
Open replies `ResourceAcquired` with kind `SignalClaim`. Take replies
`SignalReceived(SignalV1)` or the existing `WouldBlock` (tag 21).
`SignalReceived` appends reply tag 23 followed by the signal's index
byte; an index outside 0–4 is malformed. The wire and interpreter admit
`SignalReceived` only for `SignalClaimTake`. Only Take, not Open, joins
the `WouldBlock` admission roster. Existing request and reply encodings
stay unchanged.

Append the checked private `FSOp` constructors after
`PrivateMonotonicTimerTake`:

| Private `FSOp` constructor and operands | `fs_resp` |
|---|---|
| `PrivateSignalClaimOpen a signals` | `Result ResourceError (Resource ResourceKind.SignalClaim)` |
| `PrivateSignalClaimTake a claim` | `Result ResourceError (Nonblocking Signal)` |

`px12_signal_op_ids` carries both checked constructor identities in
operation order; `px12_kind_ids` appends the kind in its fourth slot.
For Open, decode the list by its checked `Nil` and `Cons` identities
and each element by its checked nullary identity in `px12_signal_ids`,
not by spelling. Refuse malformed shapes. Fold duplicate constructors
into the same bit. On Take, reify `SignalReceived` with the checked
`Completed`, the `Signal` former and the corresponding checked
`Signal` constructor. Reify `WouldBlock` at the same checked `Signal`
type, using the existing `Nonblocking` identity.

**Opening, taking and releasing.** Open checks and acts in this order:

1. An empty set or any bit 5–7 gives `ResourceHostIO IOError.InvalidInput`
   before a syscall. In particular, `[]` is refused, but `[User1, User1]`
   denotes the same set as `[User1]`.
2. An overlap with any live claim gives
   `ResourceHostIO IOError.AlreadyExists` before a syscall. A disjoint
   second claim is allowed. The process-wide registry keeps live claimed
   sets disjoint, so each signal has at most one reader.
3. Create `signalfd(-1, mask, SFD_NONBLOCK | SFD_CLOEXEC)`. A failure
   retains its I/O identity without changing the thread's mask.
4. Block the claimed signals on the program thread with `pthread_sigmask`.
   Record as added only those signals not already blocked there. The
   claim starts when this block succeeds: a signal delivered between
   descriptor creation and blocking still follows its disposition.
   Record the claimed and added sets and insert the owner.

Take admits the claim (`Closed` if released), binds only
`(Target, claim)`, then reads one 128-byte `signalfd_siginfo` record.
With no unread signal, use §1.16.5's empty-take ruling: decide raw
`EAGAIN` or `EWOULDBLOCK` in the leaf before I/O error mapping and
return `Ok (Nonblocking.WouldBlock Signal)`. A full record for a
claimed signal returns `Ok (Nonblocking.Completed Signal s)`, where
`s` is the mapped signal. Any other successful read length or a signal
outside the claim gives `ResourceError.InvalidBounds`; Linux does not
produce either for this descriptor. Other errors retain their I/O
identity. `WouldBlock` is not an error or retry class (§1.13.4).

A take consumes one unread claimed signal. Another delivery of the
same signal while it is unread coalesces; it is not queued again.
Order among distinct unread signals is unspecified. The claim can
read a blocked signal even when its inherited disposition is `SIG_IGN`.
The result contains only the `Signal`, not a sender pid or other
metadata: a forwarded signal's sender would be the CLI parent.

Settlement and every other owner-drop path, including host teardown,
perform the same sequence: drain to `EAGAIN` and discard the unread
signals, close the descriptor, unblock exactly the added set, and
remove the claim's registry bits. Previously blocked signals stay
blocked. A claimed signal that arrives after the drain but before
unblocking follows its disposition at unblock if the claim added its
block. Claim, take, wait and release run on the program thread: the
mask is per-thread and signalfd readiness is evaluated for the waiting
thread. See §1.10 for the worker and parent posture and the child-mask
exception, and §1.15 for uncancellable sleep.

**Fit and reports.** Only `ReadableInterest` fits a signal claim, in
all three modes. Admission comes first (`Closed` if released).
`WritableInterest`, `PeerClosedInterest` and `ChildExitedInterest`
return `ResourceHostIO IOError.InvalidInput` before Member binding or
a syscall. Register the held descriptor with `EPOLLIN` and the existing
report mask (`EPOLLIN`, `EPOLLERR`, `EPOLLHUP`). The descriptor does not
raise `EPOLLOUT`.

- `LevelTriggered` reports `MemberReady tag ReadableInterest` on
  successive waits while a claimed signal is unread.
- `EdgeTriggered` reports delivery of a claimed signal not already
  unread. A repeat of the same still-unread signal coalesces and does
  not report again; a different newly pending signal reports. After
  takes drain the claim, another delivery reports.
- `OneShot` reports once, then no ordinary readiness until
  `readiness_rearm`. A re-arm with signals still unread makes the
  next wait report readiness.

Closing a registered claim removes its descriptor from epoll. Unless
already deregistered, the wait sweep reports `MemberReleased tag` once
and retires it, armed or not (§1.16.3). Its lifetime plan is in spec 71
§2.3. Existing kinds' interests, mode fits and events do not change.

**Error context.** In `Capability.System.Error`, append `ClaimSignals`
and `TakeSignal` to `ReadinessOperation` after `TakeMonotonicTimer`,
in that order. Both are `NonIdempotent`: one acquires and the other
consumes. Append the nullary `SignalClaimResource` after
`MonotonicTimerResource` in `ResourceRef`; it carries no token or
descriptor. Wrap only a `ResourceHostIO` cause with `MkSystemError`,
using `ReadinessOp` with the matching case, `SignalClaimResource`, the
original `IOError` and `NoSafeContext`. No `IOError` case is added.

**Lane and C ABI.** `SignalClaimOpen` and `SignalClaimTake` are nonambient
and `NativeTested`, admitted for interpreter and native execution without a
grant ([host operation registry]). Both lanes use the opening, taking and
release rules above. A quiet claim returns `WouldBlock` in either lane
([quiet-claim parity test]); a claim may also be registered for native
readiness ([signal-claim tests]). Signal delivery to a native artifact goes
directly to that process, not through the `ken run` parent (§1.10).
Availability of these operations does not imply native support for other
operations a program uses.

The [C ABI catalog] places these `native` rows after `MonotonicTimerTake`:

| Operation | Code | Request record | Fields |
|---|---|---|---|
| `SignalClaimOpen` | `090D` | `SignalClaimOpenRequestV1` | `uint64_t signals;` |
| `SignalClaimTake` | `090E` | `SignalClaimRequestV1` | `uint64_t claim;` |

The native operation gate admits both. Open decodes with no resource
input and converts the field to the canonical `u8` mask, rejecting a value
that does not fit before the host checks the set. Take decodes with
`Target(claim)` and no canonical request operand. In `HostReplyV1`,
`SignalReceived` uses tag 15 with the signal index (0–4) in `detail`;
`WouldBlock` uses tag 14 with zero detail. These are C ABI tags, not the
canonical wire tags above. Take maps them to the checked `Completed`
and `WouldBlock` alternatives, respectively ([C ABI vectors] and
[native signal lowering]). The claim uses no signal handler, kernel rule
or postulate.

[native posture test]:
  ../../crates/ken-cli/tests/abi_s5_terminal_signal_disposition.rs
[signal-claim tests]:
  ../../crates/ken-cli/tests/px12_readiness_wait/signal_acceptance.rs
[quiet-claim parity test]: ../../crates/ken-cli/tests/px12_readiness_wait.rs
[claim owner]: ../../crates/ken-host/src/effect_v1/signal.rs
[host operation registry]: ../../crates/ken-host/src/effect_v1.rs
[C ABI catalog]: ../../crates/ken-host/effect_abi_v1.catalog
[C ABI vectors]: ../../crates/ken-host/src/abi_v1/px11_inc1_tests.rs
[native signal lowering]:
  ../../crates/ken-runtime/src/cranelift_backend/lowering/effects.rs

### 1.17 Host system facts

`Capability.System.Host` provides nine independent operations for reading
facts about the host system, the calling process and the account database:

```text
proc system_names (a : Auth)
  : HostIO a (Result IOError SystemNames) visits [System]
proc system_processors (a : Auth)
  : HostIO a (Result IOError SystemProcessors) visits [System]
proc process_identity (a : Auth)
  : HostIO a (Result IOError ProcessIdentity) visits [System]
proc user_by_number (a : Auth) (number : Int)
  : HostIO a (Result IOError (Option UserAccount)) visits [System]
proc user_by_name (a : Auth) (name : Bytes)
  : HostIO a (Result IOError (Option UserAccount)) visits [System]
proc group_by_number (a : Auth) (number : Int)
  : HostIO a (Result IOError (Option GroupAccount)) visits [System]
proc group_by_name (a : Auth) (name : Bytes)
  : HostIO a (Result IOError (Option GroupAccount)) visits [System]
proc user_groups (a : Auth) (name : Bytes)
  : HostIO a (Result IOError (Option (List Int))) visits [System]
proc niceness (a : Auth)
  : HostIO a (Result IOError Int) visits [System]
```

Each of the five response types below has one scoped constructor. The
table lists the fields in constructor order, including their types.

| Answer constructor | Fields, in order |
|---|---|
| `SystemNames.MkSystemNames` | System name, node name, release, version, machine; five `Bytes` fields. |
| `SystemProcessors.MkSystemProcessors` | Processors the calling thread may run on, then processors configured on the system; two `Int` counts. |
| `ProcessIdentity.MkProcessIdentity` | Real user ID, effective user ID, real group ID, effective group ID (four `Int` values), then supplementary group IDs (`List Int`) in the order supplied by the system. |
| `UserAccount.MkUserAccount` | Name (`Bytes`), user ID, ID of the user's own group (two `Int` values). |
| `GroupAccount.MkGroupAccount` | Name (`Bytes`), group ID (`Int`). |

The five types are checked floor families; source names their constructors
only through the qualified paths above. The catalog module has one reader
per field with a checked law that the reader returns that field.

The names come from `uname`. Each field contains the octets up to, but not
including, the first zero; the host does not decode them. Processor counts
come from the calling thread's affinity mask and the configured processor
count (`sysconf(_SC_NPROCESSORS_CONF)` on Linux), respectively. A configured
count below one gives `Err IOError.Unsupported`. The identity fields are
numeric IDs, not names resolved from them; saved user and group IDs are
not part of the answer.

`niceness` gives the niceness of the program, from -20 to 19. A higher
number is a lower priority. A value outside that range gives
`Err IOError.Unsupported`. The operation is `SystemNiceness` (`0x0A07`),
after `SystemUserGroups`. Changing it is not a system fact (§1.11.5).

Each call reads its own fact anew. Neither lane keeps answers across calls
or substitutes values collected at admission. For the four system and
process readings above, a system call failure gives `Err` with the
system's error mapped to `IOError`; it never gives a partial answer or a
fabricated value in `Ok`. These operations take no path or resource and
return neither `FileError` nor `ResourceError`.

The five account look-ups ask the system's account database (ADR 0020).
`Ok None` says that the database has no such account. A number outside 0
to 2^32 − 1 and a name with a zero octet belong to no account and give
`Ok None` without a look-up. If several accounts share a number or a name,
the database decides which one answers. A record may carry another
spelling of the name than the one asked. Names are octets and are not
decoded.

`user_groups` gives the IDs of all groups of the user with that name,
the user's own group among them, in the order of the system. An ID can
appear twice. The host checks that the group database can be read before
it asks for the list. If one of several configured sources fails later,
the list can lack what only that source knows. `Ok None` says that there
is no such user.

A failed look-up gives `Err` with the system's error, so
`Err IOError.NotFound` means that the database itself is missing, not the
account. A user record over 1 MiB, a group record over 16 MiB, or more than
65,536 groups gives `Err (IOError.Other 34)`. A record that the host cannot
trust gives `Err IOError.Unsupported`. A system whose configuration names
only sources that it does not have can answer as if no account existed;
the host cannot tell the two apart.

The system's configuration decides who answers. That can be a server,
which then learns the name or number asked for, and a look-up has no time
limit. The host keeps no answer between calls. No answer grants or selects
authority.

The `System` family is ambient (§36 §2.5). Its first three host operations
are `SystemNames` (`0x0A01`), `SystemProcessors` (`0x0A02`) and
`SystemIdentity` (`0x0A03`), in that order. The account host operations are
`SystemUser` (`0x0A04`), `SystemGroup` (`0x0A05`) and `SystemUserGroups`
(`0x0A06`), after `SystemIdentity`. The first two carry whether they ask
by name, then a number and a name, of which the unused one is `0` or empty.

Their constructors are appended to `FSOp` but carry no `Cap` argument;
the `System` label uses that existing carrier without extending
`AmbientOp` or granting filesystem authority. The label
shows that a program asks for a system fact, not what the program does with
the answer. Neither the operation nor its reply grants a capability.

### 1.18 Holding a standard stream

`Capability.System.Resource` exports `withStandardStream` beside
`withResource`:

```text
proc withStandardStream (a : Auth) (e : Type) (r : Type) (stream : ConsoleStream)
    (body : Resource ResourceKind.FsHandle → HostIO a (ResourceBodyResult e r))
  : HostIO a (Result IOError (ResourceBracketResult e r)) visits [Console, FS]
```

The stream selects the current standard input, output, or error descriptor.
The bracket acquires an `FsHandle` by duplicating that descriptor, with
close-on-exec set and a descriptor number of at least 3. It opens no path.
If duplication fails, acquisition returns `Err` with the system error
mapped to `IOError`; the body is not called. On success the bracket uses
the existing body and release outcomes of `ResourceBracketResult`.
Release closes only the duplicate and leaves the original stream open.
A stream that was closed at startup is already `/dev/null` (§1.10); the
bracket does not return a special closed-stream error for it.

| Stream | Handle rights |
|---|---|
| `ConsoleStream.Stdin` | Read and metadata |
| `ConsoleStream.Stdout`, `ConsoleStream.Stderr` | Metadata only |

The bracket takes no `Cap` argument. The rights are independent of the
program's FS authority: `NoAccess` suffices. The handle has no originating
grant, so revoking an FS grant does not end it. There is no write or
directory-enumeration right. An otherwise valid `writeAt` or `writeNext`
on held standard input, or `readAt` or `readNext` on held standard output
or error, returns `ResourceError.RightNotHeld`. A file-backed mapping
of held standard input needs only the read right, for both protections
of §1.9. A
`MappingProt.ReadWrite` mapping is private, so a write to it does not reach
the file. The mapping has no originating grant either.

`resourceMetadata` describes the held object at the time of each call,
including its current size, device and inode where supplied by the existing
metadata contract. It does not report a kind inferred from the stream's
name. The duplicate shares the stream's position with `ConsoleOp.Read`
(`read`) and with every process holding that same stream. `readNext` on
held standard input reads from and advances this shared position by the
octets it transfers. `readAt` and `readRange` use their ordinary
positioned-read semantics and do not move the position. A positioned read
may read earlier octets of the same open file, including octets the parent
has already read. It cannot open another file and does not add a seek
operation.

For a positive, otherwise valid `readAt` request at offset zero on held
standard input, the Linux results below use the existing `FileKind` and
`ResourceError` families. The read column describes an actual transfer
attempt, not a zero-length short circuit. An error in that column is the
payload of `Err`.

| Standard input object | Metadata kind | Read at offset zero |
|---|---|---|
| Readable regular file | `KFile` | Octets starting at zero, or end if empty |
| Pipe | `KFifo` | `ResourceHostIO (IOError.Other 29)` (`ESPIPE`, illegal seek) |
| Terminal | `KCharDevice` | `ResourceHostIO (IOError.Other 29)` (`ESPIPE`) |
| Socket | `KSocket` | `ResourceHostIO (IOError.Other 29)` (`ESPIPE`) |
| `/dev/null`, including a replacement for closed input | `KCharDevice` | End |
| Directory | `KDirectory` | `ResourceHostIO IOError.IsDirectory` (`EISDIR`) |
| Regular file open only for writing | `KFile` | `ResourceHostIO (IOError.Other 9)` (`EBADF`) |

`FsOpenStandardStream` (`0x0318`) is the host operation, with label `FS`.
The checked operation is a private constructor of `FSOp`; it carries one
`ConsoleStream` and no `Cap`. The bracket's row is `[Console, FS]`
(§36 §2.1); neither the operation nor the bracket adds a `ConsoleOp` case.

## 2. The FFI surface — the `foreign` declaration

A **`foreign`** declaration binds a Ken name to an external (C-ABI) symbol,
giving it a **Ken type** and a **declared effect row**. It is the one surface
form that crosses out of the checked language, so it is built to make that
crossing **typed, effect-rowed, and visible** — never an untyped escape hatch.

```
foreign c_sqrt : Float → Float
  = symbol "sqrt"  library "m"  pure

foreign os_write : Int32 → Bytes → Int  visits [FS]
  = symbol "write"  library "c"
```

### 2.1 The declaration form (grammar + elaboration entry)

The `foreign` form extends the V0/`33` declaration grammar:

```
foreign-decl ::= "foreign" ident ":" type effect-row? "=" foreign-body
foreign-body ::= "symbol" string ("library" string)? "pure"?
effect-row   ::= "visits" "[" label ("," label)* "]"      -- 36 §1
```

- A `foreign` decl carries four things: a Ken **type** `T`, a **declared effect
  row** `ρ` (`visits [...]`; `pure` is the surface spelling of the **empty row**
  `ρ = ∅`), a C **symbol** name, and an optional **library**.
- `pure` and a non-empty `visits ρ` are **mutually exclusive**: `pure ≡ visits
  []`. A decl with neither defaults to `pure` (empty row) — and is then subject
  to §3.4 (a world-touching symbol with no row is the named residual, not a
  silent pass).
- **Spelling deferral (`OQ-syntax`, defer-spelling-not-concept).** The exact
  surface tokens (`foreign`/`symbol`/`library`/`pure`/`visits`) are reserved
  keywords whose literal spelling the build team finalizes; what is **locked
  here** is the **structure** (type + row + symbol + library), the **type+row
  obligation**, and the **postulate wiring** (§2.3). Conformance pins the
  structure and `(oracle)`-tags the literal keyword (assert-at-locked-
  granularity).

### 2.2 C-ABI marshalling (reuses L6)

A call to a `foreign` marshals Ken values to/from their C-ABI representations
following the primitive lowering (`41 §1`):

| Ken type | C-ABI representation | Source |
|---|---|---|
| scalars `Int*`/`UInt*`/`Float*`/`Bool`/`Char` | the named machine type (`i64`/`f64`/`i1`/`u32`/…) | `41 §1` typed immediates |
| `Bytes` | **`(ptr, len)`** — a pointer + length pair | L6 `§1.1`, `41 §1` |
| handle / `section` | runtime-defined opaque handle | `41 §1`, `44` |

- `Bytes` ↔ `(ptr, len)` is the **L6 boundary** (`§1.1`) — L7 **rides it, does
  not re-derive** (guardrail). L6 keeps that boundary clean and explicit
  precisely so this marshalling needs no rework.
- Marshalling is a **runtime-lowering** concern (`41`), **not a kernel rule**:
  the kernel sees only the `foreign`'s assumed Ken type (§2.3); the (ptr,len) /
  scalar lowering happens at the call in the runtime, below the trusted
  boundary.
- The FFI is **general** — any C-ABI symbol — **not** a fixed allowlist of
  externals. Generality is safe because every use is an explicit, *listed*
  concession (§3).

### 2.3 Elaboration — a `foreign` is a postulate

A `foreign f : T visits ρ = symbol "…"` elaborates to a **postulate** of the
rowed Ken type. The defensive elaboration entry:

```
elabForeign(Σ, ⟨ foreign f : T visits ρ = symbol s library l [pure] ⟩):
  T'  := elabType(·, rowed(T, ρ))      -- the latent-row type A →[ρ] B (36 §1); pure ⇒ ρ=∅
  id  := declare_postulate(Σ, f, [], T')  -- required label = foreign declaration name
  recordForeign(id, symbol = s, library = l, row = ρ)   -- elaborator-side link/marshalling record
  bind f ↦ id
```

- The kernel admits `f` as an **opaque constant** `f : T'` (`11 §4`: an opaque
  constant blocks δ and "is how axioms, **FFI signatures**, and abstract
  interfaces are represented") — there is **no body to unfold**, and it is
  **recorded in `trusted_base()`** (`18 §4.2`, the `declare_postulate` contract:
  "`id` admitted opaque; recorded in the trusted base").
- **No new kernel rule** (guardrail). `declare_postulate` is the **existing**
  kernel API (`18 §4.1`); the type+row is ordinary `36 §1` machinery; the
  symbol/library/marshalling is an **elaborator-side** record consulted by the
  runtime, never by the kernel. L7 adds **zero** kernel formation rules (the
  level-discipline reconcile is therefore trivially a pass — no new universe or
  former appears).

## 3. The trust boundary (the load-bearing part)

FFI is where Ken's guarantees **stop**. The discipline marks that frontier
**honestly and structurally**: every foreign is assumed, *listed*, effect-rowed,
and capability-gated — and the one soundness gap the type system cannot
mechanically close is **named** (§3.4), never hidden.

### 3.1 Foreign-as-listed-postulate → the trusted base (the honesty headline)

This is the load-bearing AC2 mechanism — the honesty-about-the-boundary
principle made structural.

- A `foreign` postulate (§2.3) is in `trusted_base()` (`18 §5`).
- A verified **artifact's** `trusted_base_delta` (`25 §3`) is the set of
  `trusted_base()` postulates its checked content **transitively depends on** —
  its **dependency cone**. The B1 export (`71`) computes it from
  `trusted_base()` membership over the artifact's verified content.
- **Resolve the silence — "relies on" is by *use*, not *declaration*.** A
  `foreign` decl in scope is **not** itself a reliance; what lists `os_write` in
  an artifact's delta is a verified definition that **calls** `os_write`. A
  `proc` that calls it has `os_write` in its delta; a `proc` that does not is
  **absent** from it — even with the `foreign` decl visible in the same module.
  The honesty property ranges over **the foreign functions the verified content
  reaches**, exactly as `18 §5` reads `trusted_base()` ("the assumptions a given
  program *depends on*") and `71 §2.1` reads the boundary ("which foreign
  functions it *relies on*"). (Pinning this at the source so the conformance
  author nets reliance-by-call, not the vacuous decl-lists-itself.)
- The B1 export projects every `trusted_base_delta` postulate into the **`P`
  (assumptions)** field, tagged `tested`, under the **FFI boundary-label** case
  (`71 §2.1` names "FFI" among the boundary labels feeding `P`; invariant I2,
  `71 §3.1`). So **a verified artifact's exported contract lists exactly the
  foreign functions it relies on — visible, not hidden.**
- **AC2 flips on dependency:** relied-on ⇒ the foreign's postulate is a `P`
  entry; not-relied-on ⇒ absent (and the export hash changes, `71 §3.3`).
  Conformance routes a **real** `foreign` decl through the **real** B1 export
  and observes the foreign in `P` — never a synthetic trust-base literal. This
  is the **FFI instance** of B1's assumption-visibility (subsumes
  `export/removing-assume-shrinks-P`, `71 §3.1` I2 — subsume-don't-proliferate).

### 3.2 `pure` is a claim, not a check — projects to *trusted*, never `Q`

The kernel **cannot check C**. A `foreign`'s type — including a `pure`
(empty-row) claim of referential transparency — is **assumed**, never verified;
it is part of the trusted boundary, and is the AC3 mechanism.

- **The no-over-claim projection (`71` I1).** A `foreign`'s assumed guarantee is
  a **postulate** of its type, so its goal **is** a member of `trusted_base()`.
  By the structural discriminator (`21 §5.4`, `71 §2.1`: a claim is `Q` **iff**
  its certificate `check`s **and** its goal is **not** a `trusted_base()`
  postulate) it can **never** project to `Q`. A `pure foreign`'s guarantee lands
  in **`P`/trusted** (`tested`), **never** kernel-certified `Q`. **Under-claim
  is the safe direction**: filing the assumed claim as `Q` would over-claim a
  kernel certification that does not exist.
- This is the FFI instance of the **trusted-by-typing-is-not-`Q`** discipline
  (cf. Sec1's declassify edge, B1's I1): a guarantee resting on a **trusted
  meta-claim** ("the C symbol is referentially transparent") is **not
  kernel-proved**, so it projects to *trusted*, not `Q`.
- A **wrong `pure`** is a soundness bug **confined to that postulate — and it is
  *listed*** (§3.1): even an incorrect purity claim cannot masquerade as proved,
  and the assumption itself is visible in `P`.
- **Discriminating, not green-vs-green.** *Nothing* about a foreign is ever in
  `Q`, so "the foreign is absent from `Q`" alone is vacuous. The net is the
  **pair on the same artifact**: a genuinely kernel-proved Ken-side
  postcondition (an `fn` wrapping the foreign, whose `ensures` over the
  *marshalling* — not the C body — discharges) projects to **`Q`** **while** the
  foreign's assumed `pure`/type claim projects to **`P`** — the field tracks
  **kernel-provedness**, not the `pure` keyword. The bug (trust the `pure`
  annotation, bucket it as a guarantee) lands the assumption in `Q` → red.
  (Reuses B1 EX-A's proved↔assumed pair, here
  `kernel-proved`↔`foreign-assumed`.)

### 3.3 Boundary contracts → runtime-checked assertions

A `requires`/`ensures` on a `foreign` is a proposition over an **opaque**
postulate (the AC4 mechanism).

- Where it is **statically unprovable** (the kernel has no body to reason
  about), it lowers to the **`tested`** epistemic status (`21 §5.2`): a
  **runtime-checked, fail-fast assertion** at the call boundary, **plus** a
  visible `P`/`tested` entry in the assumption boundary. This is **the** place
  runtime contracts earn their keep (`21 §5.2` names exactly "boundaries, FFI,
  untrusted input"): an unverifiable boundary becomes a **fail-fast** one rather
  than a silently-assumed one.
- **Structural, not "accepts."** Conformance observes the **emitted runtime
  check** (the lowered assertion exists at the call site) + the `tested` `P`
  entry — never merely that the program compiles (the discriminating-output
  discipline). A `foreign` `ensures` that **is** statically discharged (proved
  over the Ken-side marshalling) needs no runtime check and may reach `Q`
  (§3.2); the **unprovable** one **must** emit the runtime check — the two faces
  flip on static provability.

### 3.4 Effects are mandatory — and the one residual the discipline cannot catch

The AC5 mechanism: a catchable flip plus the single named gap (the honest limit,
`64`).

- **The catchable flip (the net).** A world-touching `foreign` carries its
  effect row (§2.1). A caller that performs the foreign's effect **without**
  declaring the matching row in its own signature is an **EFFECT-ESCAPE** static
  error (`36 §1.4`: `ρ_inf ⊄ ρ_decl`) — the **same** escape check L6 I/O rides
  (`§1.3`), **not** a new gate. A `proc` calling `os_write` (`visits [FS]`)
  without `[FS]` in its declared row is **rejected**; with `[FS]`, it
  **accepts** — a **verdict flip** on a **real** foreign through the **real**
  escape check.
- **The residual (the honest limit).** A `foreign` declared **`pure`** (empty
  row) whose C symbol **actually performs I/O** is the **one** gap the type
  discipline **cannot mechanically catch**: the kernel sees an empty row, no
  caller is forced to declare an effect, and the real I/O is invisible to
  typing. This is a **reviewer-surfaced flag**, **not** a verdict the type
  system flips. It is **mitigated, not eliminated**, by §3.1 — the mis-declared
  foreign is still a *listed* postulate, so the wrong claim is at least
  **visible** in `P`. Name it as the residual; **never** silently treat a
  `pure`-but-effectful foreign as sound (the conformance case asserts it is
  *flagged*, not accepted as a netted verdict).

## 4. Capabilities and least authority (couples Sec2)

A `foreign` world-action requires **two independent concessions**, and dropping
**either** rejects (the AC6 composition with Sec1/Sec2):

1. its **effect row** (`36 §1.4`, §3.4) — *may this code perform this effect*;
   and
2. the **gating capability** — a `Cap_FS`/`Cap_Net`/… token passed at the call
   (`using c : Cap E`, `36 §3`; the authority face, Sec2 `62`) — *is this code
   authorized to perform it*.

- The capability gate is **Sec2's** discipline (`62`): no ambient authority,
  least by default, the cap a real Π value the call needs (`36 §2.5`). A
  `foreign os_write` call in a context holding **no** `Cap_FS` is rejected
  **even if** its `[FS]` row is declared (the authority is missing); a context
  with `Cap_FS` but **no** `[FS]` row is rejected by the escape check (§3.4).
  **Both** are required — the composition keeps the unverified surface of any
  program **explicit and minimal**.
- **The trusted boundary is a small, enumerated set** (guardrail): the verified
  core stays pure; every FFI use is a *listed* foreign postulate (§3.1) **plus**
  an explicit capability — never an ambient escape.

## 5. Honest limits — kernel-checked vs trusted vs the named residual

Where Ken's guarantee sits, per boundary fact — the honest accounting (`64`):

| Boundary fact | Status | Netted by |
|---|---|---|
| The foreign's **Ken type** (arg/result shape, effect row) | **assumed** (postulate, `11 §4`) | listed in `trusted_base_delta` → `P` (§3.1) |
| A **statically-proved** Ken-side contract over the marshalling | **`Q`** (kernel-certified) | kernel `check` (`18 §4.5`) |
| A **statically-unprovable** `requires`/`ensures` on the foreign | **`tested`** | runtime-checked assertion (§3.3) + `P` |
| The **`pure`** / referential-transparency claim | **trusted**, never `Q` (§3.2) | listed; never kernel-certified |
| The **effect row** on the foreign, at call sites | **enforced** | `36 §1.4` escape check (§3.4) — the flip |
| A **`pure`-but-effectful** foreign | **the residual** | reviewer flag only (§3.4) — listed, not caught |

The single honest gap is the last row: the discipline **names** it but cannot
mechanically close it. Everything else is either kernel-checked (`Q`),
runtime-checked (`tested`), or **listed-as-assumed** (`P`) — never hidden. The
goal of the whole chapter is that the unverified surface of any program is
**small, explicit, and enumerable** — not zero (FFI is necessary), but *honest*.

## 6. What WS-L must deliver here (L6, L7)

This WS-L accounting covers §1.1–§1.6 and §2–§5. The additive §1.7
contract is PX8-R/PX8-F work and is not represented here as an L6/L7 delivery.

`Bytes` + binary I/O (effect-tracked, encode/decode to `String`) — **elaborated
in §1.1–§1.6, the L6 deliverable**; lawful, derivable serialization with a
provable round-trip (the **law/interface in §1.5**; the generic derivation is
L8). And
(**L7**, §2–§5): a **general** `foreign` FFI with typed/effect-rowed bindings
and C-ABI marshalling (§2); the trust-boundary discipline — foreign-as-listed-
postulate (§3.1), `pure`-as-claim-not-`Q` (§3.2), runtime contracts at the edge
(§3.3), mandatory effects + the named residual (§3.4); and capability gating
(§4). **No new kernel rule** (§2.3).

**L7 acceptance (AC1–AC5; ties to G6** — ≥1 FFI call in a verified component,
with the trust base showing exactly what is assumed):

- **AC1 — `foreign` binds + marshals.** A `foreign` decl elaborates to a typed,
  effect-rowed postulate (§2.3); a call marshals `Bytes`↔`(ptr,len)` + scalars↔
  machine types (§2.2) — a **structural** assertion on the binding/marshalling,
  not "compiles".
- **AC2 — foreign-as-listed-postulate (honesty headline, discriminating).** An
  artifact that **relies on** `foreign f` (calls it) has `f`'s postulate in its
  `trusted_base_delta` → `P`; one that does **not** is **absent** (§3.1). Routed
  through the **real** B1 export; the verdict flips on **dependency**.
- **AC3 — `pure` projects to *trusted*, never `Q`.** A `pure foreign`'s
  guarantee is assumed → `P`/`tested`, **never** `Q` (§3.2); under-claim is the
  safe direction. A genuinely-proved Ken-side claim in the *same* artifact
  reaches `Q` — the field tracks kernel-provedness, not the `pure` keyword.
- **AC4 — boundary contracts runtime-checked.** A statically-unprovable
  `requires`/`ensures` on a `foreign` lowers to a **runtime-checked** fail-fast
  assertion + a `tested` `P` entry (§3.3) — observe the **emitted** check, not a
  silent assumption.
- **AC5 — effects mandatory (discriminating).** A world-touching `foreign` whose
  effect escapes the caller's declared row is **rejected** (`36 §1.4`); the
  properly-rowed call **accepts** — a verdict flip (§3.4). The **`pure`-but-
  effectful** case is the **named residual** (flagged, not silently accepted as
  sound).

Conformance:
- `../../conformance/surface/bytes-io/` — the L6 `Bytes`/I/O/encode-decode/
  round-trip cases (`§1.6`).
- `../../conformance/surface/ffi-io/` — (L7) AC1–AC5 with per-case verdict/
  structural flip, the **AC2 honesty pair** (relied-on listed / not-relied-on
  absent, through the real export) and the **AC3 pure-not-`Q` pair**, the **AC5
  effects-mandatory flip + the named residual**, the **capability+effect
  composition** (`§4`), and a **G6 serialization round-trip proof** in an
  FFI-using verified component (a `foreign` decl whose postulate shows up in
  `trusted_base_delta`). **QA gate:** AC2/AC3 route a **real** `foreign` through
  the **actual** export/trust-base machinery (postulate listed, never `Q`); no
  synthetic trust-base literal.
