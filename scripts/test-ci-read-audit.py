#!/usr/bin/env python3
"""Targeted durable tests for file-syscall and dep-info audit boundaries."""
from collections import defaultdict
from concurrent.futures import ThreadPoolExecutor
from contextlib import redirect_stdout
import json
from io import StringIO
import os
import re
import select
import signal
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
from threading import Barrier
from time import process_time
import unittest
from unittest.mock import patch

from ci_audit_exclusions import INVENTORY as UNTRACED_INVENTORY
from ci_group_selection import projection
from ci_read_audit import (CONTEXT_AFTER, CONTEXT_BEFORE, CONTEXT_LAST, ERROR_TRACE_BYTES, AuditError,
                           OpaqueRecordError, Policy, Read, RuntimeFindings, audit_build, audit_runtime,
                           audit_trace, below, dep_inputs, emit_findings, main, opaque_context, result_class,
                           root_fd_probe, shortened, tracked_inputs, trace_events, trace_paths, trace_records)


class SetupTests(unittest.TestCase):
    def test_setup_installs_strace_despite_unavailable_third_party_apt_sources(self):
        apt_get = shutil.which("apt-get")
        if not apt_get:
            self.skipTest("audit setup targets runners with apt-get")
        setup = Path(__file__).with_name("ci-read-audit-setup.sh").resolve()
        for uid in ("0", "1001"):
            with self.subTest(uid=uid), tempfile.TemporaryDirectory() as tmp:
                root = Path(tmp)
                parts, bin_dir, scripts = (root / name for name in ("parts", "bin", "scripts"))
                for directory in (parts, bin_dir, scripts):
                    directory.mkdir()
                default = root / "default.list"
                default.write_text("deb https://vendor.invalid/main stable main\n")
                (parts / "vendor.list").write_text("deb https://vendor.invalid/part stable main\n")
                config = root / "apt.conf"
                config.write_text(f'Dir::Etc::sourcelist "{default}";\nDir::Etc::sourceparts "{parts}";\n')
                for name in ("ken-read-tree", "ken-read-full-metadata.json"):
                    (root / name).write_text("fixture\n")
                (scripts / "ci_read_audit.py").write_text(
                    'import sys\nassert sys.argv[1:] == ["strace-selftest"]\nprint("audit self-test invoked")\n'
                )

                def stub(name, body):
                    path = bin_dir / name
                    path.write_text("#!/bin/bash\nset -eu\n" + body + "\n")
                    path.chmod(0o755)

                # Ask apt itself what the effective sources would contact, but
                # never make a request or install anything on the test host.
                stub("apt-get", '''opts=()
while [[ ${1:-} == -o ]]; do opts+=("$1" "$2"); shift 2; done
uris=$("$REAL_APT_GET" "${opts[@]}" --print-uris update)
if [[ "$uris" == *https://vendor.invalid/* ]]; then
    printf 'fixture: third-party InRelease returned 403 during %s\\n' "$1" >&2
    exit 100
fi
[[ "$uris" == *InRelease* ]]
case "$*" in
    update) touch "$RUNNER_TEMP/updated" ;;
    'install -y strace') test -f "$RUNNER_TEMP/updated"; touch "$RUNNER_TEMP/installed" ;;
    *) exit 2 ;;
esac''')
                stub("id", f'test "$*" = -u; echo {uid}')
                stub("sudo", 'touch "$RUNNER_TEMP/used-sudo"; exec "$@"')
                stub("strace", 'test "$*" = -V; test -f "$RUNNER_TEMP/installed"; echo "strace fixture"')
                stub("cargo", 'echo "{}"')
                stub("rustup", 'printf "%s/bin/%s\\n" "$RUNNER_TEMP" "$2"')
                stub("rustc", "exit 2")
                github_env = root / "github-env"
                env = dict(os.environ, PATH=f"{bin_dir}:{os.environ['PATH']}", APT_CONFIG=str(config),
                           REAL_APT_GET=apt_get, RUNNER_TEMP=tmp, GITHUB_ENV=str(github_env), GITHUB_WORKSPACE=tmp)
                result = subprocess.run(["bash", setup], env=env, text=True, capture_output=True)
                self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
                self.assertIn("audit self-test invoked", result.stdout)
                self.assertTrue((root / "installed").is_file())
                self.assertEqual((root / "used-sudo").is_file(), uid != "0")
                self.assertIn(f"CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER={scripts}/ci-read-audit-run\n",
                              github_env.read_text())


