# Concrete grammar

> Status: **DRAFT v0**. Proposal-level (OQ-syntax), except the six-name
> reserved-infix grammar **contract-pinned** by `SPEC-RESERVED-INFIX-NAMES`
> (§1, §3, §6). An EBNF sketch of the surface against the brace form (layout,
> `31 §6`, desugars to this). Normative intent: the *productions that exist*
> (what can be written); exact spellings remain proposal-level unless a section
> fixes them explicitly.

## 1. Compilation units and declarations

```
unit   ::= boundary_hdr? import* decl*
boundary_hdr ::= program_hdr | package_hdr
program_hdr ::= "program" admits_clause? capabilities_clause?
package_hdr ::= "package" admits_clause?
admits_clause ::= "admits" ModPath ("," ModPath)*
capabilities_clause ::= "capabilities" capability_decl ("," capability_decl)*
                        ("," "RootExecution" "Allow")?
capability_decl ::= "FS" ConId string? "FollowWithinScope"?
                  | "Net" net_class+
                  | "Resolve" "Table" string
                  | "Process"
net_class ::= "Loopback" | "Inet" | "Unix"
import ::= "import" ModPath import_suffix?
import_suffix ::= "as" ConId
                | "(" import_item ("," import_item)* ")"
import_item ::= global_name ("as" global_name)?
export_decl ::= "export" ( ModPath selection_list | export_item_list )
selection_list   ::= "(" export_item ("," export_item)* ")"
export_item_list ::= export_item ("," export_item)*
export_item      ::= global_name ("as" global_name)?

value_name ::= ident | operator_name
global_name ::= ident | ConId | operator_name
operator_name ::= operator | reserved_infix_name
reserved_infix_name ::= "≤" | "<=" | "≥" | ">=" | "≠" | "/="
                      | "∧" | "/\\" | "∨" | "\\/" | "∈"

visibility ::= "pub"
decl ::= visibility? decl_core
module_item ::= import | decl
decl_core ::=
    "const" value_name binder* (":" type)? contract* constraint_clause? "=" expr  -- pure value (36 §1.6)
  | "fn"    value_name binder* (":" type)? contract* constraint_clause? "=" expr  -- pure function
  | "proc"  value_name binder* (":" type)? effects? contract* constraint_clause? "=" expr  -- effectful / imperative
  | "def" ConId tyvar* "=" type  -- definition: alias / refinement ("type" reserved)
  | "record" ConId tyvar* "{" field (";" field)* "}" derive?  -- product
  | "data" ConId tyvar* "=" simple_ctor ("|" simple_ctor)* derive?  -- simple sum sugar
  | "data" ConId data_param* ":" data_family data_block derive?  -- inductive family
  | "module" ModPath "{" (module_item ";"?)* "}"
  | export_decl  -- facade or in-scope re-export (33 §3.2, §4)
  | "class" ConId binder* "{" class_field (";" class_field)* "}"  -- typeclass (33 §5, ADR 0008)
  | "instance" ConId atype* constraint_clause? "{" field_assign (";" field_assign)* "}"  -- instance (33 §5, §5.4)
  | "prop" ConId tyvar* binder* ":" type prop_block?  -- proposition family / claim shape
  | "theorem" ident binder* ":" type "=" expr  -- standalone checked proof theorem
  | "axiom" ident ":" type  -- mechanical postulate-declaration sugar
  | "proof" ident "for" path binder* ":" type "=" expr  -- attached proof theorem
  | "foreign" ident ":" type foreign_spec  -- FFI (38)
  | "space" ConId "{" (cell | decl | becomes)* "}"  -- state region (36)
  | "policy" ConId "{" decl* "}"  -- policy module (65) [OQ-syntax]
  | spec_decl  -- prove / law (20)
  | fixity_decl  -- infixl/r N op

cell    ::= "mut" ident ":" type "=" expr           -- mutable space cell (36 §4)
becomes ::= ident "becomes" expr  -- space cell update (36 §4) [OQ-syntax]
constraint_clause ::= "where" constraint_bind ("," constraint_bind)*  -- shared def-path + instance (33 §5.4)
constraint_bind ::= constraint                        -- bare: auto-named `d<v>` (single tyvar); sole-constraint `d` alias
                  | "(" ident ":" constraint ")"      -- explicit named binder, e.g. `(da : DecEq a)`
constraint  ::= ConId atype+                          -- e.g.  DecEq a
binder  ::= "(" ident+ ":" type ")" | "{" ident+ ":" type "}"   -- {…} implicit
field   ::= ident ":" type
class_field ::= field_purity? ident ":" type
field_purity ::= "const" | "fn" | "proc"  -- checked class-field purity (33 §5.2, 39 §6.0)
data_param ::= binder
data_family ::= type                               -- index telescope ending in Type
data_block ::= "where" "{" data_ctor (";" data_ctor)* "}"
simple_ctor ::= ConId arg_types?                   -- e.g.  Cons a (List a)
data_ctor ::= simple_ctor
           | ConId ":" ctor_type                   -- dependent/GADT-like signature
ctor_type ::= ctor_arg "->" ctor_type | type       -- telescope ending in D params indices
ctor_arg ::= binder | type                         -- named/implicit or anonymous
arg_types ::= type+ | "{" field ("," field)* "}"   -- positional or named
effects ::= "visits" "[" row "]"                   -- effect row (36 §1), proc only
row     ::= ConId ("," ConId)*                      -- concrete row  [FS, Console]
          | ident                                   -- a row variable  [e]  (36 §1.5)
          | ConId ("," ConId)* "|" ident            -- open row  [FS | e]  (concrete head + poly tail)
contract::= "requires" expr | "ensures" expr       -- (20)
derive  ::= "derive" "(" ConId ("," ConId)* ")"    -- DecEq, Show, … (33)
fixity_decl ::= ("infixl" | "infixr" | "infix") precedence operator_name
precedence ::= "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9"
path    ::= ident ("." ident)*                     -- attached-proof subject path
qualified_global_ref ::= ModPath "." global_name
prop_block ::= "where" "{" prop_intro (";" prop_intro)* "}"
prop_intro ::= ident ":" type
```

