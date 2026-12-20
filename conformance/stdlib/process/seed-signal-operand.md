# Signal operand conformance seed

Spec: `spec/50-stdlib/88-signal-operand.md`.
Frame: `SPEC-PROCESS-SIGNAL-OPERAND`, AC-2.

Each row is an input to `Capability.Process.Signal.parse_signal`, with
an exact result. Operands are quoted byte fixtures: `""` is the empty
list, `\t` denotes HT, `\xHH` denotes one byte, and the displayed
non-ASCII `İ` is the UTF-8 pair `c4 b0`. Results written as numerals mean
`Some Nat` of that number; `none` means `None Nat`. These cases specify
parser values, not a client signal-delivery operation or a diagnostic.

## stdlib/process/signal-operand/names-and-aliases

- spec: §2, §5 and §6 (name table, exact names, case and prefix laws).
- promise class: normative compatibility vector.
- given: each listed `name` and that same `name` with `SIG` prepended.
- expect: both forms yield the displayed number. The public name table
  has these entries, in this order, with the unprefixed spelling.

```text
EXIT    0
HUP     1
INT     2
QUIT    3
ILL     4
TRAP    5
ABRT    6
IOT     6
BUS     7
FPE     8
KILL    9
USR1    10
SEGV    11
USR2    12
PIPE    13
ALRM    14
TERM    15
STKFLT  16
CHLD    17
CLD     17
CONT    18
STOP    19
TSTP    20
TTIN    21
TTOU    22
URG     23
XCPU    24
XFSZ    25
VTALRM  26
PROF    27
WINCH   28
IO      29
POLL    29
PWR     30
SYS     31
```

- measured: GNU timeout 9.7 produced the same delivery label for each
  name and its `SIG` form as for the indicated small decimal number.
  This checks the row mappings, not GNU's internal table or its order.
- why: includes aliases `IOT`, `CLD` and `POLL`, as well as `EXIT` 0.

## stdlib/process/signal-operand/grammar-anchors

- spec: §2–4 and associated §6 laws.
- promise class: normative compatibility vector.
- given: each operand in the left column.
- expect: its exact result in the right column.

```text
"TERM"                       15
"SIGTERM"                    15
"term"                       15
"sigterm"                    15
"Term"                       15
"sIgterm"                    15
"HUP"                        1
"SIGHUP"                     1
"Hup"                        1
"EXIT"                       0
"IOT"                        6
"CLD"                        17
"POLL"                       29
"15"                         15
"015"                        15
"0"                          0
"64"                         64
"RTMIN"                      34
"RTMAX"                      64
"RTMIN+1"                    35
"RTMIN+30"                   64
"RTMAX-1"                    63
"RTMAX-30"                   34
"Rtmin"                      34
"SIGRTMIN+2"                 36
"rtmin+1"                    35
"sigRTMAX-1"                 63
"SIG15"                      15
"SIG015"                     15
"SIG64"                      64
"SIGRTMIN"                   34
"0064"                       64
"00"                         0
"RTMIN1"                     35
"RTMIN30"                    64
"RTMIN 1"                    35
"RTMIN\t1"                   35
"RTMIN  +1"                  35
"RTMIN-0"                    34
"RTMAX+0"                    64
"RTMIN+030"                  64
"RTMIN+01"                   35
"65"                         none
"-1"                         none
"+15"                        none
" 15"                        none
"0x0f"                       none
"SIG"                        none
""                           none
"FOO"                        none
"RTMIN+31"                   none
"RTMAX-31"                   none
"UNUSED"                     none
"ZERO"                       none
"İTERM"                      none
"SIGSIGTERM"                 none
"SIG+15"                     none
"SIG-1"                      none
"SIG 15"                     none
"SIG065"                     none
"9999999999999999999999"     none
"15 "                        none
"RTMIN "                     none
"RTMIN+"                     none
"RTMIN+ 1"                   none
"RTMIN++1"                   none
"RTMIN+-1"                   none
"RTMIN+0x1"                  none
"RTMIN+1x"                   none
"RTMIN-1"                    none
"RTMAX+1"                    none
"RTMIN -1"                   none
"RTMIN+9999999999999999999"  none
```

- measured: GNU timeout 9.7, `LC_ALL=C`; numbers are identified by
  delivery labels, refusals by exit 125 with an invalid-signal diagnostic.
- why: `sigterm`, `015` and `RTMAX-30` exercise the three successful
  grammar routes; `RTMIN+31`, `0x0f` and ` 15` distinguish refusals.

## stdlib/process/signal-operand/bare-decimal-status

- spec: §3 and §6 (prefix, decimal, decimal overlap and leading zero).
- promise class: normative compatibility vector.
- given: each operand in the left column.
- expect: its exact result in the right column.

```text
"128"                        0
"129"                        1
"143"                        15
"191"                        63
"192"                        64
"193"                        none
"255"                        none
"256"                        0
"257"                        1
"320"                        64
"384"                        none
"385"                        none
"448"                        none
"512"                        0
"576"                        64
"640"                        none
"768"                        0
"896"                        none
"65536"                      0
"65664"                      none
"0128"                       0
"00000000000129"             1
"2147483392"                 0
"2147483393"                 1
"2147483456"                 64
"2147483457"                 none
"2147483647"                 none
"2147483648"                 none
"2147483904"                 none
"4294967297"                 none
"SIG0"                       0
"SIG064"                     64
"SiG015"                     15
"SIG65"                      none
"SIG129"                     none
"SIG0128"                    none
"SIG256"                     none
"SIG320"                     none
"0129"                       1
"130"                        2
"315"                        59
"127"                        none
"SIG143"                     none
```

- measured: GNU timeout 9.7 on the same host. The table includes every
  explicit decimal row of the AC-0 revision and the author's distinct
  counterexample delivery rows. The author cross-checked the listed
  results via delivery; reported exit statuses provide an independent
  check for the differing `129`, `143`, `192` and `257` operands.
- claimed: the table exercises both status rules and the value ceiling.
- gap: these rows are not exhaustive over the admitted machine range
  or over arbitrary strings of leading zeroes.
- why: `129` and `SIG129` distinguish prefix dispatch; `257` and `385`
  distinguish an unconditional low-seven-bit rule from the actual rule;
  `2147483393` and `4294967297` distinguish value checking from accepting
  every operand whose low byte is in range.

## stdlib/process/signal-operand/embedded-nul

- spec: §2, Ken-defined refusal on a raw list that contains NUL.
- promise class: normative Ken-defined boundary vector.
- given: `"\x00"`, `"TE\x00RM"`, `"15\x00"`, `"RTMIN+\x001"`.
- expect: `none` for each, with no truncation at the NUL.
- measured: not GNU-measured; argv cannot carry this byte.
- why: a syntax-valid prefix is not an acceptance when bytes follow it.

## Clean-room provenance

The observations are CLI binary I/O from GNU coreutils 9.7 `timeout`
under `LC_ALL=C` on x86-64 Linux. The author used a short-lived, dedicated
`sleep` child. The first verbose delivery label was compared to the
65 distinct labels elicited by small decimal operands `0..64`; for a
refusal no delivery label appeared and the process exited 125 with an
invalid-signal diagnostic. The frame and AC-0 rulers made additional
observations with their stated instruments. No GNU, Yon, or other
reference implementation source or `local/refs/` material was consulted.
This seed is a structured value corpus, not an executed seed runner.