class ParserTests(unittest.TestCase):
    def read(self, text):
        return list(trace_paths(text.splitlines(), "/checkout/crates/probe", require_closed=False))

    def test_relative_fd_and_absolute_paths(self):
        self.assertEqual(self.read('''
1 openat(AT_FDCWD</checkout>, "library/manifest.toml", O_RDONLY) = 4</checkout/library/manifest.toml>
1 statx(3</checkout/library>, "manifest.toml", AT_STATX_SYNC_AS_STAT, STATX_ALL, {}) = 0
1 access("/checkout/spec/index.md", R_OK) = 0
'''), ["/checkout/library/manifest.toml"] * 2 + ["/checkout/spec/index.md"])

    def test_failed_probe_kept_and_write_only_dropped(self):
        self.assertEqual(self.read('''
1 newfstatat(AT_FDCWD</checkout>, "library/missing.toml", 0x1, 0) = -1 ENOENT (No such file or directory)
1 openat(AT_FDCWD</checkout>, "library/generated", O_WRONLY|O_CREAT, 0666) = 4
1 openat(AT_FDCWD</checkout>, "library/new", O_RDWR|O_EXCL|O_CREAT, 0666) = 6
1 openat(AT_FDCWD</checkout>, "library/input", O_RDWR|O_CREAT, 0666) = 5
'''), ["/checkout/library/missing.toml", "/checkout/library/input"])

    def test_unfinished_and_child_calls(self):
        self.assertEqual(self.read('''
1 openat(AT_FDCWD</checkout>, "examples/a", O_RDONLY <unfinished ...>
2 openat(AT_FDCWD</checkout>, "examples/b", O_RDONLY) = 4
1 <... openat resumed>) = 3
'''), ["/checkout/examples/b", "/checkout/examples/a"])

    # Promise class: durable invariant. MEASURED: the processor time between the
    # end of one vfork and the last record held behind it, for two queue
    # lengths. CLAIMED: the records drain in linear time. A ratio of 4 is
    # linear, 16 quadratic. THE GAP: only the queue is timed, not the audit.
    def test_records_held_behind_an_unfinished_creation_drain_in_linear_time(self):
        def drain(held):
            ended = None

            def lines():
                nonlocal ended
                yield '1 vfork( <unfinished ...>'
                for number in range(held):
                    yield f'2 access("/checkout/{number}", R_OK) = 0'
                ended = process_time()
                yield '1 <... vfork resumed>) = 2'

            records = list(trace_records(lines(), require_closed=False))
            took = process_time() - ended
            self.assertEqual([syscall for _, syscall, *_ in records], ['vfork'] + ['access'] * held)
            self.assertEqual([args for _, _, args, *_ in records[1:]],
                             [f'"/checkout/{number}", R_OK' for number in range(held)])
            return took

        short, long = (min(drain(held) for _ in range(5)) for held in (20_000, 80_000))
        self.assertLess(long / short, 8, f'{short:.4f}s for 20,000 records, {long:.4f}s for 80,000')

    def test_unfinished_exec_keeps_path_and_unknown_syntax_fails_closed(self):
        pending = '1 execve("/snap/bin/sleep"  <unfinished ...>'
        killed = '1 <... execve resumed> <unfinished ...>) = ?'
        for lines in ([pending], [pending, killed]):
            reads = list(trace_events(lines, '/checkout', require_closed=False))
            self.assertEqual([(r.syscall, r.path, r.result) for r in reads],
                             [('execve', '/snap/bin/sleep', '?')])
        bad = '1 execve(0x123 <unfinished ...>'
        with self.assertRaises(AuditError) as error:
            self.read(bad)
        self.assertIn(bad, str(error.exception))

    def test_killed_known_syscalls_preserve_attempted_paths(self):
        records = ['23143 newfstatat(AT_FDCWD</home/runner/work/ken/ken/crates/ken-host>, '
                   '"/opt/pipx_bin/sleep" <unfinished ...>) = ?',
                   '23143 fstat(7</checkout/examples/a>, <unfinished ...>) = ?']
        reads = list(trace_events(records, '/checkout', require_closed=False))
        self.assertEqual([(r.syscall, r.path, r.result) for r in reads],
                         [('newfstatat', '/opt/pipx_bin/sleep', '?'),
                          ('fstat', '/checkout/examples/a', '?')])

    def test_detached_terminal_exit_needs_own_reap(self):
        # Exact rejected spelling from hosted shard 8. The surrounding raw
        # trace is unavailable; this is a constructed parser control.
        for line in ('18814 exit(0 <detached ...>', '18814 exit_group(0 <detached ...>'):
            root = '18815 access("/checkout/examples/kept", R_OK) = 0'
            closed = [root, '18815 clone(child_stack=NULL, flags=SIGCHLD) = 18814', line,
                      '18815 +++ exited with 0 +++', '18814 +++ exited with 0 +++']
            with self.subTest(line=line):
                self.assertEqual(list(trace_paths(closed, '/checkout')), ['/checkout/examples/kept'])
                with self.assertRaisesRegex(AuditError, 'missing reap records for TIDs 18814'):
                    list(trace_paths(closed[:-1], '/checkout'))
                with self.assertRaisesRegex(AuditError, 'record before reap after result placeholder of TID 18814'):
                    list(trace_paths([*closed[:3], root.replace('18815', '18814'), *closed[3:]], '/checkout'))

    def test_nonreturning_calls_require_inputs_and_reap(self):
        reaped = '1 +++ exited with 0 +++'
        for line, error in (
            ('1 openat(AT_FDCWD, "input", O_RDONLY <detached ...>', 'undecoded dirfd'),
            ('1 fstat(4, 0x1 <detached ...>', 'undecoded unfinished fstat fd'),
            ('1 mystery(0 <detached ...>', 'unsupported file syscall'),
            ('1 exit(<detached ...>', 'unrecognized terminal call'),
        ):
            with self.subTest(line=line), self.assertRaisesRegex(AuditError, error):
                list(trace_paths([line, reaped], '/checkout'))
        opaque = '1 ???()                            = ?'
        self.assertEqual(list(trace_paths([opaque, reaped], '/checkout')), [])
        for later in ('1 access("/checkout/input", R_OK) = 0', '1 --- stopped by SIGSTOP ---'):
            with self.subTest(later=later), self.assertRaisesRegex(AuditError, 'record before reap'):
                list(trace_paths([opaque, later, reaped], '/checkout'))
        with self.assertRaisesRegex(AuditError, 'identity-free call after known unfinished entry'):
            list(trace_paths(['1 openat(AT_FDCWD</checkout>, "input", O_RDONLY <unfinished ...>',
                              opaque, reaped], '/checkout'))

    def test_a1_known_file_inputs_require_reap_next_on_same_tid(self):
        # Reduced from real quiet=attach/signal=all group-exit output, with
        # the TID and repository path normalized.
        a1 = ['1 newfstatat(AT_FDCWD</checkout>, ".",  <unfinished ...>',
              '1 <... newfstatat resumed> <unfinished ...>) = ?', '1 +++ exited with 0 +++']
        observed = list(trace_events(a1, '/var'))
        self.assertTrue(observed)
        self.assertEqual({(r.path, r.result, r.fd, r.fd_path, r.from_directory_open) for r in observed},
                         {('/checkout', '?', None, None, False)})
        root = '1 +++ exited with 0 +++'
        for row, error in (
            ('1 openat(4</checkout/dir>, "input"... <unfinished ...>) = ?', 'undecodable file argument'),
            ('1 openat(4, "input", O_RDONLY) = ?', 'undecoded dirfd'),
            ('1 getdents64(4, 0x1, 8192) = ?', 'undecoded unfinished getdents64 fd'),
        ):
            with self.subTest(row=row), self.assertRaisesRegex(AuditError, error):
                list(trace_events([row, root], '/checkout'))
        for ending in (') = ?', ') = ? <unavailable>', ' <unfinished ...>', ' <detached ...>'):
            opened = '1 openat(4</checkout/dir>, "input", O_RDONLY' + ending
            with self.subTest(ending=ending):
                self.assertEqual(list(trace_paths([opened, root], '/var')), ['/checkout/dir', '/checkout/dir/input'])
                with self.assertRaisesRegex(AuditError, 'record before reap'):
                    list(trace_events([opened, '1 --- SIGCHLD {si_signo=SIGCHLD} ---', root], '/checkout'))
        # Real-producer shapes from captures python3.798628 and python3.798976.
        for tail in (['1 <... newfstatat resumed>)        = ? <unavailable>'], []):
            reads = list(trace_events([a1[0], *tail, root], '/var'))
            self.assertEqual({(r.path, r.result, r.fd) for r in reads}, {('/checkout', '?', None)})

    def test_reaped_creator_without_result_requires_traced_child_flags(self):
        pthread = ('CLONE_VM|CLONE_FS|CLONE_FILES|CLONE_SIGHAND|CLONE_THREAD|CLONE_SYSVSEM|'
                   'CLONE_SETTLS|CLONE_PARENT_SETTID|CLONE_CHILD_CLEARTID')
        reap = '1 +++ killed by SIGKILL +++'
        for ending in (') = ?', ') = ? <unavailable>', ' <unfinished ...>'):
            call = f'1 clone3({{flags={pthread}}}, 88' + ending
            self.assertEqual(list(trace_paths([call, reap], '/checkout')), [])
        for flags in (pthread + '|CLONE_UNTRACED', 'CLONE_VM|0x80000000', 'CLONE_VM|...', 'CLONE_VM...'):
            for ending in (') = ?', ' <unfinished ...>'):
                call = f'1 clone3({{flags={flags}}}, 88' + ending
                with self.subTest(call=call), self.assertRaisesRegex(AuditError, 'without decoded traced-child flags'):
                    list(trace_paths([call, reap], '/checkout'))
        for syscall in ('fork', 'vfork'):
            self.assertEqual(list(trace_paths([f'1 {syscall}() = ?', reap], '/checkout')), [])
        detached = f'1 clone3({{flags={pthread}}}, 88 <detached ...>'
        with self.assertRaisesRegex(AuditError, 'missing result for detached clone3'):
            list(trace_paths([detached, reap], '/checkout'))
        for ending, error in ((') = ?', 'record before reap after result placeholder'),
                              (' <unfinished ...>', 'record before reap after unresumed call')):
            with self.subTest(ending=ending), self.assertRaisesRegex(AuditError, error):
                list(trace_paths([f'1 clone3({{flags={pthread}}}, 88' + ending,
                                  '1 --- stopped by SIGSTOP ---', reap], '/checkout'))

    def test_orphan_requires_one_earlier_unadopted_creation(self):
        clone = '1 clone(child_stack=NULL, flags=SIGCHLD) = ?'
        root_reap = '1 +++ killed by SIGKILL +++'
        child_reap = '2 +++ exited with 0 +++'
        child_call = '2 access("/checkout/child", R_OK) = 0'
        self.assertEqual(list(trace_paths([clone, child_reap, root_reap], '/checkout')), [])
        with self.assertRaisesRegex(AuditError, 'unattributed TID 2: 0 unreturned creations precede it'):
            list(trace_paths(['1 access("/checkout/root", R_OK) = 0', child_call, clone, child_reap, root_reap],
                             '/checkout'))
        with self.assertRaisesRegex(AuditError, 'unattributed TID 4: 2 unreturned creations precede it'):
            list(trace_paths(['1 fork() = 3', clone, '3 vfork() = ?', child_call.replace('2 ', '4 ', 1),
                              root_reap, '3 +++ exited with 0 +++', '4 +++ exited with 0 +++'], '/checkout'))
        with self.assertRaisesRegex(AuditError, 'unattributed TID 4: 0 unreturned creations precede it'):
            list(trace_paths([clone, child_call, child_call.replace('2 ', '4 ', 1), child_reap,
                              '4 +++ exited with 0 +++', root_reap], '/checkout'))

    def test_adopted_orphan_inherits_creation_state(self):
        start = ['# ken-read-trace: %file,%process,fstat,close,close_range,dup2,dup3,io_uring_setup',
                 '1 execve("/checkout/bin", [], 0x1) = 0', '1 chdir("/checkout/sub") = 0',
                 '1 openat(AT_FDCWD</checkout/sub>, ".", O_RDONLY|O_DIRECTORY) = 4</checkout/sub>']
        clone = '1 clone(child_stack=NULL, flags=CLONE_VM|CLONE_FS|CLONE_FILES|CLONE_THREAD'
        child = ['2 open("relative", O_RDONLY) = 5</checkout/sub/relative>',
                 '2 openat(4</checkout/sub>, "fd-input", O_RDONLY) = 6</checkout/sub/fd-input>',
                 '2 fstat(4</checkout/sub>, {st_mode=S_IFDIR|0755}) = 0']
        reaps = ['1 +++ killed by SIGKILL +++', '2 +++ killed by SIGKILL +++']
        named = list(trace_events([*start, clone + ') = 2', *child, *reaps], '/wrong'))
        self.assertEqual([(r.path, r.image, r.from_directory_open) for r in named[-3:]],
                         [('/checkout/sub/relative', '/checkout/bin', False),
                          ('/checkout/sub/fd-input', '/checkout/bin', False),
                          ('/checkout/sub', '/checkout/bin', True)])
        for records in ([clone + ') = ?', *child],
                        [clone + ' <unfinished ...>', *child],
                        [clone + ' <unfinished ...>', *child, '1 <... clone resumed>) = ?']):
            with self.subTest(records=records):
                self.assertEqual(list(trace_events([*start, *records, *reaps], '/wrong')), named)

    def test_reap_must_be_the_last_record_for_its_tid(self):
        # Use only completed calls so the non-returning-call guard cannot
        # reject this trace before the independent post-reap guard runs.
        closed = ['1 execve("/usr/bin/probe", [], 0x1) = 0',
                  '1 access("/checkout/before", R_OK) = 0',
                  '1 +++ exited with 0 +++']
        self.assertEqual(list(trace_paths(closed, '/checkout')), ['/usr/bin/probe', '/checkout/before'])
        after = '1 access("/checkout/after", R_OK) = 0'
        with self.assertRaisesRegex(AuditError, 'record after reap of TID 1:'):
            list(trace_paths([*closed, after], '/checkout'))

    def test_clone_return_alone_cannot_close_and_unknown_lifecycle_stays_red(self):
        root = '1 +++ exited with 0 +++'
        for call in (['1 clone3({flags=CLONE_UNTRACED}, 88) = 2'],
                     ['1 clone(child_stack=NULL, flags=CLONE_UNTRACED <unfinished ...>',
                      '1 <... clone resumed>) = 2'], ['1 fork() = 2'], ['1 vfork() = 2']):
            with self.subTest(call=call), self.assertRaisesRegex(AuditError, 'missing reap records for TIDs 2$'):
                list(trace_events([*call, root], '/checkout'))
            self.assertEqual(list(trace_events([*call, root, '2 +++ exited with 0 +++'], '/checkout')), [])
        for row in ('1 +++ detached from 1 +++', '1 [ Process PID=1 runs in 32 bit mode. ]',
                    '[pid 1] +++ exited with 0 +++'):
            with self.subTest(row=row), self.assertRaisesRegex(AuditError, 'unrecognized strace record'):
                list(trace_events([row, root], '/checkout'))
        for reap in ('+++ exited with 0 +++', '+++ killed by SIGSEGV (core dumped) +++',
                     '+++ superseded by execve in pid 2 +++'):
            self.assertEqual(list(trace_events([f'1 {reap}'], '/checkout')), [])

    def test_identity_free_record_requires_known_ended_group_and_no_later_syscall(self):
        start = ['1 execve("/tmp/probe", [], 0x1) = 0']
        clone = '1 clone(child_stack=NULL, flags=CLONE_FILES|CLONE_THREAD) = 2'
        opaque = '2 ???( <unfinished ...>'
        group_exit = '1 exit_group(0 <unfinished ...>'
        resume = '2 <... ??? resumed>)              = ?'
        for end in (group_exit, '1 +++ killed by SIGKILL +++'):
            for tail, form in (([], 'unpaired'), ([resume, '2 +++ exited with 0 +++'], 'paired')):
                discharged = []
                list(trace_events(start + [clone, end, opaque, *tail], '/',
                                  group_exit_unfinished=lambda *item: discharged.append(item), require_closed=False))
                self.assertEqual(discharged, [('2', form)])
        for label, records in (
            ('no exit', [clone, opaque]),
            ('exit after opaque', [clone, opaque, group_exit]),
            ('different group', [clone.replace('|CLONE_THREAD', ''), group_exit, opaque]),
            ('unknown tgid', [group_exit, opaque]),
            ('later syscall', [clone, group_exit, opaque, '2 access("/tmp/b", R_OK) = 0']),
            ('numeric result', [clone, group_exit, opaque, '2 <... ??? resumed>) = 0']),
            ('errno result', [clone, group_exit, opaque, '2 <... ??? resumed>) = -1 EINVAL']),
            ('paired without exit', [clone, opaque, resume]),
            ('paired then syscall', [clone, group_exit, opaque, resume, '2 access("/tmp/b", R_OK) = 0']),
            ('two resumes', [clone, group_exit, opaque, resume, resume]),
            ('late resume', [clone, group_exit, opaque, '2 +++ exited with 0 +++', resume]),
            ('resume without entry', [clone, group_exit, resume]),
        ):
            with self.subTest(label=label):
                discharged = []
                with self.assertRaises(AuditError) as error:
                    list(trace_events(start + records, '/',
                                      group_exit_unfinished=lambda *item: discharged.append(item), require_closed=False))
                self.assertIn(resume if label in {'two resumes', 'late resume', 'resume without entry'} else opaque,
                              str(error.exception))
                self.assertEqual(discharged, [])

    opaque_entry = '16717 ???( <unfinished ...>'
    opaque_resume = '16717 <... ??? resumed>)              = ?'
    sibling_killed = '16706 +++ killed by SIGKILL +++'
    opaque_tid_killed = '16717 +++ killed by SIGKILL +++'

    def opaque_trace(self, records, *, attributed=True, require_closed=True):
        start = ['16706 execve("/tmp/probe", ["probe"], 0x1) = 0']
        if attributed:
            start.append('16706 clone(child_stack=NULL, flags=CLONE_VM|CLONE_SIGHAND|CLONE_THREAD) = 16717')
        discharged = []
        reads = list(trace_events(start + records, '/checkout', require_closed=require_closed,
                                  group_exit_unfinished=lambda *item: discharged.append(item)))
        self.assertEqual([read.path for read in reads], ['/tmp/probe'])
        return discharged

    def test_opaque_entry_cannot_use_its_own_sigkill_reap(self):
        for is_child in (False, True):
            for paired in (False, True):
                with self.subTest(is_child=is_child, paired=paired):
                    tid = '2' if is_child else '1'
                    entry = f'{tid} ???( <unfinished ...>'
                    lines = ['1 execve("/tmp/probe", ["probe"], 0x1) = 0']
                    if is_child:
                        lines.append('1 clone(child_stack=NULL, flags=CLONE_VM|CLONE_SIGHAND|CLONE_THREAD) = 2')
                    lines.append(entry)
                    if paired:
                        lines.append(f'{tid} <... ??? resumed>) = ?')
                    lines.append(f'{tid} +++ killed by SIGKILL +++')
                    if is_child:
                        lines.append('1 +++ exited with 0 +++')
                    discharged = []
                    with self.assertRaisesRegex(AuditError, r'audit inconclusive \(opaque record\)') as err:
                        list(trace_events(lines, '/checkout', group_exit_unfinished=lambda *x: discharged.append(x)))
                    self.assertIn(entry, str(err.exception))
                    self.assertEqual(discharged, [])

    def test_opaque_entry_cannot_use_group_witness_printed_after_entry(self):
        for tail in ([], [self.opaque_resume]):
            with self.subTest(paired=bool(tail)), self.assertRaisesRegex(
                    AuditError, r'audit inconclusive \(opaque record\)'):
                self.opaque_trace([self.opaque_entry, self.sibling_killed, *tail, self.opaque_tid_killed])

    def test_opaque_entry_cannot_use_wrong_or_missing_own_reap(self):
        message = f'audit inconclusive (opaque record) without known group exit: {self.opaque_entry!r}'
        for tail in ([], [self.opaque_resume]):
            for reap in ('16717 +++ exited with 0 +++', '16717 +++ killed by SIGTERM +++'):
                with self.subTest(paired=bool(tail), reap=reap), self.assertRaises(AuditError) as error:
                    self.opaque_trace([self.opaque_entry, self.sibling_killed, *tail, reap])
                self.assertEqual(str(error.exception), message)
            with self.subTest(paired=bool(tail), reap='missing'):
                with self.assertRaisesRegex(AuditError, 'missing reap records for TIDs 16717$'):
                    self.opaque_trace([self.opaque_entry, self.sibling_killed, *tail])
                with self.assertRaises(AuditError) as error:
                    self.opaque_trace([self.opaque_entry, self.sibling_killed, *tail], require_closed=False)
                self.assertEqual(str(error.exception), message)

    def test_opaque_entry_still_requires_group_and_no_later_syscall(self):
        # Closure would otherwise reject the orphan after EOF; require the
        # distinct entry-layer error even with both reap records present.
        with self.assertRaises(AuditError) as error:
            self.opaque_trace([self.opaque_entry, self.sibling_killed, self.opaque_tid_killed], attributed=False)
        self.assertEqual(str(error.exception), 'audit inconclusive (opaque record) without known group exit: '
                         f'{self.opaque_entry!r}: {self.opaque_entry!r}')
        later = '16717 access("/checkout/hidden", R_OK) = 0'
        with self.assertRaises(AuditError) as error:
            self.opaque_trace([self.opaque_entry, later, self.sibling_killed, self.opaque_tid_killed])
        self.assertEqual(str(error.exception),
                         f'syscall after identity-free unfinished record {self.opaque_entry!r}: {later!r}')

    def test_hosted_opaque_shapes_stay_inconclusive_without_group_exit(self):
        # WBA and RT-NAT job logs supply the entry only. Give each synthetic
        # neighbors and a complete census, but no pre-existing group witness.
        for tid, prior, reap in (
            ('17484', 'execve("/tmp/probe", ["probe"], 0x1) = 0', 'exited with 0'),
            ('20260', 'access("/tmp/probe", F_OK) = 0', 'killed by SIGKILL'),
        ):
            with self.subTest(tid=tid):
                entry = f'{tid} ???( <unfinished ...>'
                lines = [f'{tid} {prior}', entry, f'{tid} +++ {reap} +++']
                discharged = []
                with self.assertRaisesRegex(AuditError, r'audit inconclusive \(opaque record\)') as err:
                    list(trace_events(lines, '/checkout', group_exit_unfinished=lambda *x: discharged.append(x)))
                self.assertIn(entry, str(err.exception))
                self.assertEqual(discharged, [])

    def test_opaque_entry_keeps_earlier_witness_precedence(self):
        for tail, form in (([], 'unpaired'), ([self.opaque_resume], 'paired')):
            with self.subTest(form=form):
                self.assertEqual(self.opaque_trace([self.sibling_killed, self.opaque_entry,
                                                   *tail, self.opaque_tid_killed]), [('16717', form)])

    # Reduced from the complete raw trace of run 49476326174 (shard 5,
    # lang_elab_native_stack_depth): a helper sends SIGABRT to the ken child
    # 17173, its thread 17176 prints an identity-free entry, and the group is
    # then reaped by that signal. 17172 stands in for the unrelated group
    # whose record (17171 close in the raw trace) falls between entry and reap.
    fatal_signal_entry = '17176 ???( <unfinished ...>'
    fatal_signal_delivery = '17173 --- SIGABRT {si_signo=SIGABRT, si_code=SI_USER, si_pid=17174, si_uid=1001} ---'
    fatal_signal_start = [
        '17172 execve("/tmp/sh", ["sh"], 0x1) = 0',
        '17172 clone3({flags=CLONE_VM|CLONE_VFORK|CLONE_CLEAR_SIGHAND, exit_signal=SIGCHLD, '
        'stack=0x768f5b13a000, stack_size=0x9000}, 88) = 17173',
        '17173 execve("/tmp/ken", ["ken", "repl"], 0x1) = 0',
        '17173 clone3({flags=CLONE_VM|CLONE_FS|CLONE_FILES|CLONE_SIGHAND|CLONE_THREAD|CLONE_SYSVSEM|CLONE_SETTLS|'
        'CLONE_PARENT_SETTID|CLONE_CHILD_CLEARTID, child_tid=0x7b70d24f1ce8, parent_tid=0x7b70d24f1990, exit_signal=0, '
        'stack=0x7b70d24e1000, stack_size=0xf200, tls=0x7b70d24f16c0} => {parent_tid=[17175]}, 88) = 17175',
        '17173 clone3({flags=CLONE_VM|CLONE_FS|CLONE_FILES|CLONE_SIGHAND|CLONE_THREAD|CLONE_SYSVSEM|CLONE_SETTLS|'
        'CLONE_PARENT_SETTID|CLONE_CHILD_CLEARTID, child_tid=0x7b70d21ffce8, parent_tid=0x7b70d21ff990, exit_signal=0, '
        'stack=0x7b70c21ff000, stack_size=0xffff200, tls=0x7b70d21ff6c0} => {parent_tid=[17176]}, 88) = 17176',
    ]
    fatal_signal_end = [
        '17172 close(4<pipe:[48551]>)            = 0',
        '17175 +++ killed by SIGABRT (core dumped) +++',
        '17176 +++ killed by SIGABRT (core dumped) +++',
        '17173 +++ killed by SIGABRT (core dumped) +++',
        '17172 +++ killed by SIGABRT (core dumped) +++',
    ]

    def fatal_signal_trace(self, records):
        discharged = []
        reads = list(trace_events(records, '/checkout', group_exit_unfinished=lambda *item: discharged.append(item)))
        self.assertEqual([read.path for read in reads], ['/tmp/sh', '/tmp/ken'])
        return discharged

    def assert_fatal_signal_refused(self, records):
        discharged = []
        with self.assertRaises(AuditError) as error:
            list(trace_events(records, '/checkout', group_exit_unfinished=lambda *item: discharged.append(item)))
        self.assertEqual(str(error.exception),
                         f'audit inconclusive (opaque record) without known group exit: {self.fatal_signal_entry!r}')
        self.assertEqual(discharged, [])

    def test_opaque_entry_discharged_by_delivered_fatal_signal(self):
        # (d) a delivery stop for SIG_X on the entry's group precedes the
        # entry; (a)-(c) the entry's next record is its own SIG_X reap and
        # every group record from entry to reap is a SIG_X reap.
        records = [*self.fatal_signal_start, self.fatal_signal_delivery, self.fatal_signal_entry,
                   *self.fatal_signal_end]
        self.assertEqual(self.fatal_signal_trace(records), [('17176', 'killed')])

    def test_opaque_entry_fatal_signal_refusals(self):
        start, delivery, entry, end = (self.fatal_signal_start, self.fatal_signal_delivery,
                                       self.fatal_signal_entry, self.fatal_signal_end)
        other_group = delivery.replace('17173 ---', '17172 ---', 1)
        group_stop = '17173 --- stopped by SIGABRT ---'
        sigkill = [line.replace('SIGABRT (core dumped)', 'SIGKILL') for line in end]
        for label, records in (
            ('c1 no delivery stop', [*start, entry, *end]),
            ('c2 delivery between entry and reap', [*start, entry, delivery, *end]),
            ('c3 delivered signal differs from reaps', [*start, delivery.replace('SIGABRT', 'SIGSEGV'), entry, *end]),
            ('c4 delivery on another known group', [*start, other_group, entry, *end]),
            ('c5 group-stop is not a delivery', [*start, group_stop, entry, *end]),
            ('c6 entry resumes before its reap',
             [*start, delivery, entry, '17176 <... ??? resumed>)              = ?', *end]),
            ('c7 sibling exits normally between entry and reap',
             [*start, delivery, entry, *[line.replace('killed by SIGABRT (core dumped)', 'exited with 0')
                                         if line.startswith('17175 ') else line for line in end]]),
            ('c8 SIGKILL is never a delivery witness',
             [*start, delivery.replace('SIGABRT', 'SIGKILL'), entry, *sigkill]),
        ):
            with self.subTest(label):
                self.assert_fatal_signal_refused(records)

    # Reduced from the complete raw trace of run 50456305509 (shard 4,
    # px4b_native_production): rustup 18876 starts threads 18877-18878, then
    # execs rustc. The exec kills its sibling threads before it returns;
    # 18878 prints an identity-free entry and is reaped before the resume.
    exec_entry = '18878 ???( <unfinished ...>'
    exec_start = [
        '18876 execve("/tmp/rustup", ["rustc"], 0x1) = 0',
        '18876 clone3({flags=CLONE_VM|CLONE_FS|CLONE_FILES|CLONE_SIGHAND|CLONE_THREAD|CLONE_SYSVSEM|CLONE_SETTLS|'
        'CLONE_PARENT_SETTID|CLONE_CHILD_CLEARTID, child_tid=0x7fb8827ffce8, parent_tid=0x7fb8827ff990, exit_signal=0, '
        'stack=0x7fb8825ff000, stack_size=0x1ff200, tls=0x7fb8827ff6c0} => {parent_tid=[18877]}, 88) = 18877',
        '18876 clone3({flags=CLONE_VM|CLONE_FS|CLONE_FILES|CLONE_SIGHAND|CLONE_THREAD|CLONE_SYSVSEM|CLONE_SETTLS|'
        'CLONE_PARENT_SETTID|CLONE_CHILD_CLEARTID, child_tid=0x7fb8825fece8, parent_tid=0x7fb8825fe990, exit_signal=0, '
        'stack=0x7fb8823fe000, stack_size=0x1ff200, tls=0x7fb8825fe6c0} => {parent_tid=[18878]}, 88) = 18878',
    ]
    exec_call = '18876 execve("/tmp/rustc", ["rustc"], 0x1 <unfinished ...>'
    exec_reaps = ['18878 +++ exited with 0 +++', '18877 +++ exited with 0 +++']
    exec_resume = '18876 <... execve resumed>)             = 0'
    exec_end = ['18876 exit_group(0)                     = ?', '18876 +++ exited with 0 +++']

    def exec_trace(self, records):
        discharged = []
        reads = list(trace_events(records, '/checkout', group_exit_unfinished=lambda *item: discharged.append(item)))
        self.assertEqual([read.path for read in reads], ['/tmp/rustup', '/tmp/rustc'])
        return discharged

    def assert_exec_refused(self, records):
        discharged = []
        with self.assertRaises(AuditError) as error:
            list(trace_events(records, '/checkout', group_exit_unfinished=lambda *item: discharged.append(item)))
        self.assertEqual(str(error.exception),
                         f'audit inconclusive (opaque record) without known group exit: {self.exec_entry!r}')
        self.assertNotIn(('18878', 'exec'), discharged)

    def test_opaque_entry_discharged_by_sibling_exec(self):
        records = [*self.exec_start, self.exec_call, self.exec_entry, *self.exec_reaps,
                   self.exec_resume, *self.exec_end]
        self.assertEqual(self.exec_trace(records), [('18878', 'exec')])

    def test_opaque_entry_exec_refusals(self):
        start, call, entry, reaps, resume, end = (self.exec_start, self.exec_call, self.exec_entry,
                                                  self.exec_reaps, self.exec_resume, self.exec_end)
        failed = resume.replace('= 0', '= -1 ENOENT (No such file or directory)')
        sibling_read = '18877 openat(AT_FDCWD, "/tmp/input", O_RDONLY) = 3'
        for label, records in (
            ('e1 exec entry after the opaque entry', [*start, entry, call, *reaps, resume, *end]),
            ('e2 exec fails', [*start, call, entry, *reaps, failed, *end]),
            ('e3 group record other than a reap before the exec returns',
             [*start, call, entry, sibling_read, *reaps, resume, *end]),
            ('e4 entry thread not reaped before the exec returns',
             [*start, call, entry, reaps[1], resume, *end, reaps[0]]),
            ('e5 no exec', [*start, entry, *reaps, *end]),
        ):
            with self.subTest(label):
                try:
                    self.assert_exec_refused(records)
                except AuditError as error:  # refused earlier by the record census
                    self.assertNotIn('exec', str(error))

    def exec_group(self, threads):
        """A group of `threads` more threads whose first one is in an exec."""
        clone = '44361 clone3({flags=CLONE_VM|CLONE_FILES|CLONE_SIGHAND|CLONE_THREAD}, 88) = '
        return ['44361 execve("/tmp/rustup", ["rustfmt"], 0x1) = 0', *(f'{clone}{tid}' for tid in threads),
                '44361 execve("/tmp/rustc", ["rustfmt"], 0x1 <unfinished ...>']

    def test_opaque_entries_of_several_threads_discharged_by_one_exec(self):
        # The first case has the records of job 163659408528, where all tests passed.
        opaque, reaped = '{} ???( <unfinished ...>'.format, '{} +++ exited with 0 +++'.format
        resume = '44361 <... execve resumed>)             = 0'
        end = ['44361 exit_group(0)                     = ?', reaped('44361')]
        for entries, reaps in (
            (['44363', '44362'], ['44365', '44364', '44363', '44362']),
            (['44364', '44362', '44363'], ['44365', '44363', '44364', '44362']),
        ):
            with self.subTest(entries=entries):
                records = [*self.exec_group(sorted(reaps)), *map(opaque, entries), *map(reaped, reaps),
                           resume, *end]
                self.assertEqual(sorted(self.exec_trace(records)), [(tid, 'exec') for tid in sorted(entries)])

    def test_opaque_entries_of_several_threads_exec_refusals(self):
        # The refusal names the first entry that stays open. Where that is the entry of
        # 44363, it is so only because the other entry, after it, does not meet the rule.
        first, second = '44363 ???( <unfinished ...>', '44362 ???( <unfinished ...>'
        reap_1, reap_2 = '44363 +++ exited with 0 +++', '44362 +++ exited with 0 +++'
        resume = '44361 <... execve resumed>)             = 0'
        end = ['44361 exit_group(0)                     = ?', '44361 +++ exited with 0 +++']
        *start, call = self.exec_group(['44362', '44363'])
        failed = resume.replace('= 0', '= -1 ENOENT (No such file or directory)')
        read = '44362 openat(AT_FDCWD, "/tmp/input", O_RDONLY) = 3'
        opaque = 'audit inconclusive (opaque record) without known group exit: {!r}'.format
        for label, message, records in (
            ('t1 the second thread is never reaped', 'incomplete trace: missing reap records for TIDs 44362',
             [*start, call, first, second, reap_1, resume, *end]),
            ('t2 it is reaped after the exec has returned', opaque(first),
             [*start, call, first, second, reap_1, resume, reap_2, *end]),
            ('t3 it entered before the exec was in flight', opaque(second),
             [*start, second, call, first, reap_1, reap_2, resume, *end]),
            ('t4 it makes another call between the two', opaque(first),
             [*start, call, first, read, second, reap_1, reap_2, resume, *end]),
            ('t5 the exec fails', opaque(first), [*start, call, first, second, reap_1, reap_2, failed, *end]),
        ):
            with self.subTest(label):
                with self.assertRaises(AuditError) as error:
                    list(trace_events(records, '/checkout'))
                self.assertEqual(str(error.exception), message)

    # Reduced from a local strace 6.13 trace of a program that forks children
    # and kills each at once. 57 such entries were provoked while each child's
    # next call would have made a directory of its own: none was made.
    kill_entry = '439222 ???( <unfinished ...>'
    kill_start = [
        '436975 execve("/tmp/race", ["race"], 0x1) = 0',
        '436975 clone(child_stack=NULL, flags=CLONE_CHILD_CLEARTID|CLONE_CHILD_SETTID|SIGCHLD, '
        'child_tidptr=0x77a914137a10) = 439222',
    ]
    kill_call = '436975 kill(439222, SIGKILL <unfinished ...>'
    kill_result = '436975 <... kill resumed>)              = 0'
    kill_entry_end = '439222 <... ??? resumed>)               = ?'
    kill_reap = '439222 +++ killed by SIGKILL +++'
    kill_end = ['436975 exit_group(0)                     = ?', '436975 +++ exited with 0 +++']

    def test_opaque_entry_discharged_by_sigkill_in_flight(self):
        for tail in ([], [self.kill_entry_end]):
            with self.subTest(paired=bool(tail)):
                discharged = []
                reads = list(trace_events(
                    [*self.kill_start, self.kill_call, self.kill_entry, self.kill_result, *tail, self.kill_reap,
                     *self.kill_end], '/', group_exit_unfinished=lambda *item: discharged.append(item)))
                self.assertEqual([read.path for read in reads], ['/tmp/race'])
                self.assertEqual(discharged, [('439222', 'sigkill')])

    def test_opaque_entry_sigkill_refusals(self):
        # Each row leaves open that the entry's call ran before the process died.
        start, call, entry, result, reap, end = (self.kill_start, self.kill_call, self.kill_entry,
                                                 self.kill_result, self.kill_reap, self.kill_end)
        thread = ('439222 clone(child_stack=0x1, flags=CLONE_VM|CLONE_FILES|CLONE_SIGHAND|CLONE_THREAD) = 439223')
        for label, records in (
            ('k1 no recorded sender', [*start, entry, reap, *end]),
            ('k2 kill begins after the entry', [*start, entry, call, result, reap, *end]),
            ('k3 kill fails', [*start, call, entry, result.replace('= 0', '= -1 EPERM (Operation not permitted)'),
                               reap, *end]),
            ('k4 kill of another process', [*start, call.replace('439222', '439221'), entry, result, reap, *end]),
            ('k5 another signal is sent', [*start, call.replace('SIGKILL', 'SIGTERM'), entry, result, reap, *end]),
            ('k6 kill returns after the reap', [*start, call, entry, reap, result, *end]),
            ('k7 reaped by another signal', [*start, call, entry, result, reap.replace('SIGKILL', 'SIGTERM'), *end]),
            ('k8 exits normally', [*start, call, entry, result, '439222 +++ exited with 0 +++', *end]),
            ('k9 its process still makes calls',
             [*start, thread, call, entry, result, '439223 openat(AT_FDCWD, "/tmp/input", O_RDONLY) = 3',
              '439223 +++ killed by SIGKILL +++', reap, *end]),
            ('k10 the entry ends before the kill returns',
             [*start, call, entry, self.kill_entry_end, result, reap, *end]),
        ):
            with self.subTest(label):
                discharged = []
                with self.assertRaises(AuditError) as error:
                    list(trace_events(records, '/', group_exit_unfinished=lambda *item: discharged.append(item)))
                self.assertEqual(str(error.exception),
                                 f'audit inconclusive (opaque record) without known group exit: {entry!r}')
                self.assertEqual(discharged, [])

    # Reduced from a local run of 200 children, each killed through a pidfd in
    # a loop of system calls. CI run 53060205148, shard 6, has the same entry:
    # Ken's own host ends the command of `timeout` in this way.
    pidfd_entry = '2885418 ???( <unfinished ...>'
    pidfd_start = [
        '2885053 execve("/usr/local/python/current/bin/python3", ["python3", "-I", "p.py", "200"], 0x7fff295a5068) = 0',
        '2885053 clone(child_stack=NULL, flags=CLONE_CHILD_CLEARTID|CLONE_CHILD_SETTID|SIGCHLD, '
        'child_tidptr=0x75507aa6de50) = 2885418',
    ]
    pidfd_call = '2885053 pidfd_send_signal(3<pid:2885418>, SIGKILL, NULL, 0 <unfinished ...>'
    pidfd_result = '2885053 <... pidfd_send_signal resumed>) = 0'
    pidfd_entry_end = '2885418 <... ??? resumed>)              = ?'
    pidfd_wait = ['2885053 waitid(P_PIDFD, 3<pid:2885418>,  <unfinished ...>',
                  '2885418 +++ killed by SIGKILL +++',
                  '2885053 <... waitid resumed>{si_signo=SIGCHLD, si_code=CLD_KILLED, si_pid=2885418, '
                  'si_status=SIGKILL}, WEXITED, NULL) = 0']
    pidfd_end = ['2885053 exit_group(0)                   = ?', '2885053 +++ exited with 0 +++']

    def test_opaque_entry_discharged_by_sigkill_through_a_pidfd(self):
        for tail in ([], [self.pidfd_entry_end]):
            with self.subTest(paired=bool(tail)):
                discharged = []
                reads = list(trace_events(
                    [*self.pidfd_start, self.pidfd_call, self.pidfd_entry, self.pidfd_result, *tail,
                     *self.pidfd_wait, *self.pidfd_end], '/',
                    group_exit_unfinished=lambda *item: discharged.append(item)))
                self.assertEqual([read.path for read in reads], ['/usr/local/python/current/bin/python3'])
                self.assertEqual(discharged, [('2885418', 'sigkill')])

    def test_opaque_entry_pidfd_refusals(self):
        # Each row leaves open that the entry's call ran before the process died.
        start, call, entry, result, wait, end = (self.pidfd_start, self.pidfd_call, self.pidfd_entry,
                                                 self.pidfd_result, self.pidfd_wait, self.pidfd_end)
        process = '3<pid:2885418>'
        for label, records in (
            ('p1 another signal is sent', [*start, call.replace('SIGKILL', 'SIGTERM'), entry, result, *wait, *end]),
            ('p2 a pidfd of another process', [*start, call.replace('2885418', '2885417'), entry, result, *wait, *end]),
            # strace asks for the process at each call: the number names a new
            # process once it was closed and used again.
            ('p3 a number that was closed and used again',
             [*start, f'2885053 pidfd_send_signal({process}, 0, NULL, 0) = 0', f'2885053 close({process}) = 0',
              call.replace('2885418', '2885417'), entry, result, *wait, *end]),
            ('p4 a pidfd whose process is not known',
             [*start, call.replace(process, '3<anon_inode:[pidfd]>'), entry, result, *wait, *end]),
            ('p5 a number that strace did not decode', [*start, call.replace(process, '3'), entry, result, *wait, *end]),
            ('p6 the call fails',
             [*start, call, entry, result.replace('= 0', '= -1 EPERM (Operation not permitted)'), *wait, *end]),
            ('p7 the call begins after the entry', [*start, entry, call, result, *wait, *end]),
            ('p8 the call returned before the entry',
             [*start, call.replace(' <unfinished ...>', ') = 0'), entry, *wait, *end]),
            ('p9 the entry ends before the call returns',
             [*start, call, entry, self.pidfd_entry_end, result, *wait, *end]),
            ('p10 the call shows no result',
             [*start, call, entry, result.replace('= 0', '= ?'), wait[1], '2885053 +++ killed by SIGKILL +++']),
            ('p11 flags that change whom it reaches',
             [*start, call.replace('NULL, 0', 'NULL, 0x4'), entry, result, *wait, *end]),
        ):
            with self.subTest(label):
                discharged = []
                with self.assertRaises(AuditError) as error:
                    list(trace_events(records, '/', group_exit_unfinished=lambda *item: discharged.append(item)))
                self.assertEqual(str(error.exception),
                                 f'audit inconclusive (opaque record) without known group exit: {entry!r}')
                self.assertEqual(discharged, [])

    def test_opaque_context_shows_a_signal_through_a_pidfd(self):
        call = self.pidfd_call.replace('SIGKILL', 'SIGTERM')
        records = [*self.pidfd_start, call, self.pidfd_entry, self.pidfd_result, *self.pidfd_wait, *self.pidfd_end]
        with self.assertRaises(OpaqueRecordError) as error:
            list(trace_events(records, '/'))
        _, *shown = opaque_context(records, error.exception)
        self.assertEqual(shown, records[1:-len(self.pidfd_end)])

    # Reduced from CI run 52408069701, shard 4: the records that create, start,
    # signal and end its processes. A worker of `ken run` finds its parent gone
    # and kills itself (thread 23189) while its other thread (23190) runs.
    own_kill_start = [
        '23178 execve("/target/lang_elab_worker_parent_death", ["lang_elab_worker_parent_death"], 0x1) = 0',
        '23178 clone3({flags=CLONE_VM|CLONE_FS|CLONE_FILES|CLONE_SIGHAND|CLONE_THREAD|CLONE_SYSVSEM|CLONE_SETTLS|'
        'CLONE_PARENT_SETTID|CLONE_CHILD_CLEARTID, exit_signal=0} => {parent_tid=[23181]}, 88) = 23181',
        '23181 clone3({flags=CLONE_VM|CLONE_VFORK|CLONE_CLEAR_SIGHAND, exit_signal=SIGCHLD}, 88 <unfinished ...>',
        '23184 execve("/target/ken", ["ken", "run"], 0x1 <unfinished ...>',
        '23181 <... clone3 resumed>)             = 23184',
        '23184 <... execve resumed>)             = 0',
        '23184 clone3({flags=CLONE_VM|CLONE_VFORK|CLONE_CLEAR_SIGHAND, exit_signal=SIGCHLD}, 88 <unfinished ...>',
        '23188 execve("/target/ken", ["ken", "run"], 0x1 <unfinished ...>',
        '23184 <... clone3 resumed>)             = 23188',
        '23188 <... execve resumed>)             = 0',
        '23181 kill(23184, SIGKILL <unfinished ...>',
        '23181 <... kill resumed>)               = 0',
        '23184 +++ killed by SIGKILL +++',
        *(f'23188 clone3({{flags=CLONE_VM|CLONE_FS|CLONE_FILES|CLONE_SIGHAND|CLONE_THREAD|CLONE_SYSVSEM|CLONE_SETTLS|'
          f'CLONE_PARENT_SETTID|CLONE_CHILD_CLEARTID, exit_signal=0}} => {{parent_tid=[{tid}]}}, 88) = {tid}'
          for tid in (23189, 23190)),
    ]
    own_kill_call = '23189 kill(23188, SIGKILL <unfinished ...>'
    own_kill_entry = '23190 ???( <unfinished ...>'
    own_kill_result = '23189 <... kill resumed>)               = ?'
    own_kill_entry_end = '23190 <... ??? resumed>)                = ?'
    own_kill_end = [
        '23189 +++ killed by SIGKILL +++',
        '23190 +++ killed by SIGKILL +++',
        '23188 +++ killed by SIGKILL +++',
        '23181 exit(0)                           = ?',
        '23178 exit_group(0)                     = ?',
        '23181 +++ exited with 0 +++',
        '23178 +++ exited with 0 +++',
    ]

    def test_opaque_entry_discharged_by_a_kill_of_its_own_process(self):
        for tail in ([], [self.own_kill_entry_end]):
            with self.subTest(paired=bool(tail)):
                discharged = []
                reads = list(trace_events(
                    [*self.own_kill_start, self.own_kill_call, self.own_kill_entry, self.own_kill_result, *tail,
                     *self.own_kill_end], '/', group_exit_unfinished=lambda *item: discharged.append(item)))
                self.assertEqual({read.path for read in reads}, {'/target/lang_elab_worker_parent_death',
                                                                 '/target/ken'})
                self.assertEqual(discharged, [('23190', 'sigkill')])

    def test_opaque_entry_own_kill_refusals(self):
        # Each row leaves open that the entry's call ran before the process died.
        start, call, entry, result, entry_end, end = (
            self.own_kill_start, self.own_kill_call, self.own_kill_entry, self.own_kill_result,
            self.own_kill_entry_end, self.own_kill_end)
        failed = result.replace('= ?', '= -1 EPERM (Operation not permitted)')
        third = ('23188 clone3({flags=CLONE_VM|CLONE_FILES|CLONE_SIGHAND|CLONE_THREAD, exit_signal=0} => '
                 '{parent_tid=[23191]}, 88) = 23191')
        for label, records in (
            ('o1 it kills another process', [*start, call.replace('23188', '23184'), entry, result, entry_end, *end]),
            ('o2 it sends another signal', [*start, call.replace('SIGKILL', 'SIGTERM'), entry, result, entry_end, *end]),
            ('o3 its kill fails', [*start, call, entry, failed, entry_end, *end]),
            ('o4 the entry ends before the kill', [*start, call, entry, entry_end, result, *end]),
            ('o5 its kill begins after the entry', [*start, entry, call, result, entry_end, *end]),
            ('o6 its process still makes calls',
             [*start, third, call, entry, result, '23191 openat(AT_FDCWD, "/tmp/input", O_RDONLY) = 3', entry_end,
              '23191 +++ killed by SIGKILL +++', *end]),
            ('o7 its kill returns 0', [*start, call, entry, result.replace('= ?', '= 0'), entry_end, *end]),
            ('o8 the sender exits',
             [*start, call, entry, result, entry_end, '23189 +++ exited with 0 +++', *end[1:]]),
            # A sender outside the process dies in its own kill. Nobody knows
            # whether its signal was sent.
            ('o9 the kill of another process shows no result',
             [*self.kill_start, self.kill_call, self.kill_entry, self.kill_result.replace('= 0', '= ?'),
              self.kill_reap, '436975 +++ killed by SIGKILL +++']),
        ):
            entry = next(line for line in records if '???( ' in line)
            with self.subTest(label):
                discharged = []
                with self.assertRaises(AuditError) as error:
                    list(trace_events(records, '/', group_exit_unfinished=lambda *item: discharged.append(item)))
                self.assertEqual(str(error.exception),
                                 f'audit inconclusive (opaque record) without known group exit: {entry!r}')
                self.assertEqual(discharged, [])

    def test_opaque_context_is_the_group_and_what_reaches_it(self):
        start, call, entry, reap, end = (self.kill_start, self.kill_call.replace('SIGKILL', 'SIGTERM'),
                                         self.kill_entry, self.kill_reap, self.kill_end)
        unrelated = '436975 access("/tmp/unrelated", R_OK) = 0'
        records = [*start, unrelated, call, entry, self.kill_result, unrelated, reap, *end]
        with self.assertRaises(OpaqueRecordError) as error:
            list(trace_events(records, '/'))
        source, *shown = opaque_context(records, error.exception)
        self.assertEqual(source, 'nothing discharged the record by the end of the trace; group 439222; '
                         f'record {entry!r}')
        self.assertEqual(shown, [start[1], call, entry, self.kill_result, reap])

    def test_opaque_context_is_bounded_and_keeps_the_last_reap(self):
        own = [f'439222 access("/tmp/{n}", R_OK) = 0' for n in range(300)]
        sibling = [line.replace('439222', '439223', 1) for line in own]
        clone = '439222 clone(child_stack=0x1, flags=CLONE_VM|CLONE_FILES|CLONE_SIGHAND|CLONE_THREAD) = 439223'
        reaps = ['439223 +++ exited with 0 +++', self.kill_reap]
        with self.assertRaises(OpaqueRecordError) as error:
            list(trace_events([*self.kill_start, clone, *own, self.kill_entry, *sibling, *reaps, *self.kill_end], '/'))
        _, *shown = opaque_context(
            [*self.kill_start, clone, *own, self.kill_entry, *sibling, *reaps, *self.kill_end], error.exception)
        omitted = len(sibling) + len(reaps) - CONTEXT_AFTER - CONTEXT_LAST
        self.assertEqual(shown, [*own[1 - CONTEXT_BEFORE:], self.kill_entry, *sibling[:CONTEXT_AFTER],
                                 f'({omitted} records omitted)', *[*sibling, *reaps][-CONTEXT_LAST:]])

    def test_archived_unpaired_mrc_group_exit(self):
        # Reduced from the archived local strace 6.13 MRC capture around line
        # 14997. Start at the decoded group parent; omit independent TIDs.
        trace = '''1699346 execve("/toolchain/rustc", [], 0x1) = 0
1699346 clone3({flags=CLONE_VM|CLONE_FILES|CLONE_THREAD}, 88 <unfinished ...>
1699346 <... clone3 resumed> => {parent_tid=[1699348]}) = 1699348
1699346 exit_group(0 <unfinished ...>
1699348 ???( <unfinished ...>
1699346 <... exit_group resumed>)       = ?
'''
        discharged = []
        list(trace_events(trace.splitlines(), '/', group_exit_unfinished=lambda *item: discharged.append(item), require_closed=False))
        self.assertEqual(discharged, [('1699348', 'unpaired')])

    def test_escaped_path_and_unresolved_descriptor(self):
        self.assertEqual(self.read(r'1 openat(AT_FDCWD</checkout>, "examples/a\011b", O_RDONLY) = 4'),
                         ["/checkout/examples/a\tb"])
        with self.assertRaisesRegex(AuditError, "undecoded dirfd"):
            self.read('1 openat(AT_FDCWD, "examples/relative", O_RDONLY) = 4')

    def test_non_syscall_records_rejected(self):
        for line in ('[pid 2] +++ killed by SIGKILL +++',
                     '17096 +++ killed by SIGABRT (core dumped) +++',
                     '1 --- SIGCHLD {si_signo=SIGCHLD} ---',
                     '2 --- stopped by SIGSTOP ---', '+++ exited with 1 +++'):
            with self.subTest(line=line), self.assertRaisesRegex(AuditError, 'unrecognized strace record'):
                self.read(line)

    def test_deleted_directory_fd_decodes_for_listing(self):
        reads = list(trace_events(['1 getdents64(5</x/directory>(deleted), [], 32768) = 0'], '/', require_closed=False))
        self.assertEqual([(r.path, r.fd_path) for r in reads], [('/x/directory', '/x/directory')])

    def test_deleted_cwd_decodes_for_relative_read(self):
        self.assertEqual(self.read('1 openat(AT_FDCWD</x/y (deleted)>, "child", O_RDONLY) = -1 ENOENT'),
                         ['/x/y/child'])

    def test_bare_fstat_only_drops_closed_descriptor(self):
        self.assertEqual(self.read('1 fstat(1, 0x123) = -1 EBADF (Bad file descriptor)'), [])
        record = '1 fstat(1, {st_mode=S_IFREG|0644}) = 0'
        with self.assertRaises(AuditError) as caught:
            self.read(record)
        self.assertEqual(str(caught.exception), f'undecoded fstat fd: {record!r}')

    def test_dependency_escapes_and_continuations(self):
        self.assertEqual(dep_inputs('target/out.d: crates/q/src/lib.rs library/a\\ b \\\n library/c\n\nlib.rs:\n'),
                         ['crates/q/src/lib.rs', 'library/a b', 'library/c'])