An inline module body admits imports declared by that child alongside its
declarations; each such import is scoped to the child (`33 §3.1–§3.3`), and
the child does not inherit imports declared by its enclosing module.

The two `import_suffix` alternatives are mutually exclusive. One import may
alias the module or select and rename exported names, never both.

`operator_name` extends the existing generic `operator` name arm by exactly six
reserved notation identities. The paired source spellings `≤`/`<=`, `≥`/`>=`,
`≠`/`/=`, `∧`/`/\`, and `∨`/`\/` each denote one identity; `∈` is a sixth,
glyph-only identity. Thus a pair cannot be declared or assigned fixity twice
under its two spellings. `!=` is not a production, and keyword `in` remains only
the distinct `let … in` token. The production is deliberately global:
`value_name` admits it at a global `const`/`fn`/`proc` head, `global_name`
admits it in selection, rename, and export positions, and
`qualified_global_ref` admits it as a module-qualified suffix. Local binders,
type and constructor names, module paths and aliases, record fields, and
attached-proof names retain their existing `ident`/`ConId` productions; this
amendment does not turn a notation token into a general identifier.

In `export_decl`, `ModPath` is governed by the same role-blind path identity as
an `import` target (`33 §3.2`). Neither form of `export_decl`, including a
renamed item, mints a new `GlobalId`: it republishes the declaration's
defined-at identity. The dedicated `export` declaration is the selected
surface. `pub import` is not a valid declaration, and per-item `pub` is not a
production.

The optional `visibility` prefix is grammar factoring, not blanket `pub`
eligibility. `pub` is well formed only where `33 §4` and the declaration's own
section give the declaration an importable module-interface name. A form with no
such name rejects `pub` as a surface error; the prefix is never accepted and
ignored. In particular, `pub` is not an alternate spelling for an `import`,
`export`, `module`, `instance`, `derive`, `program`/`package` header, or fixity
declaration. An attached `pub proof` also retains `33 §8.2`'s requirement that
its subject be public.

`program` and `package` are anonymous file-role markers. Neither production
accepts a name token: the enclosing file path is the boundary's identity. A
`program` is the admission root for a multi-package build and may also declare
the capabilities from which its runtime authority is minted. A `package` marks
a package boundary and may omit `admits` when it has no instance-providing
dependencies; it has no `capabilities` clause in this round. The headers
introduce no runtime entry declaration; any entry declaration is separate from
this grammar (`33 §3.2.1`, §5.5.1).

Each optional clause may occur at most once. Their absence is independent: a
program may carry `admits` without `capabilities`, `capabilities` without
`admits`, both, or neither. The first word of a `capability_decl` names its
effect family. An unknown family, an invalid authority or class, or a second
declaration for one family is a surface error.

The `ConId` in an `FS` declaration must be a member of `Auth`. Only `FS`
takes an optional root string and the optional policy word `FollowWithinScope`
(`33 §3.2.1`). The required string in `Resolve Table` is a table path, not a
root (`38 §1.13.3`). An extra root string or `FollowWithinScope` on any other
family is a surface error at the offending token. Omit the policy word to
select `NoFollow`; writing `NoFollow` or any other unsupported word in the
`FS` policy position is a syntax error whose diagnostic names that word.

Only a `program` header may end its `capabilities` clause with
`, RootExecution Allow`, after at least one capability declaration. The
marker is not a capability family. In the first position of the list,
`RootExecution` is an unknown capability family (`E0007`). A constructor
identifier other than `Allow` after the final `RootExecution` is a syntax
error whose diagnostic expects `Allow` after `RootExecution`. No further
list item may follow the marker, including a second occurrence. See
`33 §3.2.1` for its meaning.

The keyword is `capabilities`: unlike `grants`, it does not imply that a program
grants authority to itself; unlike `requires`, it cannot be confused with a
logical precondition; and unlike `caps`, it is not abbreviated.

**Proof-claim declarations are ordinary checked terms.** `prop`, `theorem`, and
attached `proof` all elaborate to existing checked terms only. `prop` requires
an `Omega`-valued result and may carry an optional constructor-style
`where` block whose intro helpers elaborate to ordinary proof terms under the
family namespace. `theorem` is a checked theorem in the ordinary module
namespace. `proof` attaches a checked theorem to a resolved subject path, and
the canonical attached name is `subject::proof_name`. None of these forms adds
a new kernel declaration class, a trusted proof table, or ambient proof search.
`theorem` is the sole standalone checked-theorem declaration keyword. No alias
or deprecated spelling is accepted; every other word lexes under the ordinary
identifier rules.

An `axiom` declaration is exactly the mechanical expansion
`axiom N : T` ⇒ `theorem N : T = Axiom`. The production introduces no new
elaboration rule: the expanded `theorem` retains its ordinary `Omega`-valued
claim check, and its `Axiom` body uses the checking-mode rule in `39 §5.4`.
For example, `axiom assumed_top : Top` mechanically expands to
`theorem assumed_top : Top = Axiom`; both forms satisfy the productions above.
The expression `Axiom` remains independently legal wherever a term is checked;
this additive declaration sugar neither removes nor restricts it.

**Definition keywords are purity-checked (`33 §1`, `36 §1.6`).** `const`/`fn`/
`proc` replace the retired `view`; the grammar admits `binder*` on all, but
the **bidirectional purity check** (`36 §1.6.2`) constrains which is legal:
`const` requires **zero explicit value parameters**, `fn` requires **≥1**, and
only `proc` may carry a `visits` row (or a row variable). A `const`/`fn`
with an effect, or the wrong arity, is a **hard error** — a grammar-accepted but
purity-rejected program, caught at elaboration (`36 §1.6.3`), not by the parser.

**Data declarations have a simple form and an explicit family form (`34 §2`).**
The old `data D a = C A | ...` form remains sugar for a non-indexed family
whose constructors target `D a`; it admits only `simple_ctor`, not
`C : ctor_type`. The explicit form is the normative spelling for dependent
constructors:

```ken
data Vec (A : Type) : Nat -> Type where {
  VNil  : Vec A 0;
  VCons : (n : Nat) -> A -> Vec A n -> Vec A (n+1)
}
```

In a constructor signature, the elaborator peels the leading `->`/dependent
binders as the constructor telescope and requires the final codomain to be an
instance of the declared family at the declared parameters and some index
expressions. Anonymous arrows (`A -> ...`) generate anonymous telescope binders;
`(x : A) -> ...` and `{x : A} -> ...` bind names that may be used by later
argument types and by the result indices. The named-record constructor shorthand
`C { f : A, g : B }` stays sugar for the simple default-result form; record-style
field labels inside an explicit dependent constructor signature are a later
surface refinement, not part of this production.

**Constraint `where` clauses are one shared production (`33 §5.4`).** The
definition path (`const`/`fn`/`proc`) and `instance` share `constraint_clause`
(landed: both routes parse through the one constraint parser). A constraint is
either **bare** — a single-type-variable `C v` auto-named `d<v>`, with the
reserved bare `d` as the sole-constraint alias — or an **explicit named binder**
`(name : C τ)`, required wherever no auto-name exists (compound/multi-argument
constraints, or a same-variable collision that would auto-name twice, which is
**rejected**); the naming contract is normatively `33 §5.4`. Comma is the unified
separator on both paths. Two spelling compatibilities are retained, not new
grammar: the def-path additionally accepts `;` as a separator (legacy, `37 §6`
L3b), and `instance` additionally tolerates one trailing `,` before `{`. The
clause scopes over the declaration's `requires`/`ensures`, its result refinement,
and its body, but not sibling declarations.

## 2. Types

```
type ::=
    "(" ident ":" type ")" "->" type  -- dependent function (Π)
  | type "->" type  -- non-dependent arrow
  | "(" ident ":" type ")" "×" type  -- dependent pair (Σ)
  | "{" ident ":" type "|" expr "}"  -- refinement (12 §5, 34)
  | ConId atype*  -- type application (List Int, Vec a n); also Lazy a, Wrapping[T]
  | type "@" label  -- IFC labeled type A @ ℓ (60-security/61 §3) [OQ-syntax]
  | "Type" level?  -- a universe (12)
  | "forall" tyvar+ "." type  -- explicit polymorphism (usually implicit)
  | tyvar | atype
atype ::= ConId | qualified_constructor_ref | tyvar | "(" type ")"
  | "‖" type "‖"  -- propositional truncation (16 §6)
  | tproj  -- field of a value binder (58b §2)
tproj ::= ident ("." (ident | ConId))+  -- left-assoc; base is a VALUE binder
qualified_constructor_ref ::= ConId ("." ConId)+  -- T.C, including M.T.C
label ::= expr | "ct"  -- a lattice label ℓ, or timing-sensitive ct (61 §3,§5a)
```

Universe levels are usually inferred (`12 §4`); `Type` means `Type ℓ` for an
inferred `ℓ`. Implicit arguments `{…}` are inserted by elaboration (`39`). Type
application is shown by juxtaposition (`ConId atype*`); the chapters also use
the bracketed spelling `F[T]` (e.g. `Wrapping[T]`, `35 §3`) — the same
construct, spelling `[OQ-syntax]`. The `qualified_constructor_ref` arm
admits `T.C` as an atomic type argument; it adds no other expression or
projection form. The `tproj` arm remains the value-binder-rooted form below.

**Projection in type position `d.Query`.** `tproj` lets a parameter be typed by
a field of an **earlier parameter in the same telescope** — the form
`58b §2`'s `member_holds` needs for `(q : d.Query)`. The projected object is a
**value** binder (`d : Membership c`); only its *field* is a type. So the head
is an `ident`, not a `tyvar`: a bare lowercase head with no field is an
ordinary type variable, and **the dot is what distinguishes them**.

The chain is left-associative and may be longer than one segment. In
`d.a.Query` the inner steps project values and only the **outermost** field
yields the type, so a `tproj` is exactly a projection chain rooted at a binder.
Field resolution is shared with expression-position projection rather than
duplicated, so a field name means the same thing in both categories.

**Neither category's admitted set contains the other's**, and this is a
property of the surface, not an accident of one parser:

    spelling        expression position   type position
    d.query           admitted              admitted
    d.Query           not claimed           admitted
    d.1 / d.2         admitted              REJECTED

**The two absences are different in kind and a conforming implementation must
not treat them alike.** Positional projection in type position is a
**specified rejection**: `d.1` in a type must be refused with a diagnostic
locating the projection and directing the author to name the field. The
uppercase spelling in *expression* position is **unclaimed surface** — no
production claims `d.Query` there; it is not ambiguous, not reserved, and not
deferred to a competing reading. It is unbuilt because no consumer has reached
it. An implementation that later admits it is **not** thereby non-conforming;
one that accepts `d.1` in a type **is**.

**The base is a binder-rooted chain, never an arbitrary parenthesized
expression.** `(e).field` is not a `tproj`, and the restriction is normative
rather than incidental: consumers that ask structural questions of a type —
whether it carries an effect row, for one — answer from the narrowness of this
base, and they answer in the permissive direction. Widening the base to an
arbitrary expression is a coherent future extension, but it is one that **owes
those consumers a re-derivation** rather than inheriting their current answers.

**Propositional truncation `‖A‖`.** `‖A‖` (ASCII `||A||`; the `‖`/`||`
delimiter, `31 §1b`) is the surface spelling of the kernel propositional-
truncation former (`../10-kernel/16 §6`, `‖A‖ : Ω`). It is a first-class atomic
type, spellable **wherever a type is expected** — including annotation position
(`x : ‖A‖`, `fn f : ‖A‖`, `let y : ‖A‖`) — and, since types are terms (§3), in
expression position. (Staging: expression position is landed now; **annotation
position parses today** — `LANG-TRUNC-INTRO-DIAGNOSTIC-REMEDIES` D1 landed its
`parse_atom_type` production at `15c4ba089`, so the annotation-position
spelling is the current parser and not a future one. In **both** categories a
truncation as the **argument** of an application (`f ‖A‖`, `G ‖A‖`) does not
yet parse; write `f (‖A‖)` and `G (‖A‖)`.)
Its **introduction** is written `trunc_intro a` (arity-1 checked-mode sugar),
injecting `a : A` into `‖A‖`; the kernel notation for this is `|a|` (`16 §6`),
which is **not** surface-spellable — a single `|` is an ordinary token, so the
surface spelling is `trunc_intro a` (the elaborator's own diagnostic advises it).
Its **elimination** is `elim_trunc P f t`, eliminating `‖A‖` into a proposition
`P : Ω`. Two surface names carry the intro and elim as checked-mode
sugar, reserved differently because they intercept different arities:
`trunc_intro` is **arity-agnostic** sugar (it intercepts every `trunc_intro`),
so it is a **reserved** name — declaring it is a surface error, failing at the
declaration rather than leaving it silently shadowed; `elim_trunc` is
**arity-gated** sugar (only the exact elimination arity is intercepted), so it
is **not** reserved — a differently-applied `elim_trunc` (another arity, a type
former, a class) coexists, exactly as the `J`/`Eq` sugar does, and a user
`elim_trunc` at the exact elimination arity follows the same `J`/`Eq` collision
precedent. The `‖`/`||` delimiter is a genuine token (`31 §1b`), uncollidable,
so nothing there is reserved.

## 3. Expressions

```
expr ::=
    "λ" binder+ "." expr | "\\" binder+ "->" expr  -- lambda
  | expr application_atom  -- application (left assoc)
  | operator_prefix  -- ungrouped operator allowed only as application head
  | expr binop expr  -- fixity-neutral operator spine
  | "(" ident ":" type ")" "->" expr  -- dependent function type Π (a term; §2, 11 §1)
  | expr "->" expr  -- non-dependent function type (arrow); elaborates to kernel Pi
  | "(" ident ":" type ")" "×" expr  -- dependent pair type Σ (a term; §2, 13 §4)
  | let_expr  -- sequential local binding group
  | "if" expr "then" expr "else" expr  -- = match on Bool
  | match_expr  -- pattern match (34); single-scrutinee eqn: modifier (34 §3.6)
  | "temporal" "{" expr "}"  -- temporal obligation → Temporal data (72) [OQ-syntax]
  | proof_ref ("." ident | ".1" | ".2")*  -- attached-proof selector, with its
      -- projection chain; NOT a `primary`, so never a bare argument (§3)
  | application_atom
operator_prefix ::= operator_name application_atom+
binop ::= operator_name | fixed_binop
fixed_binop ::= "+" | "-" | "*" | "/" | "%" | "+%" | "-%" | "*%" | "=="
application_atom ::= primary ("." ident | ".1" | ".2")*  -- postfix projection chain
primary ::=
    literal | ident | ConId | qualified_global_ref
  | path "::" ident  -- canonical attached-proof path
  | recursive_result  -- Type-classified nested method result (34 §3.1.1)
  | induction_hypothesis  -- Omega-classified nested method result (34 §3.1.1)
  | "(" operator_name ")"  -- grouped operator value
  | "(" expr ("," expr)* ")"  -- tuple / pair / grouping
  | "(" expr ":" type ")"  -- type ascription
  | "{" field_assign ("," field_assign)* "}"  -- record literal
let_expr ::= "let" let_binding (";" let_binding)* "in" expr
let_binding ::= ident (":" type)? "=" expr
match_expr ::= "match" expr ("eqn:" ident)? ("," expr)*
               "{" arm (";" arm)* ";"? "}"
arm  ::= pattern ("if" expr)? ("↦" | "|->") expr  -- guard optional
proof_ref ::= "proof" ident "for" path
recursive_result ::= "recursive" "result" "for" ident
induction_hypothesis ::= "induction" "hypothesis" "for" ident
field_assign ::= ident "=" expr | ident  -- punning allowed
```

The existing dotted `qualified_global_ref` primary admits `T.C` in an
expression; §33 §3.3 resolves it as a type constructor or module export and
rejects a dual reading. The pattern addition in §4 admits the same spelling
without changing expression grammar or the constructor's identity. In a type
argument, §2's `T.C` resolves to the constructor's canonical checked identity
only when `T` resolves to that constructor's exact parent type. A
module-export/type-constructor dual meaning remains `AmbiguousReference`
(`33 §3.3`), even if both paths name the same identity.

`let_expr` contains one or more bindings. A semicolon occurs only between two
bindings: a trailing semicolon before `in` and a comma in place of a semicolon
are syntax errors. Newlines are whitespace, so the same production admits both
horizontal and block layout. A one-binding `let` remains the same production
with zero repetitions of `";" let_binding`.

The scope of a binding group is sequential and nonrecursive. When resolving
binding `b_i`, the names from `b_1` through `b_(i-1)` are in scope in both its
optional annotation and its RHS. The name introduced by `b_i`, and every later
name, is not in scope there. Every group name is in scope in the final body. A
second binding of the same identifier in one group is rejected as a duplicate
local binding; ordinary lexical shadowing by a separately nested `let` in the
body remains valid.

**Semicolon-context derivation.** The grammar admits a binding separator only
after a complete `let_binding`, in the list opened by `let` and closed by the
mandatory `in`. It admits a match-arm separator only after a complete `arm`, in
the list enclosed by `{` and `}`; there `;` either separates two arms or is the
existing optional final terminator before `}`. These parser states are
disjoint: the binding-list state expects either `;` followed by another
`let_binding` or `in`, while the arm-list state expects `;` followed by another
`arm`, the optional final `;` followed by `}`, or `}` directly. In particular,

```ken ignore
let x : A = match s { P ↦ p; Q ↦ q; }; y : B = next x in finish y
```

first consumes one inner semicolon as an arm separator and the next as the
match's final terminator. The closing `}` completes the match-expression
production, after which the following semicolon is read in the enclosing
binding-list state. No grammar state can shift that token as both kinds of
separator. Therefore neither a shift/shift nor a shift/reduce choice exists. A
grouped `let` used as an arm body is dual:
its mandatory `in` closes the binding list before the surrounding arm can end.
Nested-let and arrow RHS expressions likewise complete under their own
productions before the enclosing binding-list separator is considered.

Projection is a **postfix form on `primary`** and therefore binds more tightly
than application or any infix operator — the second member of the category
`proof_ref` names below. That is why it is written inside `application_atom`
rather than as its own `expr` arm: `keep box.value` is `keep (box.value)`
because `box.value` is one atom, and `keep Nat -> Nat` is `(keep Nat) -> Nat`
because arrow is infix and deliberately loose. The two read as opposite
directions and follow from one rule — **projection is tightest, arrow is
loosest, application sits between them.**

> **Provenance, because the obvious account of this is wrong.** The standalone
> `expr "." ident` arm **predates** the commit that created `application_atom`
> and was **byte-identical** across it: at `7dea59366^` the arms read
> `| expr expr` and `| expr "." ident | expr ".1" | expr ".2"`, and at
> `7dea59366` they read `| expr application_atom` and the **same** projection
> line, unchanged. Only the atom class and the sentence pairing them are new.
> So projection was **inherited by omission rather than introduced by an act** —
> the application arm was narrowed and the projection arm was never touched.
> It is not the case that the two entered together and were considered jointly,
> and an amendment reasoning from that would be repairing a decision nobody made.

`proof_ref` is its **own `expr` alternative, not a `primary`** — the same
structural position `lambda`, `let`, `if`, `match` and `temporal` occupy, and
for the same reason. Its subject is exactly one `path`; subsequent expressions
are arguments to the selector result, so at the head of an application it binds
more tightly than application or any infix operator. Thus `proof p for s a b`
parses as `((proof p for s) a) b`, and `proof p for s.1` keeps its projection
chain there.

**As a bare argument the atom must be grouped. This is a rule about the
grammar, not a report about the current parser.** `proof_ref` is not a
`primary` and therefore not an `application_atom`, so `§3`'s general
requirement reaches it unchanged: an expression not admitted by
`application_atom` must be grouped before it is used as an application
argument. It is an instance of that rule, carried by the production rather
than by this prose.

Two bare positions, each requiring the grouping, and each carried by the
`application_atom` restriction rather than by this prose:

    application argument   f (proof p for s)       not  f proof p for s
    prefix application     <= (proof p for s) b    not  <= proof p for s

Infix operands are **not** among them: `binop`'s operands are `expr`, which no
production restricts to atoms, so a bare selector is derivable there.

The requirement is **unconditional and is not keyed on bracket depth**:
`match v { _ ↦ f proof p for s }` does not parse either. **No rule in this
chapter is keyed on bracket depth**, and a form that parsed bare inside
brackets but not outside them would be the grammar's only depth-sensitive
construct — a distinction a reader cannot see locally and an implementation
must maintain state to honour.

Where both forms parse, the bare atom and its grouped form produce the
identical `Expr::EAttachedProofRef { subject, proof_name }` and desugar to the
same `subject::ident` global, where `ident` is stored as `proof_name`; the
parentheses are grouping and carry no meaning of their own.

`recursive_result` and `induction_hypothesis` are likewise primary expression
atoms. Each operand is exactly one surface `ident`, not a path or an arbitrary
expression. Thus `f (recursive result for xs)` and
`g (induction hypothesis for xs)` pass the selected hidden result to `f` or
`g`, and an application following either unparenthesized selector atom applies
the selected result rather than extending the selector's operand. Each
four-word sequence is contextual: it commits to its production only at a
primary-expression boundary; otherwise its words remain ordinary identifier
tokens (`31 §4`). The forms are scoped selectors, not function application,
generated identifiers, or general-recursion constructs. Their sort-selected
validity and meaning are fixed by `34 §3.1.1` and `39 §2.3`.

An ungrouped `operator_name` is not a general `application_atom`. It is admitted
only as the head of `operator_prefix`, with at least one following atom; grouping
`(operator_name)` makes it an ordinary atom that may appear anywhere. Thus
`OP a b` and `(OP) a b` are ordinary left-associated prefix applications, while
`a OP b` has only the `binop` derivation rather than a competing three-atom
application derivation. This restriction applies equally to generic and
reserved operator names; it does not reclassify `+`, `*`, `==`, or any generic
symbolic run as a bare general atom. `fixed_binop` preserves the existing
built-in arithmetic/equality path and never becomes a declaration or fixity
name.

Both application arms — `expr application_atom` and `operator_prefix` with its
`application_atom+` tail — intentionally restrict bare arguments to atoms. An
expression not admitted by `application_atom` — including an
ungrouped lambda, `let`, `if`, `match`, temporal form, or arrow — must be
grouped before it is used as an application argument. Consequently the five
leading forms — lambda and `let`, `if`, `match`, and `temporal` — reject at
their leading token when ungrouped after an application head, whereas arrow
remains well-formed with that application nested in its left `expr`, as
`(keep Nat) -> Nat`. This removes the former ambiguous bare `expr expr` shape
and is part of §3's contract pin; an implementation must not restore a second
unrestricted application production.

**Projection is not in that set, and this paragraph previously said it was.**
It is a postfix form *on* `primary` and therefore part of `application_atom`
itself, so it never needs grouping to appear as an argument: `keep box.value`
is `keep (box.value)`, the projection binding tighter than the application.
The superseded reading gave `(keep box).value` — application first, projection
applied to its result — which is the opposite association and is retired here
rather than left standing beside the new rule.

In an infix run, the `operator_name` arm of `binop` puts the name in the
existing fixity-neutral spine. After name resolution, the defining
`GlobalId` selects its declared fixity (`33 §6`), and reassociation lowers to
the same two ordinary applications as prefix use. The six reserved notation
identities add no built-in binary-operation variant or semantic dispatch.
Their absence from the environment is therefore an unknown-global error after
parsing, not a token
dead end and not an implicit standard binding.

Several decided constructs need **no special expression syntax** — they are
ordinary terms over stdlib/library values (spelling still `OQ-syntax`):

- **`declassify`** is a function (`61 §4`: `declassify : Cap → A@ℓ → A@ℓ'`), so
  a call is ordinary application `declassify cap x`.