@unittest.skipUnless(shutil.which('strace'), 'strace is not installed')
class ReapProducerTests(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name).resolve()
        self.env = {**os.environ, 'KEN_READ_AUDIT_DIR': str(self.root)}
        self.env.pop('KEN_READ_AUDIT_UNTRACED', None)
        self.wrapper = Path(__file__).resolve().with_name('ci-read-audit-run')

    def run_fixture(self, *argv, timeout=12):
        subprocess.run([self.wrapper, *argv], cwd=self.root, env=self.env, check=True, timeout=timeout)
        trace, = self.root.glob(f'{Path(argv[0]).name}.*')
        return trace.read_text().splitlines()

    def parse(self, lines):
        try:
            return list(trace_events(lines, str(self.root)))
        except OpaqueRecordError as error:
            error.add_note('\n'.join(opaque_context(lines, error)))
            raise

    def test_root_children_and_orphans_have_real_reap_records(self):
        probe = self.root / 'child-input'
        probe.touch()
        normal = self.run_fixture('/bin/sh', '-c', '/bin/sh -c \'test -r "$1"\' sh "$1"; exit "$?"',
                                  'sh', str(probe))
        reads = self.parse(normal)
        root = normal[1].split()[0]
        reaps = [line for line in normal if line.endswith('+++ exited with 0 +++')]
        self.assertEqual(len(reaps), 2)
        child_reap = next(line for line in reaps if line.split()[0] != root)
        child = child_reap.split()[0]
        # Require a real child input, but not a particular syscall or print
        # form. Withhold only its reap from the unchanged producer output.
        self.assertIn((child, str(probe)), {(read.pid, read.path) for read in reads})
        with self.assertRaisesRegex(AuditError, f'missing reap records for TIDs {child}$'):
            self.parse([line for line in normal if line != child_reap])
        with self.assertRaisesRegex(AuditError, f'record after reap of TID {child}:'):
            self.parse([*normal, child_reap])
        next(self.root.glob('sh.*')).unlink()
        orphan = self.run_fixture('/bin/sh', '-c', '/bin/sleep 2 & :')
        self.assertTrue(self.parse(orphan))
        reaps = [line.split()[0] for line in orphan if '+++ exited with 0 +++' in line]
        self.assertEqual(len(reaps), 2)
        self.assertEqual(reaps[0], orphan[1].split()[0])  # root reaped before child
        self.assertNotEqual(reaps[0], reaps[1])

    def test_threads_and_killed_child_have_real_reap_records(self):
        threads = self.run_fixture(sys.executable, '-I', '-c', '''
from threading import Barrier, Thread
barrier = Barrier(4)
threads = [Thread(target=barrier.wait) for _ in range(3)]
for t in threads: t.start()
barrier.wait()
for t in threads: t.join()
''')
        self.assertTrue(self.parse(threads))
        # The fixture starts three threads. Their reap records, not how
        # strace formatted each pending exit call, certify their closure.
        root = threads[1].split()[0]
        reaped = {line.split()[0] for line in threads if line.endswith('+++ exited with 0 +++')}
        self.assertIn(root, reaped)
        self.assertEqual(len(reaped - {root}), 3)
        killed = self.run_fixture('/bin/sh', '-c', '/bin/sleep 5 & kill -9 "$!"; wait; :')
        self.assertTrue(self.parse(killed))
        self.assertTrue(any('+++ killed by SIGKILL +++' in line for line in killed))
        self.assertTrue(any('--- SIGCHLD ' in line for line in killed))

    def test_children_killed_through_a_pidfd_are_never_inconclusive(self):
        # A child dies at the entry of a call in about one of 100 kills. The
        # wait before a kill moves it over the child's loop.
        lines = self.run_fixture(sys.executable, '-I', '-c', '''
import os, signal, time
for i in range(200):
    r, w = os.pipe()
    pid = os.fork()
    if pid == 0:
        os.write(w, b"x")
        while True: os.access("/probe", 0)
    os.read(r, 1); os.close(r); os.close(w)
    fd = os.pidfd_open(pid)
    time.sleep(0.0002 + 0.000037 * (i % 50))
    signal.pidfd_send_signal(fd, signal.SIGKILL)
    os.waitid(os.P_PIDFD, fd, os.WEXITED); os.close(fd)
''', timeout=60)
        self.assertTrue(self.parse(lines))
        sent = sum('pidfd_send_signal(' in line and '<pid:' in line for line in lines)
        self.assertEqual(sent, 200)

    def test_real_killed_tracer_has_no_root_reap(self):
        probe = self.root / 'root-input'
        probe.touch()
        # The root probes an input, reports its own PID, then blocks on a
        # private pipe. A normal release and tracer death share that prelude.
        argv = [self.wrapper, '/bin/sh', '-c', 'test -r "$1" || exit 1; printf "%s\\n" "$$"; read value',
                'sh', str(probe)]
        for kill_tracer in (False, True):
            with self.subTest(kill_tracer=kill_tracer), subprocess.Popen(
                    argv, cwd=self.root, env=self.env, stdin=subprocess.PIPE, stdout=subprocess.PIPE) as process:
                try:
                    self.assertTrue(select.select([process.stdout], [], [], 10)[0])
                    root = process.stdout.readline().strip().decode('ascii')
                    self.assertRegex(root, r'^[1-9][0-9]*$')
                    if kill_tracer:
                        process.kill()
                        self.assertEqual(process.wait(timeout=5), -signal.SIGKILL)
                    else:
                        process.communicate(input=b'continue\n', timeout=5)
                        self.assertEqual(process.returncode, 0)
                finally:
                    if process.poll() is None:
                        process.kill()
                trace = self.root / f'sh.{process.pid}'
                lines = trace.read_text().splitlines()
                if kill_tracer:
                    with self.assertRaisesRegex(AuditError, f'root TID {root} missing reap record$'):
                        self.parse(lines)
                else:
                    self.assertIn((root, str(probe)), {(read.pid, read.path) for read in self.parse(lines)})
                trace.unlink()


class PolicyTests(unittest.TestCase):
    def policy(self):
        policy = Policy.__new__(Policy)
        policy.root = Path("/checkout")
        policy.target = Path("/checkout/target")
        policy.build = Path("/checkout/intermediates")
        policy.untraced = set()
        policy.consumers = set()
        policy.layer = ()
        policy.cargo = frozenset({"/toolchains/current/bin/cargo", "/proxy/bin/cargo"})
        policy.rustc = frozenset({"/toolchains/current/bin/rustc"})
        policy.inherited = {}
        policy.membership = {}
        policy.closures = {"probe": {"crates/probe", "crates/dep"}}
        policy.manifests = set()
        policy.targets = {"probe": ("probe", "probe", "crates/probe/src/lib.rs")}
        policy.prefixes = defaultdict(set, {"probe": {"library/covered/"}})
        policy.members = {"probe": "crates/probe", "ken-verify": "crates/ken-verify",
                          "ken-cli": "crates/ken-cli"}
        policy.trees, policy.tracked = tracked_inputs(
            b"040000 tree a\tcrates\0"
            b"100644 blob b\tcrates/probe/src/lib.rs\0"
            b"100644 blob c\tcrates/ken-verify/src/scenario/tests/directory_stream.ken\0"
            b"040000 tree d\tcatalog\0"
            b"100644 blob e\tcatalog/known.ken\0"
            b"040000 tree f\texamples\0"
            b"100644 blob g\texamples/real.ken\0"
            b"120000 blob h\texamples/link\0"
        )
        policy.structural_cache = {}
        return policy

    def test_input_filter(self):
        policy = self.policy()
        for path in ("/usr/lib/os", "/checkout/target/debug/a", "/checkout/crates/dep/src/b.rs",
                     "/checkout/Cargo.lock"):
            self.assertIsNone(policy.input(path, "probe"), path)
        self.assertEqual(policy.input("/checkout/library/data", "probe"), "library/data")

    # Promise class: durable invariant. MEASURED: `below` on each pair, against
    # the value written here and against pathlib. CLAIMED: the audit places a
    # path as pathlib does. A `..` is kept as it stands: `absolute` takes it out
    # before the audit asks. THE GAP: these pairs, not every path.
    def test_below_places_a_path_as_pathlib_does(self):
        for path, top, expected in (
            ("/w/ken", "/w/ken", "."),
            ("/w/ken/", "/w/ken", "."),
            ("/w/ken", "/w/ken/", "."),
            ("/w/ken/a/b", "/w/ken", "a/b"),
            ("/w/ken2/a", "/w/ken", None),
            ("/w/ken2", "/w/ken", None),
            ("/w", "/w/ken", None),
            ("/w/ken/../other", "/w/ken", "../other"),
            ("/w/ken/../ken/a", "/w/ken", "../ken/a"),
            ("ken/a", "/w/ken", None),
            ("w/ken/a", "/w/ken", None),
            ("/a/b", "/", "a/b"),
            ("/", "/", "."),
            ("a/b", "/", None),
        ):
            with self.subTest(path=path, top=top):
                self.assertEqual(below(path, Path(top)), expected)
                inside = Path(path).is_relative_to(Path(top))
                self.assertEqual(Path(path).relative_to(Path(top)).as_posix() if inside else None, expected)

        policy = self.policy()
        for path, expected in (("/checkout/../elsewhere/a", None), ("/checkout/../checkout/library/a", "library/a"),
                               ("/checkout2/library/a", None)):
            with self.subTest(path=path):
                [found] = trace_paths([f'1 access("{path}", R_OK) = 0'], "/checkout", require_closed=False)
                self.assertEqual(policy.input(found, "probe"), expected)

    # Promise class: durable invariant. MEASURED: the processor time of one read
    # at two depths, for each kind of read that takes its own way through the
    # audit. CLAIMED: a read costs time in proportion to the length of its path.
    # A ratio of 4 is linear; Path.is_relative_to, which builds every parent,
    # gave 12. THE GAP: the parsing of the trace is not timed.
    @unittest.skipIf(sys.version_info < (3, 12), "before Python 3.12 Path.is_relative_to is linear as well, "
                     "so this row could not fail")
    def test_a_read_costs_no_more_than_its_path_is_long(self):
        policy = self.policy()

        def cost(read, depth):
            path = "/tmp/t" + "/a" * depth
            best = float("inf")
            for _ in range(5):
                started = process_time()
                for _ in range(20):
                    self.assertIsNone(policy.runtime_input("probe", "probe", read(path)))
                best = min(best, process_time() - started)
            return best

        for name, read in (
            ("probe of a link", lambda path: Read("readlink", path, "-1 EINVAL (Invalid argument)")),
            ("file", lambda path: Read("openat", path, "3", frozenset({"O_RDONLY"}), path, fd=3)),
            ("directory", lambda path: Read("openat", path, "3", frozenset({"O_RDONLY", "O_DIRECTORY"}), path, fd=3)),
        ):
            with self.subTest(name):
                short, long = cost(read, 1_000), cost(read, 4_000)
                self.assertLess(long / short, 7, f"{short:.4f}s at 1,000 directories, {long:.4f}s at 4,000")

    def test_unmapped_root_and_uncovered_owner_fail(self):
        policy = self.policy()
        paths = ("/checkout/unlisted/data", "/checkout/agent/x", "/checkout",
                 "/checkout/library/data", "/checkout/library/covered/data")
        with tempfile.TemporaryDirectory() as d:
            path = Path(d) / "probe-123.42"
            path.write_text("".join(f'1 access("{f}", R_OK) = 0\n' for f in paths) + "1 +++ exited with 0 +++\n")
            findings, kept = audit_runtime(policy, self.listing(), d)
            self.assertEqual(set(findings), {("unmapped read root", "probe", "agent/x"),
                                            ("unmapped read root", "probe", "."),
                                            ("uncovered read", "probe", "library/data")})
            self.assertEqual(len(kept), 5)

    def test_workspace_reads_and_nested_cargo_are_tied_to_roster(self):
        policy = self.policy()
        lines = '''
1 execve("/toolchains/current/bin/cargo", ["cargo", "test"], 0x1) = 0
1 execve("/proxy/bin/cargo", ["cargo", "test"], 0x1) = 0
1 execve("/somewhere/else/cargo", ["cargo"], 0x1) = 0
1 openat(AT_FDCWD</checkout>, "crates/ken-verify/src/lib.rs", O_RDONLY) = 4
1 openat(AT_FDCWD</checkout>, "crates/ken-cli/tests/fixtures/main.rs", O_RDONLY) = -1 ENOENT
1 openat(AT_FDCWD</checkout>, "crates/ken-cli/tests/cat_x.rs", O_RDONLY) = -1 ENOENT
1 openat(AT_FDCWD</checkout>, "docs/x", O_RDONLY) = -1 ENOENT (No such file or directory)
'''
        findings, _ = self.structural_fixture(lines, policy=policy)
        self.assertEqual(findings, {
            ("nested cargo outside roster", "probe", path): {("execve", "ok")}
            for path in policy.cargo
        } | {("uncovered read", "probe", "crates/ken-verify/src/lib.rs"): {("openat", "ok")},
             ("uncovered read", "probe", "crates/ken-cli/tests/fixtures/main.rs"): {("openat", "ENOENT")},
             ("uncovered read", "probe", "crates/ken-cli/tests/cat_x.rs"): {("openat", "ENOENT")},
             ("unmapped read root", "probe", "docs/x"): {("openat", "ENOENT")}})
        policy.consumers.add("probe")
        findings, _ = self.structural_fixture(lines, policy=policy)
        self.assertEqual(findings, {
            ("unmapped read root", "probe", "docs/x"): {("openat", "ENOENT")},
            ("uncovered read", "probe", "crates/ken-cli/tests/cat_x.rs"): {("openat", "ENOENT")},
        })

    def test_catalog_root_row_covers_module_probes_but_not_neighboring_paths(self):
        policy = self.policy()
        lines = '''
1 statx(AT_FDCWD</checkout>, "catalog/packages/Module.ken", AT_STATX_SYNC_AS_STAT, STATX_ALL, {}) = -1 ENOENT
1 openat(AT_FDCWD</checkout>, "catalog/packages/Module.ken", O_RDONLY) = -1 ENOENT
1 openat(AT_FDCWD</checkout>, "catalog/README.md", O_RDONLY) = 4
'''
        findings, _ = self.structural_fixture(lines, policy=policy)
        self.assertEqual(findings["uncovered read", "probe", "catalog/packages/Module.ken"],
                         {("statx", "ENOENT"), ("openat", "ENOENT")})
        policy.prefixes["probe"].add("catalog/packages/")
        findings, _ = self.structural_fixture(lines, policy=policy)
        self.assertEqual(findings, {("uncovered read", "probe", "catalog/README.md"): {("openat", "ok")}})

    def test_chdir_identity_without_admitting_root_listing(self):
        policy = self.policy()
        policy.prefixes["probe"].add("catalog/known.ken")
        lines = '''
1 chdir("/checkout") = 0
1 chdir("catalog") = 0
1 chdir("/checkout/catalog") = -1 EACCES (Permission denied)
1 getdents64(5</checkout>, [], 32768) = 0
'''
        findings, log = self.structural_fixture(lines, policy=policy)
        self.assertEqual(findings, {("uncovered listing", "probe", "."): {("getdents64", "ok")},
                                    ("uncovered read", "probe", "catalog"): {("chdir", "EACCES")}})
        self.assertEqual(log, ["CI_READ_AUDIT checkout root identity: probe\tchdir",
                               "CI_READ_AUDIT structural: probe\tchdir\tcatalog"])

    def structural_fixture(self, lines, *, policy=None):
        with tempfile.TemporaryDirectory() as d, redirect_stdout(StringIO()) as log:
            # These policy fixtures exercise chosen syscalls, not the
            # completeness oracle; finish each listed fixture TID.
            tids = dict.fromkeys(re.findall(r"^(\d+) ", lines, re.MULTILINE))
            (Path(d) / "probe-123.42").write_text(
                lines.rstrip() + "\n" + "".join(f"{tid} +++ exited with 0 +++\n" for tid in tids))
            findings, _ = audit_runtime(policy or self.policy(), self.listing(), d)
            return findings, log.getvalue().splitlines()

    def attempted_runtime_case(self, record, *, policy=None):
        with tempfile.TemporaryDirectory() as d, patch('ci_read_audit.Policy', return_value=policy or self.policy()):
            root = Path(d)
            traces = root / 'traces'
            traces.mkdir()
            (traces / 'probe-123.42').write_text(record + '\n1 +++ killed by SIGKILL +++\n')
            (root / 'metadata.json').write_text('{}')
            (root / 'listing.json').write_text(json.dumps(self.listing()))
            stdout = StringIO()
            with (root / 'stderr').open('w+') as err, redirect_stdout(stdout):
                rc = main([str(root / 'metadata.json'), 'runtime', str(root / 'listing.json'), str(traces)],
                          diagnostic_fd=err.fileno())
                err.seek(0)
                return rc, stdout.getvalue(), err.read()

    def test_sort_uniq_null_statx_is_tolerated_and_counted(self):
        # Reduced from SORT-UNIQ shard 3, run 49080734821. Its worker's
        # last syscall displayed zero flags before its own SIGKILL reap.
        record = '1 statx(0</dev/null>, NULL, AT_STATX_SYNC_AS_STAT, STATX_ALL <unfinished ...>) = ?'
        start = '1 execve("/tmp/probe", ["probe"], 0x1) = 0\n'
        rc, stdout, stderr = self.attempted_runtime_case(start + record)
        self.assertEqual((rc, stderr), (0, ''))
        self.assertEqual(stdout.count('CI_READ_AUDIT tolerated NULL statx: probe\t1\n'), 1)
        self.assertIn('CI_READ_AUDIT runtime: 1 NULL statx records tolerated\n', stdout)

    def test_null_statx_needs_decoded_zero_flags_and_trace_closure(self):
        for flags in ('AT_EMPTY_PATH', 'AT_STATX_SYNC_AS_STAT|AT_EMPTY_PATH', '0x1000', '???', None):
            with self.subTest(flags=flags):
                args = '4</checkout/library/forbidden>, NULL'
                if flags is not None:
                    args += f', {flags}, STATX_ALL'
                rc, stdout, stderr = self.attempted_runtime_case(f'1 statx({args} <unfinished ...>')
                self.assertEqual(rc, 2, stderr)
                self.assertIn('undecodable file argument: NULL', stderr)
                self.assertNotIn('tolerated', stdout)
        tolerated = []
        with self.assertRaisesRegex(AuditError, 'missing reap record'):
            list(trace_events(['1 statx(0</dev/null>, NULL, 0, STATX_ALL <unfinished ...>) = ?'],
                              '/checkout', tolerated_null_statx=tolerated.append))
        self.assertEqual(tolerated, [])

    def test_completed_null_statx_checks_empty_path_and_counts_only_proven_no_path(self):
        prefix = '1 statx(4</checkout/library/forbidden>, NULL, '
        fields = ', STATX_ALL, {stx_mode=S_IFREG})'
        rc, stdout, stderr = self.attempted_runtime_case(prefix + 'AT_EMPTY_PATH' + fields + ' = 0')
        self.assertEqual(rc, 1, stderr)
        self.assertIn('uncovered read: probe\tlibrary/forbidden\tstatx=ok', stderr)
        self.assertNotIn('tolerated', stdout)
        start = '1 execve("/tmp/probe", ["probe"], 0x1) = 0\n'
        rc, stdout, stderr = self.attempted_runtime_case(start + prefix + '0' + fields + ' = -1 EFAULT')
        self.assertEqual((rc, stderr), (0, ''))
        self.assertIn('CI_READ_AUDIT runtime: 1 NULL statx records tolerated\n', stdout)
        rc, stdout, stderr = self.attempted_runtime_case(start + prefix + '0' + fields + ' = 0')
        self.assertEqual(rc, 2, stderr)
        self.assertIn('undecodable file argument: NULL', stderr)
        self.assertNotIn('tolerated', stdout)

    def test_completed_null_utimensat_checks_its_fd_and_stays_narrow(self):
        # Reduced from #6041 shard 6: ken-verify accessed_spill_positive
        # touched an open spill file through futimens.
        start = '1 execve("/tmp/probe", ["probe"], 0x1) = 0\n'
        for times in ('NULL', '[UTIME_NOW, UTIME_NOW]'):
            with self.subTest(times=times):
                record = f'1 utimensat(3</dev/shm/ken-wide-1/accessed_spill_positive/version>, NULL, {times}, 0) = 0'
                rc, stdout, stderr = self.attempted_runtime_case(start + record)
                self.assertEqual((rc, stderr), (0, ''))
        # The fd is the operand, so an out-of-set file stays visible.
        rc, stdout, stderr = self.attempted_runtime_case(
            start + '1 utimensat(4</checkout/library/forbidden>, NULL, NULL, 0) = 0')
        self.assertEqual(rc, 1, stderr)
        self.assertIn('uncovered read: probe\tlibrary/forbidden\tutimensat=ok', stderr)
        for record, detail in (
                ('1 utimensat(3</dev/shm/x/version>, NULL, NULL, 0 <unfinished ...>',
                 'undecodable file argument: NULL'),
                ('1 utimensat(AT_FDCWD</checkout>, NULL, NULL, 0) = -1 EFAULT (Bad address)',
                 'undecodable file argument: NULL'),
                ('1 utimensat(3, NULL, NULL, 0) = 0', 'undecoded dirfd')):
            with self.subTest(record=record):
                rc, stdout, stderr = self.attempted_runtime_case(record)
                self.assertEqual(rc, 2, stderr)
                self.assertIn(detail, stderr)

    def test_out_of_set_operand_is_checked_despite_another_operand_being_undecodable(self):
        # The unresolved operand stays fatal. Assert the *policy finding* on
        # the other one too, so a parser-only rejection can't pass this pin.
        for ending, kind in ((' <unfinished ...>', 'attempted'), (') = -1 EFAULT', 'EFAULT')):
            for unknown in ('NULL', '0x1234'):
                for args in (f'{unknown}, "library/forbidden"', f'"library/forbidden", {unknown}'):
                    with self.subTest(ending=ending, args=args), tempfile.TemporaryDirectory() as d:
                        trace = Path(d) / 'probe-123.42'
                        trace.write_text('1 execve("/tmp/probe", ["probe"], 0x1) = 0\n'
                                         f'1 link({args}{ending}\n1 +++ killed by SIGKILL +++\n')
                        findings = RuntimeFindings()
                        with self.assertRaisesRegex(AuditError, f'undecodable file argument: {unknown}'):
                            audit_trace(self.policy(), 'probe', 'probe', trace, '/checkout', findings, set())
                        key = ('uncovered read', 'probe', 'library/forbidden')
                        self.assertEqual(dict(findings), {key: {('link', kind)}})
                        self.assertIn(('link', kind, '1', '/tmp/probe', (), None),
                                      findings.provenance[key])

    def test_attempted_readlink_of_tracked_root_is_structural(self):
        rc, stdout, stderr = self.attempted_runtime_case('1 readlink("/checkout" <unfinished ...>')
        self.assertEqual(rc, 0, stderr)
        self.assertIn('CI_READ_AUDIT structural: probe\treadlink\t.\n', stdout)

    def test_attempted_readlink_of_tracked_ancestor_is_structural(self):
        rc, stdout, stderr = self.attempted_runtime_case('1 readlink("/checkout/crates" <unfinished ...>')
        self.assertEqual(rc, 0, stderr)
        self.assertIn('CI_READ_AUDIT structural: probe\treadlink\tcrates\n', stdout)

    def test_attempted_root_fstat_uses_only_argument_fd_identity(self):
        rc, stdout, stderr = self.attempted_runtime_case('1 fstat(4</checkout>, 0x1 <unfinished ...>')
        self.assertEqual(rc, 0, stderr)
        self.assertIn('CI_READ_AUDIT checkout root identity: probe\tfstat\n', stdout)

    def test_attempted_inputs_without_result_dependencies_still_need_coverage(self):
        policy = self.policy()
        policy.membership['probe'] = {'catalog'}
        known_missing = '1 stat("/checkout/catalog/missing", 0x1) = -1 ENOENT (No such file or directory)'
        self.assertEqual(self.attempted_runtime_case(known_missing, policy=policy)[0], 0)
        for record, syscall, path in (
            ('1 chdir("/checkout" <unfinished ...>', 'chdir', '.'),
            ('1 stat("/checkout/catalog/missing" <unfinished ...>', 'stat', 'catalog/missing'),
            ('1 openat(AT_FDCWD</checkout>, ".", O_RDONLY|O_DIRECTORY <unfinished ...>', 'openat', '.'),
        ):
            with self.subTest(record=record):
                rc, _, stderr = self.attempted_runtime_case(record, policy=policy)
                self.assertEqual(rc, 1, stderr)
                self.assertIn(f': probe\t{path}\t{syscall}=attempted\t', stderr)

    def test_structural_probe_requires_tracked_selecting_descendant(self):
        policy = self.policy()
        policy.prefixes["probe"].add("catalog/known.ken")
        findings, log = self.structural_fixture('''
1 readlink("/checkout/crates", 0x123, 4096) = -1 EINVAL (Invalid argument)
1 newfstatat(AT_FDCWD</checkout>, "catalog", {st_mode=S_IFDIR|0755}, 0) = 0
1 openat(AT_FDCWD</checkout>, "examples/real.ken", O_RDONLY|O_CLOEXEC) = 3
''', policy=policy)
        self.assertEqual(set(findings), {("uncovered read", "probe", "examples/real.ken")})
        self.assertEqual(log, ["CI_READ_AUDIT structural: probe\treadlink\tcrates",
                               "CI_READ_AUDIT structural: probe\tnewfstatat\tcatalog"])

    def test_directory_open_is_not_a_structural_probe(self):
        policy = self.policy()
        policy.prefixes["probe"].add("catalog/known.ken")
        findings, log = self.structural_fixture(
            '1 openat(AT_FDCWD</checkout>, "catalog", O_RDONLY|O_DIRECTORY|O_CLOEXEC) = 3\n',
            policy=policy)
        self.assertEqual(set(findings), {("uncovered read", "probe", "catalog")})
        self.assertEqual(log, [])

    def test_file_and_symlink_are_not_structural_trees(self):
        path = "crates/ken-verify/src/scenario/tests/directory_stream.ken"
        policy = self.policy()
        # Force the other two guards true, isolating the tree-vs-blob arm.
        policy.selecting_descendant = lambda *_: True
        for candidate in (path, "examples/link"):
            findings, log = self.structural_fixture(
                f'1 readlink("/checkout/{candidate}", 0x123, 4096) = -1 EINVAL (Invalid argument)\n',
                policy=policy)
            self.assertEqual(set(findings), {("uncovered read", "probe", candidate)})
            self.assertEqual(log, [])

    def test_tree_without_selecting_descendant_keeps_probe(self):
        findings, log = self.structural_fixture(
            '1 readlink("/checkout/examples", 0x123, 4096) = -1 EINVAL (Invalid argument)\n')
        self.assertEqual(set(findings), {("uncovered read", "probe", "examples")})
        self.assertEqual(log, [])

    def test_missing_tree_probe_is_not_structural_even_if_selected(self):
        policy = self.policy()
        policy.prefixes["probe"].add("examples/real.ken")
        findings, log = self.structural_fixture('''
1 newfstatat(AT_FDCWD</checkout>, "examples", 0x123, 0) = -1 ENOENT (No such file or directory)
1 newfstatat(AT_FDCWD</checkout>, "examples/missing.ken", 0x123, 0) = -1 ENOENT (No such file or directory)
''', policy=policy)
        self.assertEqual(set(findings), {("uncovered read", "probe", "examples"),
                                    ("uncovered read", "probe", "examples/missing.ken")})
        self.assertEqual(log, [])

    def test_test_artifact_accepts_binary_owner_but_normal_library_does_not(self):
        policy = self.policy()
        with tempfile.TemporaryDirectory() as d:
            policy.target = Path(d) / "target"
            policy.build = Path(d) / "separate"
            legacy = policy.target / "debug/deps"
            modern = policy.build / "debug/build/probe/aabb/out"
            legacy.mkdir(parents=True)
            modern.mkdir(parents=True)
            (modern / "probe-123.d").write_text(
                "target/probe-123: crates/probe/src/lib.rs library/covered/data\n")
            (legacy / "probe-lib.d").write_text(
                "target/libprobe.rlib: crates/probe/src/lib.rs library/covered/data\n")
            findings, kept = audit_build(policy, 'debug', [self.listing()])
        self.assertEqual(kept, {("probe", "library/covered/data"), ("@probe", "library/covered/data")})
        self.assertEqual(findings, {("uncovered read", "@probe", "library/covered/data"): {("dep-info", "ok")}})

    def test_root_open_requires_input_fd_identity_and_read_only_flags(self):
        def line(path, flags, result):
            return f'1 openat(AT_FDCWD</checkout/crates/probe>, "{path}", {flags}) = {result}'

        ordinary = 'O_RDONLY|O_CLOEXEC'
        good = next(trace_events([line('../..', ordinary, '3</checkout>')], '/checkout', require_closed=False))
        self.assertTrue(root_fd_probe(good, '/checkout'))
        for row in (
            line('/checkout-sibling', ordinary, '3</checkout>'),
            line('/checkout/..', ordinary, '3</>'),
            line('/checkout/../', ordinary, '3</>'),
            line('/checkout', ordinary, '3</elsewhere>'),
            line('/checkout', ordinary, '-1 EACCES (Permission denied)'),
            line('/checkout', 'O_WRONLY', '3</checkout>'),
            line('/checkout', 'O_RDONLY|O_CREAT', '3</checkout>'),
            line('/checkout', 'O_RDONLY|O_LARGEFILE', '3</checkout>'),
        ):
            with self.subTest(row=row):
                read = next(trace_events([row], '/checkout', root='/checkout', require_closed=False))
                self.assertFalse(root_fd_probe(read, '/checkout'))

    def test_root_fd_metadata_is_not_a_directory_listing(self):
        findings, log = self.structural_fixture('''
1 execve("/checkout/target/debug/probe-123", ["probe-123"], 0x123) = 0
1 fstat(3</checkout>, {st_mode=S_IFDIR|0755}) = 0
1 statx(3</checkout>, "", AT_EMPTY_PATH, STATX_ALL, {stx_mode=S_IFDIR|0755}) = 0
1 newfstatat(3</checkout>, "", {st_mode=S_IFDIR|0755}, AT_EMPTY_PATH) = 0
1 getdents64(3</checkout>, /* 2 entries */, 32768) = 48
''')
        self.assertEqual(len(log), 3)
        self.assertEqual(set(findings), {('uncovered listing', 'probe', '.')})

    def test_path_based_root_identifies_inherited_thread_and_cargo_images(self):
        policy = self.policy()
        policy.consumers.add('probe')
        root_stat = 'statx(AT_FDCWD</checkout>, ".", AT_STATX_SYNC_AS_STAT, STATX_ALL, {stx_mode=S_IFDIR}) = 0'
        seq = f'''1 execve("/checkout/target/debug/probe-123", [], 0x1) = 0
1 clone3({{flags=CLONE_THREAD}} <unfinished ...>
2 {root_stat}
1 <... clone3 resumed>, 88) = 2
1 clone(child_stack=NULL, flags=SIGCHLD) = 3
3 execve("/toolchains/current/bin/cargo", [], 0x1) = 0
3 clone(child_stack=NULL, flags=SIGCHLD) = 4
4 {root_stat}
1 clone(child_stack=NULL, flags=SIGCHLD) = 6
6 execve("/usr/bin/cargo-other", [], 0x1) = 0
6 {root_stat}
'''
        findings, log = self.structural_fixture(seq, policy=policy)
        self.assertEqual(log, ["CI_READ_AUDIT checkout root R: probe\tstatx\t/checkout/target/debug/probe-123",
                               "CI_READ_AUDIT checkout root W: probe\tstatx\t/toolchains/current/bin/cargo"])
        key = ("unmapped read root", "probe", ".")
        self.assertEqual(findings, {key: {("statx", "ok")}})
        self.assertEqual({(row[2], row[3]) for row in findings.provenance[key]},
                         {("6", "/usr/bin/cargo-other")})

    def test_ancestor_open_requires_identity_and_listing_has_separate_ownership(self):
        policy = self.policy()
        policy.prefixes['probe'].add('examples/real.ken')
        opened = '1 openat(AT_FDCWD</checkout>, "examples", O_RDONLY|O_NOFOLLOW|O_DIRECTORY|O_LARGEFILE'
        full = opened + ') = 3</checkout/examples>\n'
        self.assertEqual(self.structural_fixture(full, policy=policy)[0], {})
        inherited = full + '1 fork() = 2\n'
        actual, _ = self.structural_fixture(inherited + '2 getdents64(3</checkout/examples>, [], 32768) = 0\n',
                                           policy=policy)
        self.assertEqual(actual, {('uncovered listing', 'probe', 'examples'): {('getdents64', 'ok')}})
        policy.membership['probe'] = {'examples'}
        self.assertEqual(self.structural_fixture(inherited + '2 getdents64(3</checkout/examples>, [], 32768) = 0\n',
                                                 policy=policy)[0], {})
        missing = inherited + '2 openat(3</checkout/examples>, "other", O_RDONLY) = 5</checkout/examples/other>\n'
        self.assertEqual(self.structural_fixture(missing, policy=policy)[0],
                         {('uncovered read', 'probe', 'examples/other'): {('openat', 'ok')}})
        actual, _ = self.structural_fixture(opened + ' <unfinished ...>\n1 <... openat resumed>) = ?\n',
                                           policy=policy)
        self.assertIn(('openat', 'attempted'), actual[('uncovered read', 'probe', 'examples')])

    def test_negative_probe_requires_deepest_tracked_membership_or_content(self):
        policy = self.policy()
        with tempfile.TemporaryDirectory() as d:
            policy.root = Path(d)
            directory = 'examples/demo'
            missing = directory + '/catalog/packages'
            (policy.root / directory).mkdir(parents=True)
            policy.trees.add(directory)
            def check(result='-1 ENOENT', call='newfstatat'):
                args = (f'AT_FDCWD, "{missing}", 0x1, 0' if call == 'newfstatat' else
                        f'AT_FDCWD, "{missing}", O_RDONLY')
                return self.structural_fixture(f'1 {call}({args}) = {result}\n'.replace('AT_FDCWD,',
                                               f'AT_FDCWD<{d}>,'), policy=policy)[0]
            for row in (set(), {'examples'}):
                policy.membership['probe'] = row
                self.assertEqual(set(check()), {('uncovered read', 'probe', missing)})
            policy.membership['probe'] = {directory}
            self.assertEqual(check(), {})
            self.assertEqual(check('-1 ENOTDIR'), {})
            self.assertEqual(set(check('-1 ENOENT', 'openat')), {('uncovered read', 'probe', missing)})
            (policy.root / directory / 'catalog').mkdir()
            self.assertEqual(set(check()), {('uncovered read', 'probe', missing)})
            policy.prefixes['probe'].add(missing)
            self.assertEqual(check(), {})

    # Flags as strace prints them for ken-host's root and component opens.
    HOLD_ROOT = 'O_RDONLY|O_LARGEFILE|O_CLOEXEC|O_PATH|O_DIRECTORY'
    HOLD_COMPONENT = 'O_RDONLY|O_LARGEFILE|O_NOFOLLOW|O_CLOEXEC|O_PATH|O_DIRECTORY'

    def test_held_root_is_identity_and_not_a_listing(self):
        def found(lines):
            return self.structural_fixture(lines)[0]
        def held(flags, descriptor='</checkout>'):
            return f'1 openat(AT_FDCWD</checkout>, "/checkout", {flags}) = 3{descriptor}\n'
        self.assertEqual(found(held(self.HOLD_ROOT)), {})
        self.assertEqual(found(held(self.HOLD_ROOT) + '1 getdents64(3</checkout>, [], 32768) = 0\n'),
                         {('uncovered listing', 'probe', '.'): {('getdents64', 'ok')}})
        refused = {('unmapped read root', 'probe', '.'): {('openat', 'ok')}}
        for line in (held(self.HOLD_ROOT + '|O_CREAT'), held(self.HOLD_ROOT, '</elsewhere>'),
                     held('O_RDONLY|O_LARGEFILE|O_CLOEXEC|O_PATH')):
            with self.subTest(line=line):
                self.assertEqual(found(line), refused)

    def test_held_ancestor_requires_identity_and_a_registered_descendant(self):
        policy = self.policy()
        policy.prefixes['probe'].add('examples/real.ken')
        def found(lines):
            return self.structural_fixture(lines, policy=policy)[0]
        def held(flags, descriptor='</checkout/examples>'):
            return f'1 openat(3</checkout>, "examples", {flags}) = 4{descriptor}\n'
        good = held(self.HOLD_COMPONENT)
        self.assertEqual(found(good), {})
        self.assertEqual(found(good + '1 getdents64(4</checkout/examples>, [], 32768) = 0\n'),
                         {('uncovered listing', 'probe', 'examples'): {('getdents64', 'ok')}})
        self.assertEqual(
            found(good + '1 openat(4</checkout/examples>, "other", O_RDONLY) = 5</checkout/examples/other>\n'),
            {('uncovered read', 'probe', 'examples/other'): {('openat', 'ok')}})
        refused = {('uncovered read', 'probe', 'examples'): {('openat', 'ok')}}
        for line in (held(self.HOLD_COMPONENT + '|O_CREAT'), held(self.HOLD_COMPONENT, '</elsewhere>')):
            with self.subTest(line=line):
                self.assertEqual(found(line), refused)
        policy.prefixes['probe'].discard('examples/real.ken')
        self.assertEqual(found(good), refused)

    # Flags as strace prints them for the hold that ken-host's link walk takes
    # on each component, before it knows whether the component is a link.
    HOLD_ENTRY = 'O_RDONLY|O_LARGEFILE|O_NOFOLLOW|O_CLOEXEC|O_PATH'
    NOT_A_LINK = '-1 ENOENT (No such file or directory)'

    def link_walk(self, declared, *components):
        """Findings of a walk that holds each component and asks if it is a link."""
        policy = self.policy()
        policy.trees |= {'conformance', 'conformance/fs', 'conformance/fs/fixtures', 'conformance/other'}
        policy.tracked = sorted([*policy.tracked, 'conformance/fs/fixtures/three-lines.txt', 'conformance/other/a'])
        policy.prefixes['probe'].add(declared)
        lines, at = [f'1 openat(AT_FDCWD</checkout>, "/checkout", {self.HOLD_ROOT}) = 3</checkout>'], '/checkout'
        for fd, name in enumerate(components, 3):
            parent, at = at, f'{at}/{name}'
            lines += [f'1 openat({fd}<{parent}>, "{name}", {self.HOLD_ENTRY}) = {fd + 1}<{at}>',
                      f'1 readlinkat({fd + 1}<{at}>, "", 0x7ffe375452f0, 4096) = {self.NOT_A_LINK}']
        return policy, lines

    WALKED = {('openat', 'ok'), ('readlinkat', 'ENOENT')}

    def test_link_walk_to_a_declared_input_is_structural(self):
        # Run 51683853846, shard 4: fs_read_file_lines_flip_e2e and rosetta
        # read this fixture, which both declare. The records are the walk's own
        # two calls under the audit's strace; flags and results are the log's.
        fixture = 'conformance/fs/fixtures/three-lines.txt'
        policy, lines = self.link_walk(fixture, *fixture.split('/'))
        self.assertEqual(self.structural_fixture('\n'.join(lines), policy=policy)[0], {})

    def test_link_walk_through_the_root_is_identity_and_not_a_listing(self):
        # Run 52956437904, shards 6, 9 and 11: a test's own folder lies below
        # the checkout, and the tool walks a whole path to it. Flags and results
        # are the log's.
        def walk(flags=self.HOLD_ENTRY, descriptor='</checkout>'):
            return f'1 openat(3</>, "checkout", {flags}) = 4{descriptor}\n'
        def found(lines):
            return self.structural_fixture(lines)[0]
        asked = f'1 readlinkat(4</checkout>, "", 0x7ffe375452f0, 4096) = {self.NOT_A_LINK}\n'
        self.assertEqual(found(walk() + asked), {})
        self.assertEqual(found(walk() + asked + '1 getdents64(4</checkout>, [], 32768) = 0\n'),
                         {('uncovered listing', 'probe', '.'): {('getdents64', 'ok')}})
        self.assertEqual(
            found(walk() + '1 openat(4</checkout>, "examples/other", O_RDONLY) = 5</checkout/examples/other>\n'),
            {('uncovered read', 'probe', 'examples/other'): {('openat', 'ok')}})
        refused = {('unmapped read root', 'probe', '.'): {('openat', 'ok')}}
        for line in (walk(self.HOLD_ENTRY + '|O_CREAT'), walk(descriptor='</elsewhere>'),
                     # Without O_PATH the descriptor could read and list.
                     walk('O_RDONLY|O_LARGEFILE|O_NOFOLLOW|O_CLOEXEC')):
            with self.subTest(line=line):
                self.assertEqual(found(line), refused)

    def test_link_walk_elsewhere_stays_a_finding(self):
        declared = 'conformance/fs/fixtures/three-lines.txt'
        for label, components, path in (
            ('tracked directory with no declared input below it', ('conformance', 'other'), 'conformance/other'),
            ('tracked file', ('examples', 'real.ken'), 'examples/real.ken'),
            ('untracked path', ('conformance', 'scratch'), 'conformance/scratch'),
        ):
            with self.subTest(label):
                policy, lines = self.link_walk(declared, *components)
                self.assertEqual(self.structural_fixture('\n'.join(lines), policy=policy)[0]
                                 .get(('uncovered read', 'probe', path)), self.WALKED)

    def test_link_walk_admits_no_listing_and_no_other_readlink(self):
        policy, lines = self.link_walk('conformance/fs/fixtures/three-lines.txt', 'conformance')
        held = '4</checkout/conformance>'
        found = lambda *more: self.structural_fixture('\n'.join([*lines, *more]), policy=policy)[0]
        self.assertEqual(found(), {})
        self.assertEqual(found(f'1 getdents64({held}, [], 32768) = 0'),
                         {('uncovered listing', 'probe', 'conformance'): {('getdents64', 'ok')}})
        # A named entry that is absent, even one whose name is a tracked
        # directory above a declared input.
        for name in ('absent', 'fs'):
            with self.subTest(name=name):
                self.assertEqual(found(f'1 readlinkat({held}, "{name}", 0x1, 4096) = {self.NOT_A_LINK}'),
                                 {('uncovered read', 'probe', f'conformance/{name}'): {('readlinkat', 'ENOENT')}})
        for label, record, result in (
            ('no held descriptor', 'AT_FDCWD</checkout/conformance>, ""', 'ENOENT'),
            ('another error', f'{held}, ""', 'EACCES'),
        ):
            with self.subTest(label):
                self.assertEqual(found(f'1 readlinkat({record}, 0x1, 4096) = -1 {result} (x)'),
                                 {('uncovered read', 'probe', 'conformance'): {('readlinkat', result)}})
        for flags in (self.HOLD_ENTRY + '|O_CREAT', self.HOLD_ENTRY + '|O_TRUNC'):
            with self.subTest(flags=flags):
                self.assertEqual(found(f'1 openat(3</checkout>, "conformance", {flags}) = 5</checkout/conformance>'),
                                 {('uncovered read', 'probe', 'conformance'): {('openat', 'ok')}})

    def test_membership_directory_handles_require_rows_flags_and_live_fd(self):
        policy = self.policy()
        policy.membership['probe'] = {'.', 'crates', 'target'}
        directory = '1 openat(AT_FDCWD</checkout>, "crates", O_RDONLY|O_DIRECTORY|O_NONBLOCK) = 7</checkout/crates>\n'
        root = '1 openat(AT_FDCWD</checkout>, ".", O_RDONLY|O_DIRECTORY|O_NONBLOCK) = 6</checkout>\n'
        stat = '1 fstat(7</checkout/crates>, {st_mode=S_IFDIR|0755}) = 0\n'
        empty = '1 statx(7</checkout/crates>, "", AT_EMPTY_PATH, STATX_ALL, {stx_mode=S_IFDIR}) = 0\n'
        header = '# ken-read-trace: %file,%process,fstat,close,close_range,dup2,dup3,io_uring_setup\n'
        start = '1 execve("/checkout/target/debug/probe-123", [], 0x1) = 0\n'
        fixture = lambda text, meta=header: self.structural_fixture(meta + start + text, policy=policy)[0]
        self.assertEqual(fixture(root + directory + stat + empty), {})
        self.assertEqual(fixture(directory + stat, header.replace(',close,', ',')),
                         {('unmapped read root', 'probe', 'crates'): {('fstat', 'ok')}})
        self.assertEqual(fixture(directory + '1 clone(child_stack=NULL, flags=CLONE_FILES) = 2\n'
                                 + stat.replace('1 fstat', '2 fstat')), {})
        self.assertEqual(fixture(directory + '1 clone(child_stack=NULL, flags=SIGCHLD) = 2\n'
                                 + stat.replace('1 fstat', '2 fstat')),
                         {('unmapped read root', 'probe', 'crates'): {('fstat', 'ok')}})
        self.assertEqual(fixture(directory + '1 io_uring_setup(16, {}) = 8\n' + directory + stat),
                         {('unmapped read root', 'probe', 'crates'): {('fstat', 'ok')}})
        for row, block, expected in (('.', root, {('openat', 'ok')}),
                                     ('crates', directory + stat + empty,
                                      {('openat', 'ok'), ('fstat', 'ok')})):
            with self.subTest(row=row):
                policy.membership['probe'].remove(row)
                try:
                    self.assertEqual(fixture(block), {('unmapped read root', 'probe', row): expected})
                finally:
                    policy.membership['probe'].add(row)
        for flags in ('O_RDWR|O_DIRECTORY', 'O_RDONLY|O_DIRECTORY|O_CREAT', 'O_RDONLY|O_NONBLOCK'):
            with self.subTest(flags=flags):
                self.assertEqual(fixture(directory.replace('O_RDONLY|O_DIRECTORY|O_NONBLOCK', flags)),
                                 {('unmapped read root', 'probe', 'crates'): {('openat', 'ok')}})
        for change in ('1 close(7</checkout/crates>) = 0\n',
                       '1 close_range(5, ~0U, CLOSE_RANGE_CLOEXEC) = 0\n',
                       '1 dup3(4</checkout/crates>, 7</checkout/crates>, O_CLOEXEC) = 7</checkout/crates>\n',
                       '1 close(7</checkout/crates>) = 0\n'
                       '1 openat(AT_FDCWD</checkout>, "/tmp/other", O_RDONLY) = 7</tmp/other>\n'):
            self.assertEqual(fixture(directory + change + stat),
                             {('unmapped read root', 'probe', 'crates'): {('fstat', 'ok')}})
        self.assertEqual(fixture(directory + stat.replace('S_IFDIR', 'S_IFREG')),
                         {('unmapped read root', 'probe', 'crates'): {('fstat', 'ok')}})
        untracked = directory.replace('crates', 'target')
        read = next(trace_events([untracked], '/checkout', require_closed=False))
        self.assertFalse(policy.membership_handle('probe', 'probe', read))
        self.assertEqual(fixture(untracked), {})  # ordinary output handling

    def test_pending_fd_invalidation_precedes_shared_table_reads(self):
        policy = self.policy()
        policy.membership['probe'] = {'crates'}
        header = '# ken-read-trace: %file,%process,fstat,close,close_range,dup2,dup3,io_uring_setup\n'
        start = '1 execve("/checkout/target/debug/probe-123", [], 0x1) = 0\n'
        opened = '1 openat(AT_FDCWD</checkout>, "crates", O_RDONLY|O_DIRECTORY) = 7</checkout/crates>\n'
        clone = '1 clone(child_stack=NULL, flags=CLONE_FILES) = 2\n'
        sibling_open = opened.replace('1 openat', '2 openat')
        sibling_stat = '2 fstat(7</checkout/crates>, {st_mode=S_IFDIR|0755}) = 0\n'
        prefix = header + start + opened + clone
        missing_proof = {('unmapped read root', 'probe', 'crates'): {('fstat', 'ok')}}

        def check(name, seq, fstat_proofs):
            with self.subTest(case=name):
                self.assertEqual([r.from_directory_open for r in trace_events(seq.splitlines(), '/checkout', require_closed=False)
                                  if r.syscall == 'fstat'], fstat_proofs)
                self.assertEqual(self.structural_fixture(seq, policy=policy)[0],
                                 missing_proof if False in fstat_proofs else {})

        setup = '1 io_uring_setup(16,  <unfinished ...>\n'
        failed = '1 <... io_uring_setup resumed>0x1) = -1 ENOSYS (Function not implemented)\n'
        check('live control', prefix + sibling_stat, [True])
        check('completed success', prefix + '1 io_uring_setup(16, {}) = 8\n' + sibling_stat, [False])
        check('unfinished at EOF', prefix + setup + sibling_stat, [False])
        check('resumed success', prefix + setup + sibling_stat + '1 <... io_uring_setup resumed>{}) = 8\n'
              + sibling_open + sibling_stat, [False, False])
        check('failed setup releases hold but does not restore stale or intervening open',
              prefix + setup + sibling_open + sibling_stat + failed + sibling_stat + sibling_open + sibling_stat,
              [False, False, True])
        # The child appears before the producer has emitted the parent clone result.
        check('pending invalidator queued behind creation', header + start + opened
              + '1 clone(child_stack=NULL, flags=CLONE_FILES <unfinished ...>\n'
              + '2 io_uring_setup(16,  <unfinished ...>\n'
              + '1 <... clone resumed>) = 2\n' + sibling_stat.replace('2 fstat', '1 fstat'), [False])
        for syscall in ('close(7</checkout/crates>', 'close_range(7, ~0U, CLOSE_RANGE_CLOEXEC',
                        'dup2(4, 7', 'dup3(4, 7, O_CLOEXEC'):
            check(syscall, prefix + '1 ' + syscall + ' <unfinished ...>\n' + sibling_stat
                  + sibling_open + sibling_stat, [False, False])
        check('unrelated fd stays live', prefix + sibling_open.replace('= 7<', '= 6<')
              + '1 close(7</checkout/crates> <unfinished ...>\n' + sibling_stat.replace('7<', '6<'), [True])

    def test_module_key_keeps_alternate_paths_but_not_listing_or_neighbor(self):
        policy = self.policy()
        policy.prefixes['probe'].add('catalog/packages/Acme/S.ken.md')
        rows = ''.join(f'1 stat("/checkout/catalog/packages/Acme/{name}", 0x1) = -1 ENOENT\n'
                       for name in ('S', 'S.ken', 'S/x.ken.md', 'Sibling.ken'))
        rows += '1 getdents64(3</checkout/catalog/packages/Acme/S>, [], 32768) = 0\n'
        findings, _ = self.structural_fixture(rows, policy=policy)
        self.assertEqual(findings, {('uncovered read', 'probe', 'catalog/packages/Acme/Sibling.ken'): {('stat', 'ENOENT')},
                                    ('uncovered listing', 'probe', 'catalog/packages/Acme/S'): {('getdents64', 'ok')}})

    def test_a_path_refused_whole_is_no_read_and_hides_no_sibling(self):
        cut, name = '"/' + 'n/' * 2047 + 'n"...', 'n' * 300
        refused = '-1 ENAMETOOLONG (File name too long)'
        rows = [
            (f'execve({cut}, ["own"], 0x1)', refused, []),
            (f'openat(AT_FDCWD</checkout>, {cut}, O_RDONLY)', refused, []),
            # One name is too long: that its directory is there was read.
            (f'openat(AT_FDCWD</checkout>, "catalog/{name}", O_RDONLY)', refused, [f'/checkout/catalog/{name}']),
            (f'link("/checkout/catalog/a", {cut})', refused, ['/checkout/catalog/a']),
            (f'link({cut}, "/checkout/catalog/a")', refused, ['/checkout/catalog/a']),
        ]
        for call, result, expected in rows:
            with self.subTest(call=call[:40]):
                reads = list(trace_events([f'1 {call} = {result}\n'], '/checkout', require_closed=False))
                self.assertEqual([read.path for read in reads], expected)
        # No other answer goes with a cut path.
        for result in ('-1 ENOENT (No such file or directory)', '3</checkout/x>'):
            with self.subTest(result=result), self.assertRaisesRegex(AuditError, 'undecodable file argument'):
                list(trace_events([f'1 openat(AT_FDCWD</checkout>, {cut}, O_RDONLY) = {result}\n'],
                                  '/checkout', require_closed=False))

    def test_a_long_line_is_shortened_and_says_by_how_much(self):
        limit = 200
        for text in ('n' * 500, 'é' * 300, 'x' + '€' * 200, 'n' * (limit + 1)):
            payload = text.encode()
            with self.subTest(text=text[:2]):
                line = shortened(payload, limit)
                self.assertLessEqual(len(line), limit)
                match = re.fullmatch(r'(.*) \[\.\.\. (\d+) octets left out \.\.\.\] (.*)', line.decode())
                head, left_out, tail = match.groups()
                self.assertTrue(text.startswith(head) and text.endswith(tail))
                self.assertEqual(len(head.encode()) + int(left_out) + len(tail.encode()), len(payload))
        self.assertEqual(shortened(b'n' * limit, limit), b'n' * limit)

    def test_a_finding_with_a_long_path_stays_a_finding(self):
        path = 'catalog/' + 'n/' * 4000 + 'end'
        findings = RuntimeFindings()
        findings.record(('uncovered read', 'probe', path), Read('openat', '/checkout/' + path, '-1 ENOENT'))
        rd, wr = os.pipe()
        try:
            emit_findings(wr, findings)
            line = os.read(rd, 65536).decode()
        finally:
            os.close(rd)
            os.close(wr)
        self.assertTrue(line.startswith('CI_READ_AUDIT uncovered read: probe\tcatalog/n/'))
        self.assertIn('/end\topenat=ENOENT\t', line)

    def test_two_writers_keep_each_parsed_finding_intact(self):
        rd, wr = os.pipe()
        rendezvous = Barrier(2, timeout=5)
        real_write = os.write

        def interleave(fd, payload):
            written = real_write(fd, payload)
            rendezvous.wait()
            return written

        def writer(index):
            findings = RuntimeFindings()
            for result in ('0', '-1 ENOENT'):
                findings.record(('uncovered read', f'probe-{index}', f'catalog/input-{index}'),
                                Read('statx', f'/checkout/catalog/input-{index}', result, pid=str(index),
                                     image=f'/checkout/target/probe-{index}', fd_path='/checkout'))
            emit_findings(wr, findings)

        try:
            with ThreadPoolExecutor(max_workers=2) as workers, patch('ci_read_audit.os.write', interleave):
                list(workers.map(writer, (1, 2)))
            os.close(wr)
            wr = None
            with os.fdopen(rd) as stream:
                rd = None
                parsed = [line.rstrip('\n').split('\t') for line in stream]
            self.assertEqual(len(parsed), 4)
            self.assertEqual({(reason, path, op, json.loads(detail)['pid']) for reason, path, op, detail in parsed},
                             {(f'CI_READ_AUDIT uncovered read: probe-{i}', f'catalog/input-{i}', f'statx={result}', str(i))
                              for i in (1, 2) for result in ('ok', 'ENOENT')})
        finally:
            for fd in (rd, wr):
                if fd is not None:
                    os.close(fd)

    RESTARTS = ('ERESTARTSYS (To be restarted if SA_RESTART is set)',
                'ERESTARTNOINTR (To be restarted)',
                'ERESTARTNOHAND (To be restarted if no handler)',
                'ERESTART_RESTARTBLOCK (Interrupted by signal)')

    def test_a_call_that_a_signal_ends_is_an_error_and_the_restarted_one_reads(self):
        # Reduced from UNION-75 shard 10: a signal comes while the open of a pipe waits.
        # The descriptor of the open after it is live; none is recorded for the first.
        for restart in self.RESTARTS:
            for ended in (f'1 openat(3</tmp/x>, "p", O_RDONLY|O_NOFOLLOW) = ? {restart}\n',
                          '1 openat(3</tmp/x>, "p", O_RDONLY|O_NOFOLLOW <unfinished ...>\n'
                          f'1 <... openat resumed>) = ? {restart}\n'):
                trace = (ended + '1 --- SIGTERM {si_signo=SIGTERM, si_code=SI_USER, si_pid=2, si_uid=0} ---\n'
                         '1 openat(3</tmp/x>, "p", O_RDONLY|O_NOFOLLOW) = 4</tmp/x/p>\n'
                         '1 +++ exited with 0 +++\n')
                with self.subTest(trace=ended):
                    reads = list(trace_events(trace.splitlines(), '/checkout'))
                    self.assertEqual([(r.path, result_class(r.result), r.fd) for r in reads],
                                     [('/tmp/x/p', restart.split()[0], None), ('/tmp/x/p', 'ok', 4)])

    def test_a_call_that_a_signal_ends_still_names_what_it_asked_for(self):
        for restart in self.RESTARTS:
            name = restart.split()[0]
            trace = (f'1 openat(AT_FDCWD</checkout>, "catalog/uncovered", O_RDONLY) = ? {restart}\n'
                     f'1 openat(AT_FDCWD</checkout>, "library/covered/x", O_RDONLY) = ? {restart}')
            with self.subTest(result=restart):
                self.assertEqual(self.structural_fixture(trace)[0],
                                 {('uncovered read', 'probe', 'catalog/uncovered'): {('openat', name)}})

    def test_a_process_creation_that_a_signal_ends_has_no_child(self):
        trace = ('1 clone(child_stack=NULL, flags=SIGCHLD) = ? ERESTARTNOINTR (To be restarted)\n'
                 '1 clone(child_stack=NULL, flags=SIGCHLD) = 2\n'
                 '2 +++ exited with 0 +++\n1 +++ exited with 0 +++\n')
        self.assertEqual(list(trace_events(trace.splitlines(), '/checkout')), [])
        with self.assertRaisesRegex(AuditError, 'missing reap records for TIDs 2'):
            list(trace_events(trace.replace('2 +++ exited with 0 +++\n', '').splitlines(), '/checkout'))

    def test_no_other_result_without_a_value_is_an_error_of_the_call(self):
        for result in ('? EWHATEVER (Not a restart)', '? ERESTART', '? ERESTARTSYSTEM (no)', '? 3', '? <other>'):
            trace = f'1 openat(3</tmp/x>, "p", O_RDONLY) = {result}\n1 +++ exited with 0 +++\n'
            with self.subTest(result=result), self.assertRaisesRegex(AuditError, 'unrecognized file result'):
                list(trace_events(trace.splitlines(), '/checkout'))

    def test_reaped_getdents_attempt_is_membership_not_content(self):
        policy = self.policy()
        for ending in (') = ?', ' <detached ...>', ' <unfinished ...>'):
            trace = '1 getdents64(4</checkout/catalog>, 0x1, 8192' + ending
            with self.subTest(ending=ending):
                self.assertEqual(self.structural_fixture(trace, policy=policy)[0],
                                 {('uncovered listing', 'probe', 'catalog'): {('getdents64', 'attempted')}})
                policy.membership['probe'] = {'catalog'}
                self.assertEqual(self.structural_fixture(trace, policy=policy)[0], {})
                policy.membership.pop('probe')

    def test_getdents_requires_a_directory_prefix(self):
        policy = self.policy()
        policy.prefixes['probe'].add('catalog')
        listing = '1 getdents64(3</checkout/catalog>, /* 2 entries */, 32768) = 48\n'
        findings, _ = self.structural_fixture(listing, policy=policy)
        self.assertEqual(set(findings), {('uncovered listing', 'probe', 'catalog')})
        policy.prefixes['probe'].add('catalog/')
        self.assertEqual(self.structural_fixture(listing, policy=policy)[0], {})

    def test_trace_contract_for_untraced_binary_and_traced_sibling(self):
        policy = self.policy()
        candidate = 'probe::untraced'
        policy.untraced = {candidate}
        policy.targets[candidate] = ('probe', 'untraced', 'crates/probe/tests/untraced.rs')
        source = self.listing()
        suite = dict(source['rust-suites']['probe'], **{
            'binary-id': candidate, 'binary-path': '/checkout/target/debug/untraced-234'})
        source['rust-suites'][candidate] = suite
        with tempfile.TemporaryDirectory() as d:
            trace = Path(d) / 'probe-123.42'
            trace.write_text('1 access("/checkout/Cargo.lock", R_OK) = 0\n1 +++ exited with 0 +++\n')
            self.assertEqual(audit_runtime(policy, source, d, scope=source), ({}, set()))
            extra = Path(d) / 'untraced-234.43'
            extra.write_bytes(trace.read_bytes())
            with self.assertRaisesRegex(AuditError, 'unexpected trace for untraced binary'):
                audit_runtime(policy, source, d, scope=source)
            extra.unlink()
            trace.unlink()
            with self.assertRaisesRegex(AuditError, 'missing trace for executed binaries: probe$'):
                audit_runtime(policy, source, d, scope=source)
            with self.assertRaisesRegex(AuditError, 'missing or ambiguous untraced binary'):
                audit_runtime(policy, source, d, scope=self.listing())

    def test_runtime_parser_error_retains_bounded_raw_trace(self):
        with tempfile.TemporaryDirectory() as d, patch('ci_read_audit.Policy', return_value=self.policy()):
            root = Path(d)
            traces = root / 'traces'
            traces.mkdir()
            (root / 'metadata.json').write_text('{}')
            (root / 'listing.json').write_text(json.dumps(self.listing()))
            report = root / 'report.tsv'
            evidence = root / 'report.tsv.error-trace'
            trace = traces / 'probe-123.42'
            head, tail = b'1 +++ malformed +++\n', b'2 +++ exited with 0 +++\n'
            for filler in (b'', b'\n' * ERROR_TRACE_BYTES):
                payload = head + filler + tail
                trace.write_bytes(payload)
                with (root / 'stderr').open('w+') as err:
                    self.assertEqual(main(['--report', str(report), str(root / 'metadata.json'), 'runtime',
                                           str(root / 'listing.json'), str(traces)], diagnostic_fd=err.fileno()), 2)
                    err.seek(0)
                    diagnostic = err.read()
                self.assertIn('CI_READ_AUDIT error: probe: probe-123.42: unrecognized strace record:', diagnostic)
                self.assertIn(f'CI_READ_AUDIT raw trace: {trace.name} -> {evidence.name}', diagnostic)
                self.assertFalse(report.exists())
                raw = evidence.read_bytes()
                self.assertEqual(len(raw), min(len(payload), ERROR_TRACE_BYTES))
                if filler:
                    self.assertTrue(raw.startswith(head))
                    self.assertTrue(raw.endswith(tail))
                    self.assertIn(f'truncated raw trace (original {len(payload)} bytes)'.encode(), raw)
                else:
                    self.assertEqual(raw, payload)

    def test_opaque_record_error_prints_its_source_group_and_records(self):
        exec_1, opaque = '1 execve("/tmp/probe", ["probe"], 0x1) = 0', '1 ???( <unfinished ...>'
        probe, reap = '1 access("/tmp/probe", F_OK) = 0', '1 +++ killed by SIGKILL +++'
        for records, source, group in (
            ([exec_1, opaque, reap], 'nothing discharged the record by the end of the trace', '1'),
            ([probe, opaque, reap], 'thread group unknown', 'unknown'),
        ):
            # Blank lines carry no record. With them the trace outgrows the
            # kept copy, which then holds its two ends and not the record.
            for filler in ('', '\n' * ERROR_TRACE_BYTES):
                with (self.subTest(source=source, long=bool(filler)), tempfile.TemporaryDirectory() as d,
                      patch('ci_read_audit.Policy', return_value=self.policy())):
                    root = Path(d)
                    (root / 'traces').mkdir()
                    (root / 'metadata.json').write_text('{}')
                    (root / 'listing.json').write_text(json.dumps(self.listing()))
                    (root / 'traces/probe-123.42').write_text(
                        f'{records[0]}\n{filler}{records[1]}\n{filler}{records[2]}\n')
                    with (root / 'stderr').open('w+') as err, redirect_stdout(StringIO()) as log:
                        self.assertEqual(main(['--report', str(root / 'report.tsv'), str(root / 'metadata.json'),
                                               'runtime', str(root / 'listing.json'), str(root / 'traces')],
                                              diagnostic_fd=err.fileno()), 2)
                        err.seek(0)
                        self.assertIn('audit inconclusive (opaque record) without known group exit', err.read())
                    printed = [line.removeprefix('CI_READ_AUDIT opaque probe: ')
                               for line in log.getvalue().splitlines() if line.startswith('CI_READ_AUDIT opaque ')]
                    self.assertEqual(printed, [f'{source}; group {group}; record {opaque!r}', *records])
                    kept = (root / 'report.tsv.error-trace').read_text()
                    self.assertEqual(opaque in kept, not filler)

    def test_missing_trace_for_executed_binary_fails_closed(self):
        with tempfile.TemporaryDirectory() as d:
            with self.assertRaisesRegex(AuditError, "missing trace for executed binaries: probe"):
                audit_runtime(self.policy(), self.listing(), d)

    def listing(self):
        return {"rust-suites": {"probe": {"binary-path": "/checkout/target/debug/probe-123",
                    "binary-id": "probe", "cwd": "/checkout", "testcases": {
                        "row": {"ignored": False, "filter-match": {"status": "matches"}}}}}}

    # Durable controls for the package owner and execution/trace relation.
    def doctest_case(self, *, filename=None, path="examples/real.ken", packages="probe",
                     log=None, mode="doctest"):
        policy = self.policy()
        policy.targets["probe"] = ("probe", "probe_lib", "crates/probe/src/lib.rs")
        policy.prefixes["probe"].add("examples/real.ken")
        with tempfile.TemporaryDirectory() as d, patch("ci_read_audit.Policy", return_value=policy):
            root = Path(d)
            report = root / "report.tsv"
            traces = root / "trace"
            traces.mkdir()
            if filename is not None:
                (traces / filename).write_text(f'1 openat(AT_FDCWD</checkout/crates/probe>, '
                                              f'"../../{path}", O_RDONLY) = 3\n1 +++ exited with 0 +++\n')
            (root / "metadata.json").write_text("{}")
            (root / "packages").write_text(packages + "\n")
            if log is None:
                log = "   Doc-tests probe_lib\ntest crates/probe/src/lib.rs - f (line 1) ... ok\n"
            (root / "log").write_text(log)
            (root / "listing.json").write_text(json.dumps(self.listing()))
            inputs = [root / "packages", root / "log"] if mode == "doctest" else [root / "listing.json"]
            with redirect_stdout(StringIO()), (root / "stderr").open("w+") as err:
                rc = main(["--report", str(report), str(root / "metadata.json"), mode,
                           *map(str, inputs), str(traces)], diagnostic_fd=err.fileno())
                err.seek(0)
                diagnostics = err.read().splitlines()
            evidence = report.with_name(report.name + '.error-trace')
            if evidence.exists():
                self.assertEqual(diagnostics.pop(0),
                                 f'CI_READ_AUDIT raw trace: {filename} -> {evidence.name}')
                self.assertEqual(evidence.read_bytes(), (traces / filename).read_bytes())
            kept = report.read_text().splitlines() if report.is_file() else []
            return rc, diagnostics, kept

    def test_d1_doctest_read_has_lib_binary_owner(self):
        self.assertEqual(self.doctest_case(filename="doctest.probe.42", packages="*"),
                         (0, [], ["probe\texamples/real.ken"]))

    def test_d2_uncovered_doctest_input_names_lib_binary_owner(self):
        rc, stderr, kept = self.doctest_case(filename="doctest.probe.42", path="examples/uncovered.ken")
        self.assertEqual(rc, 1)
        fields = stderr[0].split("\t")
        self.assertEqual(fields[:3], ["CI_READ_AUDIT uncovered read: probe", "examples/uncovered.ken", "openat=ok"])
        self.assertEqual(json.loads(fields[3]), {"pid": "1", "image": None, "flags": ["O_RDONLY"], "fd": None})
        self.assertEqual(kept, ["probe\texamples/uncovered.ken"])

    def test_d3_raw_rustdoc_basename_has_no_owner(self):
        self.assertEqual(self.doctest_case(filename="rust_out.1316288"),
                         (2, ["CI_READ_AUDIT error: unknown doctest trace: rust_out.1316288"], []))

    def test_d3b_wrong_prefix_with_valid_executed_package_is_rejected(self):
        self.assertEqual(self.doctest_case(filename="rust_out.probe.42"),
                         (2, ["CI_READ_AUDIT error: unknown doctest trace: rust_out.probe.42"], []))

    def test_d4_executed_doctest_package_requires_trace(self):
        self.assertEqual(self.doctest_case(),
                         (2, ["CI_READ_AUDIT error: doctest trace missing for: probe"], []))

    def test_d5_compile_only_and_ignored_doctests_need_no_trace(self):
        self.assertEqual(self.doctest_case(log="""   Doc-tests probe_lib
test lib.rs - f (line 1) - compile ... ok
test lib.rs - g (line 2) - compile fail ... ok
test lib.rs - h (line 3) ... ignored
"""), (0, [], []))

    def test_d6_trace_for_nonexecuted_package_is_rejected(self):
        self.assertEqual(self.doctest_case(filename="doctest.other.42"),
                         (2, ["CI_READ_AUDIT error: unknown doctest trace: doctest.other.42"], []))

    def test_d7_unmapped_doctest_header_is_rejected(self):
        self.assertEqual(self.doctest_case(log="   Doc-tests no_such_crate\n"),
                         (2, ["CI_READ_AUDIT error: unmapped doctest section: no_such_crate"], []))

    def test_d8_doctest_trace_is_not_a_nextest_trace(self):
        self.assertEqual(self.doctest_case(filename="doctest.probe.42", mode="runtime"),
                         (2, ["CI_READ_AUDIT error: unknown trace basename: doctest.probe.42"], []))

    def test_runner_bypasses_only_the_resolved_path_and_inventory_listing(self):
        runner = Path(__file__).with_name("ci-read-audit-run")
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            stub = root / 'strace'
            stub.write_text('#!/bin/sh\nexit 72\n')
            stub.chmod(0o755)
            program = root / 'libtest'
            program.write_text('#!/bin/sh\nexit 37\n')
            program.chmod(0o755)
            sibling = root / 'other' / 'libtest'
            sibling.parent.mkdir()
            sibling.symlink_to(program)
            paths = root / 'untraced'
            paths.write_text(f'{program}\n')
            env = {**os.environ, 'PATH': d + os.pathsep + os.defpath,
                   'KEN_READ_AUDIT_DIR': d, 'KEN_READ_AUDIT_UNTRACED': str(paths)}
            for binary, args, rc in (
                (program, ['--exact', 'real_test'], 37),  # own failure propagates
                (sibling, ['--exact', 'real_test'], 72),  # same basename stays traced
                (sibling, ['--list', '--format', 'terse'], 37),
                (sibling, ['--list', '--format', 'terse', '--ignored'], 37),
                (sibling, ['--list', '--format', 'terse', 'other'], 72),
            ):
                with self.subTest(binary=binary, args=args):
                    self.assertEqual(subprocess.run([runner, binary, *args], env=env).returncode, rc)

    def test_runner_asks_for_the_process_behind_a_pidfd_if_strace_can_say_it(self):
        runner = Path(__file__).with_name("ci-read-audit-run")
        option = '--decode-fds=path,pidfd'
        for known, wanted in ((True, option), (False, '-y')):
            with self.subTest(known=known), tempfile.TemporaryDirectory() as d:
                stub = Path(d) / 'strace'
                refuses = f'case " $* " in *" {option} "*) exit 1 ;; esac\n'
                stub.write_text('#!/bin/sh\n' + ('' if known else refuses) + f'printf "%s\\n" "$*" >> {d}/asked\n')
                stub.chmod(0o755)
                env = {**os.environ, 'PATH': d + os.pathsep + os.defpath, 'KEN_READ_AUDIT_DIR': d}
                env.pop('KEN_READ_AUDIT_UNTRACED', None)
                subprocess.run([runner, '/bin/true'], env=env, check=True)
                *_, traced = Path(d, 'asked').read_text().splitlines()
                self.assertTrue(traced.endswith(' -- /bin/true'), traced)
                self.assertEqual({option, '-y'} & set(traced.split()), {wanted})

    def test_runner_doctest_without_package_returns_98(self):
        runner = Path(__file__).with_name("ci-read-audit-run")
        with tempfile.TemporaryDirectory() as d:
            stub = Path(d) / "strace"
            stub.write_text("#!/bin/sh\nexit 0\n")
            stub.chmod(0o755)
            env = {**os.environ, "PATH": d + os.pathsep + os.defpath, "KEN_READ_AUDIT_DIR": d}
            env.pop("CARGO_PKG_NAME", None)
            run = subprocess.run([str(runner), "/tmp/rust_out"], env=env, text=True, capture_output=True)
            self.assertEqual(run.returncode, 98)
            self.assertIn("doctest without package", run.stderr)

    def test_runner_missing_strace_returns_97(self):
        runner = Path(__file__).with_name("ci-read-audit-run")
        with tempfile.TemporaryDirectory() as d:
            (Path(d) / "sed").symlink_to(shutil.which("sed"))
            run = subprocess.run([str(runner), "/bin/true"], env={**os.environ, "PATH": d,
                                 "KEN_READ_AUDIT_DIR": d}, text=True, capture_output=True)
            self.assertEqual(run.returncode, 97)
            self.assertIn("strace missing", run.stderr)

    def test_runner_unreadable_tracer_pid_returns_96(self):
        runner = Path(__file__).with_name("ci-read-audit-run")
        with tempfile.TemporaryDirectory() as d:
            stub = Path(d) / "sed"
            stub.write_text("#!/bin/sh\nprintf '%s\\n' unknown\n")
            stub.chmod(0o755)
            run = subprocess.run([runner, "/bin/true"], env={**os.environ, "PATH": d,
                                 "KEN_READ_AUDIT_DIR": d}, text=True, capture_output=True)
            self.assertEqual(run.returncode, 96)
            self.assertIn("unreadable TracerPid", run.stderr)

    @unittest.skipUnless(shutil.which("strace"), "strace is not installed")
    def test_nested_runner_is_observed_by_one_outer_trace(self):
        runner = Path(__file__).with_name("ci-read-audit-run").resolve()
        with tempfile.TemporaryDirectory() as d:
            root = Path(d).resolve()
            traces = root / "trace"
            traces.mkdir()
            probe = root / "nested-input"
            probe.write_text("nested read\n")
            env = {**os.environ, "KEN_READ_AUDIT_DIR": str(traces)}
            env.pop("KEN_READ_AUDIT_UNTRACED", None)
            run = subprocess.run([runner, "sh", "-c", '"$1" cat "$2"', "sh", runner, probe],
                                 cwd=root, env=env, text=True, capture_output=True, timeout=15)
            with self.subTest(check="inner rc"):
                self.assertEqual(run.returncode, 0, run.stderr)
                self.assertEqual(run.stdout, "nested read\n")
            files = sorted(traces.iterdir())
            with self.subTest(check="trace count"):
                self.assertEqual(len(files), 1, [p.name for p in files])
                self.assertTrue(files[0].name.startswith("sh."))
                self.assertIn(str(probe), trace_paths(files[0].read_text().splitlines(), str(root)))

    @unittest.skipUnless(shutil.which("strace"), "strace is not installed")
    def test_externally_traced_top_level_is_missing_audit_trace(self):
        runner = Path(__file__).with_name("ci-read-audit-run").resolve()
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            traces = root / "trace"
            traces.mkdir()
            env = {**os.environ, "KEN_READ_AUDIT_DIR": str(traces)}
            env.pop("KEN_READ_AUDIT_UNTRACED", None)
            run = subprocess.run(["strace", "-f", "-o", root / "external.log", runner, "/bin/true"],
                                 env=env, text=True, capture_output=True, timeout=15)
            self.assertEqual(run.returncode, 0, run.stderr)
            self.assertEqual(list(traces.iterdir()), [])
            with self.assertRaisesRegex(AuditError, "missing trace for executed binaries"):
                audit_runtime(self.policy(), self.listing(), traces)