- **Named-instance passing** is ordinary application — an instance is a
  first-class value, so you pass it as an argument (`sortBy byLength xs`, `33
  §5`, ADR 0008); there is **no** dedicated keyword.
- **`@ct`** is an IFC label, carried on the *type* via `A @ label` (§2), not an
  expression prefix.
- **Wrapping arithmetic** (`+%`/`-%`/`*%`, `35 §3`) are ordinary `binop`s.

**Arrow types in expression position.** Because **types are terms**
(`../10-kernel/11 §1`), a function type is a perfectly good *term* — of type
`Type ℓ` — and may stand **wherever an expression is expected**, not only in a
type annotation. The two `expr`-position arrow forms above (`(x : A) -> B` and
`A -> B`) are the **same construct** as the `type`-position arrows of §2 and
**elaborate identically to the kernel `Pi`** (`39`); no kernel variant is added.
This closes the gap where an arrow type could be *written* in an annotation but
not, e.g., passed as an argument, bound by `let`, or returned (`const f : Type =
Int -> Int`). Two disambiguations, both by existing lookahead:

- The lambda form `\ binder+ -> expr` (and `λ binder+ . expr`) is unambiguous
  with the arrow **type**: a leading `\`/`λ` commits to the lambda, so a `->`
  reached without one is always the function-type constructor.
- `(x : A) -> …` vs. the ascription `(x : A)`: after parsing the parenthesized
  `(ident : type)`, a following `->` selects the dependent arrow; its absence
  leaves an ascription — the same one-token lookahead §2 already uses in type
  position.

The V0 minimal slice (§8) deliberately keeps `->` **type-position only**; that
restriction is V0-local and is lifted here for the full surface.

**Dependent pair types in expression position.** A dependent pair type
`(x : A) × B` is a term, just as a dependent function type is. This production
spells the same Σ former as §2: the first component uses the existing `type`
grammar, `x` scopes over the right-hand `expr` only, and both components must
elaborate as types or propositions. It elaborates to the existing kernel Σ; its
sort is Ω exactly when both components are Ω, and otherwise follows `13 §4`'s
predicative Σ sort. Thus, with `a, b : Ω`, `(x : a) × b` is an
expression-position body for a Ken-defined conjunction: a catalog package can
define `fn and (a : Omega) (b : Omega) : Omega = (x : a) × b` using the existing
Σ former, then expose the same checked declaration as `And` with
`export and as And`. This grammar production does not place `And` in the closed
prelude or make an unimported package name visible; clients name a catalog
`And` only through an explicit import (`30 §4`, `33 §3.3`). A relevant first
component, such as `(x : Int) × P x` for `P : Int → Ω`, is Type-sorted and cannot
be ascribed Ω.

The form is selected only when `×` immediately follows the complete
parenthesized `(ident : type)` binder at an expression boundary. A following
`->` still selects the existing dependent Π; with neither separator,
`(x : A)` remains the existing ascription. `×` is not added as a general
expression infix operator: neither `A × B` nor arbitrary `e × f` gains an
expression production. The new Σ form has the §6 loose, right-associative
type-former binding (below arithmetic and above outer `:` ascription), like
the existing expression-position Π; it is not an `application_atom`, so an
application argument must be grouped, e.g. `f ((x : a) × b)`. No other
expression form changes parse, and §2's type-position production is unchanged.

### Parser implementation limit

The parser imposes a limit of 65536 nesting levels on forms whose opening
`(` enters a nested expression. At the opening `(` of level 65537, it
returns the structured parse diagnostic `E0001` with the message
`expression nesting exceeds 65536 levels` and a span covering that `(`.
This is an implementation limit, not a grammar restriction. It does not
specify a limit for other forms or guarantee that later processing can
handle the same depth.

## 4. Patterns

```
pattern ::=
    constructor_head pattern* -- bare or qualified constructor (33 §3.3; 34 §1)
  | ident                    -- variable binder (lowercase)
  | "_"                      -- wildcard
  | literal                  -- literal pattern
  | "(" pattern ")"          -- grouping; never a one-tuple
  | "(" pattern "," pattern ("," pattern)* ")"  -- tuple/pair, arity >= 2
  | "{" field_pat ("," field_pat)* "}"  -- open record pattern
  | pattern "as" ident       -- as-pattern
  | pattern "|" pattern       -- or-pattern (same binders)
constructor_head ::= ConId | ModPath "." ConId  -- T.C or module-qualified C
field_pat ::= ident "=" pattern | ident  -- explicit or punned
```

`ModPath "." ConId` admits `T.C` as a constructor pattern (and
module-qualified constructor paths); §33 §3.3 resolves a type-versus-module
collision without choosing by parse order. Pattern matching compiles to
nested `elim_D` with exhaustiveness and reachability checking (`34`, `39`).

Pattern operators have their own fixed precedence. Constructor application
binds tighter than `as`, and `as` binds tighter than `|`. Thus `C p as x` is
`(C p) as x`, `p as x | q` is `(p as x) | q`, and `p | q as x` is `p | (q as
x)`. To bind the whole disjunction, write `(p | q) as x`. The `as` operator is
non-associative: a second unparenthesized `as` is a syntax error. A `|` chain is
parsed as one flat list of alternatives; its grouping has no semantic effect.
An `as`- or or-pattern used as a constructor argument must be parenthesized.

`(p)` is grouping and has exactly the meaning of `p`. A tuple pattern contains
at least two patterns, so its spelling contains a comma. An n-ary tuple pattern
right-nests in the same way as the corresponding tuple expression: `(p, q, r)`
matches `(p, (q, r))`. There are no distinct zero- or one-tuple patterns.

A record field pattern `label = p` matches `p` against the named projection. A
punned field `label` means `label = label`: the field label selects the
projection and the second occurrence is an ordinary variable pattern. Record
patterns are open; an omitted field is matched by an implicit wildcard. Field
labels are resolved against the scrutinee's record declaration, and patterns
are checked in declaration order so dependent later-field types see the
earlier projections. Source order is not significant. A duplicate or unknown
field label is a surface error; it is never treated as a positional field or an
extension field.

## 5. Specifications

Spec forms (`../20-verification/21-spec-syntax.md`) are grammar too:

```
spec_decl ::= "prove" ident ":" type
            | "law" ConId "(" tyvar ")" "{" field (";" field)* "}"
contract is part of `fn`/`proc` (§1); refinements `{x:A|φ}` are types (§2).
```

## 6. Precedence and associativity (defaults)

Application binds tightest among the operator forms, and postfix projection —
being inside `application_atom` (§3) — binds tighter still; `@` (label /
annotation prefix) tight; `->` and `×`
are right-associative and looser than the arithmetic operators; user operators,
including every `reserved_infix_name`, take declared fixity
(`infixl`/`infixr`/`infix N`, default `infixl 9`); `:` (ascription) loosest.
The default is selected because the resolved identity has no declaration, never
from the glyph or from which alias spelling reached that identity.

**Arithmetic precedence — resolved (conventional default).** The core arithmetic
operators bind by the conventional levels, so `a + b * c` parses as `a + (b *
c)` and `a - b - c` as `(a - b) - c`:

| Level | Operators | Assoc | Notes |
|---|---|---|---|
| `7` | `*`, `/`, `%` | `infixl` | multiplicative — binds **tighter** |
| `6` | `+`, `-` | `infixl` | additive |

The wrapping variants (`+%`/`-%`/`*%`, `35 §3`) share their base operator's
level (`*%` at 7; `+%`/`-%` at 6). `->` sits **below** all arithmetic (a
function type built from arithmetic operands, e.g. `Vec (n + 1) -> Vec n`,
groups the operands first) and **above** ascription.

This pins the split VAL2 needs (multiplicative tighter than additive, both
left-associative) as Ken's default. The remaining spellings and the levels of
*non-arithmetic* user operators stay `OQ-syntax`; the *existence* of declared
fixity, and this arithmetic ordering, are not.

## 7. What WS-L must deliver here

A parser for the above producing a surface AST for elaboration (`39`), with the
layout rule (`31 §6`) feeding it. The grammar's *coverage* (dependent function
and pair types, refinements, `data`/`record`, `match`, contracts, FFI, effect
rows) is the normative part; token spelling is OQ. Conformance:
`../../conformance/surface/grammar/` — round-trip parse/print and coverage of
each production.

## 8. V0 minimal grammar (the G1 slice)

V0 (the minimal elaborator, `../30-surface/39-elaboration.md §5`) parses
**only** the subset below — the brace form, against the V0 lexer (`31 §8`). It
is a
strict sub-grammar of §1–§3: no `data`/`record`/`module`, no `match`/`if`, no
operators or fixity, no implicit binders `{…}`, no effects/contracts, no
literals. Every V0 argument is explicit.

```
decl   ::= "fn"    ident binder+ (":" type)? "=" expr   -- pure function (≥1 param)
         | "const" ident          (":" type)? "=" expr   -- pure value (0 params)
binder ::= "(" ident+ ":" type ")"                     -- explicit telescope
type   ::= "(" ident ":" type ")" "->" type            -- dependent Π
         | type "->" type                               -- non-dependent arrow
         | "Type" level?                                -- universe (level optional)
         | ConId                                        -- base type by name
expr   ::= ("\" | "λ") ident+ "." expr                  -- lambda
         | expr expr                                    -- application (left assoc)
         | "let" let_binding (";" let_binding)* "in" expr
         | "(" expr ":" type ")"                        -- type ascription
         | ident                                        -- variable
         | ConId                                        -- base type used as a term
         | "Type" level?                                -- universe used as a term
let_binding ::= ident (":" type)? "=" expr
level  ::= NAT                                          -- 0, 1, 2, …
```

The `ConId` and `Type` atoms in `expr` reflect that **types are terms**
(`../10-kernel/11 §1`): a base type and a universe may stand in expression
position (e.g. `let x : Type = Type in x`). In V0, `->`/Π is type-position only,
so a bare function type is not a V0 expression — a deliberate V0-local
restriction the full surface lifts (§3, arrow types in expression position).

`->` is right-associative; application binds tightest; ascription `:` is loosest
(§6). A type-position `ident` (lowercase) is a bound type variable (e.g. the `A`
in `(A : Type) -> A`); a `ConId` (uppercase) is a base type resolved against the
kernel environment (`31 §2`, `39 §5.2`). This is genuinely minimal: enough to
write

```
fn id (A : Type) (x : A) : A = x
fn konst (A : Type) (B : Type) (x : A) (y : B) : A = x   -- 'const' is now a keyword
fn apply (A : Type) (B : Type) (f : (x : A) -> B) (x : A) : B = f x
```

V0 is pure-only (no effects, `§8`), so it needs `fn`/`const` and never `proc`.
The K combinator is renamed `konst` because `const` is now a reserved keyword
(`31 §4`) — the one keyword-collision the migration (D4) must rewrite; no `.ken`
in the corpus names a def `const`/`fn`/`proc`. The landed V0 parser still
spells `view`/`let` until D4 migrates it (perishable; the surface above is the
target).

and have each parse → elaborate (`39 §5`) → kernel-check (`18 §3`). Everything
else in §1–§5 is out of V0 and owned by a later WP (the full surface, Team
Language; specifications, V1).