class ProjectedPolicyTests(unittest.TestCase):
    """Use the CI projector and Cargo's real integration-target discovery."""

    catalog = "crates/ken-cli/tests/cat_probe.rs"
    other_catalog = "crates/ken-cli/tests/cat_other.rs"
    shared = "crates/ken-cli/tests/support/shared.rs"
    language = "crates/ken-cli/tests/rt_parity_native.rs"
    other_language = "crates/ken-cli/tests/language_probe.rs"
    input_path = "examples/probe.ken"
    catalog_owner = "ken-cli::cat_probe"
    language_owner = "ken-cli::rt_parity_native"
    unknown_owner = "ken-cli::not_a_target"

    def setUp(self):
        # CI projection refuses ancestors exposing a Git checkout or catalog.
        temp = tempfile.TemporaryDirectory(dir="/tmp")
        self.addCleanup(temp.cleanup)
        self.temp = Path(temp.name)
        self.root = self.temp / "checkout"
        self.put("Cargo.toml", '[workspace]\nmembers = ["crates/ken-cli", "crates/ken-verify"]\nresolver = "2"\n')
        for pkg in ("ken-cli", "ken-verify"):
            self.put(f"crates/{pkg}/Cargo.toml", f'[package]\nname = "{pkg}"\nversion = "0.0.0"\n')
            self.put(f"crates/{pkg}/src/lib.rs", "")
        for source in (self.catalog, self.other_catalog, self.shared, self.language, self.other_language,
                       "crates/ken-cli/tests/px8f_buffer_native.rs",
                       "crates/ken-verify/tests/px8f_write_partition.rs"):
            self.put(source, "")
        self.put("scripts/ci-language-layer.txt", "catalog/packages/Kept.ken.md\n")
        self.put("catalog/packages/Kept.ken.md", "")
        for directory in ("spec", "conformance"):
            (self.root / directory).mkdir()
        self.put(self.input_path, "")
        self.rows = self.root / "scripts/ci-read-sets.tsv"
        (self.root / UNTRACED_INVENTORY).write_text("# No exclusions in this fixture.\n")
        self.put("scripts/ci-workspace-consumers.tsv", "# No workspace consumers in this fixture.\n")
        self.rows.write_text(f"{self.catalog}\t{self.input_path}\t{self.catalog_owner}\n"
                             f"{self.shared}\tcatalog/packages/\t{self.catalog_owner}\n"
                             f"{self.shared}\t{self.input_path}\t{self.language_owner}\n")
        self.command("git", "init", "-q")
        self.command("git", "add", "--", ".")
        tree = self.command("git", "write-tree").strip().decode()
        self.tree = self.temp / "tree"
        self.tree.write_bytes(self.command("git", "ls-tree", "-r", "-t", "-z", tree))
        self.full = self.temp / "full.json"
        self.capture_metadata(self.full)
        self.trace_dir = self.temp / "trace"
        self.trace_dir.mkdir()
        (self.trace_dir / "probe.42").write_text(
            f'1 openat(AT_FDCWD<{self.root}/crates/ken-cli>, '
            f'"../../{self.input_path}", O_RDONLY) = 3\n1 +++ exited with 0 +++\n')
        self.listing = self.temp / "listing.json"
        self.listing.write_text(json.dumps({"rust-suites": {"suite": {
            "binary-id": self.language_owner, "binary-path": "target/debug/deps/probe",
            "cwd": str(self.root / "crates/ken-cli"),
            "testcases": {"test": {"filter-match": {"status": "matches"}}},
        }}}))

    def put(self, path, text):
        path = self.root / path
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")

    def command(self, *argv):
        run = subprocess.run(argv, cwd=self.root, capture_output=True)
        self.assertEqual(run.returncode, 0, f"{argv}: {run.stderr.decode()}")
        return run.stdout

    def project(self):
        self.command(sys.executable, projection.__file__, "project", "--ci", str(self.root))
        self.assertFalse((self.root / self.catalog).exists())
        self.assertTrue((self.root / self.language).is_file())
        self.assertTrue((self.root / self.shared).is_file())

    def capture_metadata(self, path):
        path.write_bytes(self.command("cargo", "metadata", "--offline", "--no-deps", "--format-version", "1"))

    def audit(self, *, projected, with_tree=True, with_full=True, metadata=None):
        if metadata is None:
            metadata = self.temp / "metadata.json"
            self.capture_metadata(metadata)
        report = self.temp / "reads.tsv"
        report.unlink(missing_ok=True)
        tree = ["--tree", str(self.tree)] if with_tree else []
        env = {**os.environ, "KEN_READ_AUDIT_PROJECTED": "1" if projected else "0"}
        env.pop("KEN_READ_AUDIT_TREE", None)
        env.pop("KEN_READ_AUDIT_FULL_METADATA", None)
        if with_full:
            env["KEN_READ_AUDIT_FULL_METADATA"] = str(self.full)
        run = subprocess.run([sys.executable, str(Path(__file__).with_name("ci_read_audit.py")),
                              "--root", str(self.root), "--report", str(report), *tree,
                              str(metadata), "runtime", str(self.listing), str(self.trace_dir)],
                             env=env, capture_output=True, text=True)
        return run.returncode, run.stderr, report.read_text() if report.is_file() else ""

    def test_projected_metadata_omits_stripped_owner_including_shared_helper_row(self):
        self.project()
        self.assertEqual(self.audit(projected=True), (0, "", f"{self.language_owner}\t{self.input_path}\n"))

    def test_bogus_owner_from_stripped_source_fails_in_both_views(self):
        self.rows.write_text(self.rows.read_text() + f"{self.other_catalog}\t{self.input_path}\t{self.unknown_owner}\n")
        expected = (2, f"CI_READ_AUDIT error: {self.unknown_owner!r}\n", "")
        self.assertEqual(self.audit(projected=False), expected)
        self.project()
        self.assertEqual(self.audit(projected=True), expected)

    def test_stripped_owner_row_is_still_validated_against_full_metadata(self):
        path = "crates/ken-cli/src/lib.rs"
        self.rows.write_text(self.rows.read_text() + f"{self.shared}\t{path}\t{self.catalog_owner}\n")
        self.project()
        self.assertEqual(self.audit(projected=True),
                         (2, f"CI_READ_AUDIT error: read-set row inside {self.catalog_owner} package closure: {path}\n", ""))

    def assert_missing_owner(self, source, owner, metadata=None):
        self.assertEqual(self.audit(projected=True, metadata=metadata),
                         (2, f"CI_READ_AUDIT error: missing projected audit owner {owner}: {source}\n", ""))

    def test_nonexcluded_target_source_removed_by_hand_fails_closed(self):
        self.project()
        (self.root / self.other_language).unlink()
        owner = "ken-cli::language_probe"
        self.rows.write_text(self.rows.read_text() + f"{self.shared}\t{self.input_path}\t{owner}\n")
        self.assert_missing_owner(self.other_language, owner)

    def test_excluded_untracked_target_source_fails_closed(self):
        source = "crates/ken-cli/tests/cat_untracked.rs"
        owner = "ken-cli::cat_untracked"
        self.put(source, "")
        self.rows.write_text(self.rows.read_text() + f"{self.shared}\t{self.input_path}\t{owner}\n")
        self.capture_metadata(self.full)
        self.project()
        self.assert_missing_owner(source, owner)

    def test_excluded_target_source_still_present_fails_closed(self):
        self.project()
        metadata = self.temp / "projected.json"
        self.capture_metadata(metadata)
        self.put(self.catalog, "")
        self.assert_missing_owner(self.catalog, self.catalog_owner, metadata=metadata)

    def test_full_inventory_does_not_drop_absent_catalog_owner(self):
        self.assertEqual(self.audit(projected=False), (0, "", f"{self.language_owner}\t{self.input_path}\n"))
        (self.root / self.catalog).unlink()
        self.assertEqual(self.audit(projected=False), (2, f"CI_READ_AUDIT error: {self.catalog_owner!r}\n", ""))

    def test_consumer_requires_root_membership_even_without_any_listing(self):
        self.put('scripts/ci-workspace-consumers.tsv', f'{self.language_owner}\tfixture\tfixture\n')
        content = self.rows.read_text() + f'{self.language}\tmembership:crates\t{self.language_owner}\n'
        root_row = f'{self.language}\tmembership:.\t{self.language_owner}\n'
        trace = self.trace_dir / 'probe.42'
        original = trace.read_text()
        for listing in ('', f'1 getdents64(3<{self.root}>, [], 32768) = 0\n'):
            trace.write_text(listing + original)
            self.rows.write_text(content + root_row)
            rc, err, report = self.audit(projected=False)
            self.assertEqual((rc, err), (0, ''))
            self.assertEqual(f'{self.language_owner}\tmembership:.\n' in report, bool(listing))
            self.rows.write_text(content)
            self.assertEqual(self.audit(projected=False),
                             (2, f'CI_READ_AUDIT error: missing membership rows for {self.language_owner}: .\n', ''))

    def test_projected_mode_requires_both_snapshots(self):
        self.project()
        expected = (2, "CI_READ_AUDIT error: projected audit requires the pre-projection Git tree and Cargo metadata\n", "")
        self.assertEqual(self.audit(projected=True, with_tree=False), expected)
        self.assertEqual(self.audit(projected=True, with_full=False), expected)


if __name__ == "__main__":
    unittest.main(verbosity=2)
