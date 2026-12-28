// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0
#![cfg(feature = "std")]
#![deny(unused_must_use)]
#![cfg_attr(all(unix, target_os = "linux"), feature(dirfd))]
#![cfg_attr(all(unix, target_os = "linux"), feature(open_options_nofollow))]
#![cfg_attr(all(unix, target_os = "linux"), feature(file_nonblocking))]

#[path = "common/u41_effects.rs"]
mod effects;

#[cfg(all(unix, target_os = "linux"))]
#[path = "common/fixture.rs"]
mod fixture;

#[cfg(all(unix, target_os = "linux"))]
#[path = "common/u41_files.rs"]
mod files;

#[cfg(all(unix, target_os = "linux"))]
#[path = "common/u41_files_controls.rs"]
mod file_controls;

use effects::Failure::{Io, Length};
use effects::Fault::{AfterOutput, ReadError, WriteError};
use effects::Frequency::{Every, First};
use effects::Invalid::{EmptyScope, Encoding, Inapplicable, Scope};
use effects::{Event, Failure, Fault, Kind, Lane, Report, Site, Writer, frame};
use std::io::ErrorKind::{BrokenPipe, Other, PermissionDenied, WriteZero};
use std::io::{self, Cursor, Read, Write};

type Fields = [&'static [u8]; 4];
type Outcome = Result<(), Failure>;
const C: Fields = [b"p", b"bin", b"test", b"lane"];
const P: &[u8] = b"a\0\n\xc3\xa9";
const INJECTED: Outcome = Err(Io(Other));

fn u(value: u64) -> [u8; 8] {
    value.to_be_bytes()
}

fn bytes(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

// Independent wire oracle: only the literal fields and lengths in the controls.
fn site(scope: Fields, slot: u64, kind: Kind) -> Site {
    let mut key = bytes(&[b"U6S1", &u(4)]);
    for field in scope {
        let length = match field {
            b"p" => 1,
            b"bin" | b"x\0\n" => 3,
            b"test" | b"lane" => 4,
            _ => panic!("unexpected reference field"),
        };
        key.extend(u(length));
        key.extend(field);
    }
    key.extend(u(slot));
    key.push(match kind {
        Kind::Read => b'r',
        Kind::Write => b'w',
    });
    Site { key, kind }
}

fn event(site: &Site, invocation: u64, delivered: Option<Fault>, result: Outcome) -> Event {
    Event {
        key: site.key.clone(),
        invocation,
        delivered,
        result,
    }
}

fn check(report: Report, sites: &[Site], events: &[Event], outcome: Outcome) -> Report {
    assert_eq!(report.outcome, outcome);
    assert_eq!(
        report,
        Report {
            sites: sites.to_vec(),
            events: events.to_vec(),
            outcome,
        }
    );
    report
}

fn single(
    lane: Lane,
    kind: Kind,
    calls: &[(u64, Option<Fault>, Outcome)],
    outcome: Outcome,
) -> Report {
    let expected = site(C, 1, kind);
    let events: Vec<_> = calls
        .iter()
        .map(|&(n, fault, result)| event(&expected, n, fault, result))
        .collect();
    check(lane.finish(), &[expected], &events, outcome)
}

#[test]
fn frame_preserves_boundaries_and_binary_data() {
    let empty = frame(&[]);
    let blank = frame(&[b""]);
    let joined = frame(&[b"a\nb"]);
    let split = frame(&[b"a", b"b"]);
    assert_eq!(empty, u(0));
    assert_eq!(blank, bytes(&[&u(1), &u(0)]));
    assert_eq!(joined, bytes(&[&u(1), &u(3), b"a\nb"]));
    assert_eq!(split, bytes(&[&u(2), &u(1), b"a", &u(1), b"b"]));
    assert_eq!(
        frame(&[P, b"", P]),
        bytes(&[&u(3), &u(5), P, &u(0), &u(5), P])
    );
    assert_eq!(frame(&[&[255; 256]]), bytes(&[&u(1), &u(256), &[255; 256]]));
    assert_ne!(empty, blank);
    assert_ne!(joined, split);

    let arg = frame(&[&frame(&[b"x"]), b"y"]);
    let cwd = frame(&[&frame(&[]), b"x\ny"]);
    assert_eq!(
        arg,
        bytes(&[&u(2), &u(17), &u(1), &u(1), b"x", &u(1), b"y"])
    );
    assert_eq!(cwd, bytes(&[&u(2), &u(8), &u(0), &u(3), b"x\ny"]));
    assert_ne!(arg, cwd);
}

#[test]
fn sites_are_issued_by_used_handles() {
    fn replay(scope: Fields) -> Report {
        let mut lane = Lane::new(scope, None).expect("baseline");
        let _unused = lane.reader();
        let mut sink = Vec::new();
        let mut first = lane.writer();
        assert_eq!(first.write(&mut sink, P), Ok(()));
        assert_eq!(sink, P);
        assert_eq!(first.write(&mut sink, b""), Ok(()));
        assert_eq!(sink, P);
        assert_eq!(lane.writer().write(&mut sink, b"z"), Ok(()));
        assert_eq!(sink, bytes(&[P, b"z"]));
        assert_eq!(lane.reader().read(&mut Cursor::new(P), 5), Ok(P.to_vec()));

        let a = site(scope, 1, Kind::Write);
        let b = site(scope, 2, Kind::Write);
        let c = site(scope, 3, Kind::Read);
        let report = lane.finish();
        assert_eq!(report.sites[1].key, b.key);
        let events = [
            event(&a, 1, None, Ok(())),
            event(&a, 2, None, Ok(())),
            event(&b, 1, None, Ok(())),
            event(&c, 1, None, Ok(())),
        ];
        check(report, &[a, b, c], &events, Ok(()))
    }

    let mut lane = Lane::new(C, None).expect("empty baseline");
    let _reader = lane.reader();
    let _writer = lane.writer();
    let _ = check(lane.finish(), &[], &[], Ok(()));
    let original = replay(C);
    assert_eq!(replay(C), original);
    let mut seen: Vec<_> = original.sites.iter().map(|s| s.key.clone()).collect();
    for i in 0..4 {
        let mut scope = C;
        scope[i] = b"x\0\n";
        for changed in replay(scope).sites {
            assert!(!seen.contains(&changed.key));
            seen.push(changed.key);
        }
    }
}

#[test]
fn plans_are_exact_and_kind_specific() {
    let mut lane = Lane::new(C, None).expect("baseline");
    assert_eq!(lane.reader().read(&mut Cursor::new(P), 5), Ok(P.to_vec()));
    let mut sink = Vec::new();
    assert_eq!(lane.writer().write(&mut sink, P), Ok(()));
    assert_eq!(sink, P);
    let read = site(C, 1, Kind::Read);
    let write = site(C, 2, Kind::Write);
    let expected = [
        event(&read, 1, None, Ok(())),
        event(&write, 1, None, Ok(())),
    ];
    let baseline = check(
        lane.finish(),
        &[read.clone(), write.clone()],
        &expected,
        Ok(()),
    );
    let issued = &baseline.sites;
    assert_eq!(issued[0].faults(), &[ReadError]);
    assert_eq!(issued[1].faults(), &[WriteError, AfterOutput]);
    for (index, key, fault, tag) in [
        (0, &read.key, ReadError, b'r'),
        (1, &write.key, WriteError, b'w'),
        (1, &write.key, AfterOutput, b'a'),
    ] {
        for (frequency, f) in [(First, b'1'), (Every, b'*')] {
            let plan = issued[index].plan(fault, frequency).expect("applicable");
            assert_eq!(plan, bytes(&[b"U6P1", key, &[tag, f]]));
        }
    }
    for (index, key, fault, tag) in [
        (0, &read.key, WriteError, b'w'),
        (0, &read.key, AfterOutput, b'a'),
        (1, &write.key, ReadError, b'r'),
    ] {
        for (frequency, f) in [(First, b'1'), (Every, b'*')] {
            assert_eq!(
                issued[index].plan(fault, frequency).err(),
                Some(Inapplicable)
            );
            let plan = bytes(&[b"U6P1", key, &[tag, f]]);
            assert_eq!(Lane::new(C, Some(&plan)).err(), Some(Inapplicable));
        }
    }
    let mut inconsistent = issued[1].clone();
    inconsistent.kind = Kind::Read;
    assert_eq!(inconsistent.plan(ReadError, First).err(), Some(Encoding));
}

#[test]
fn rejects_malformed_and_foreign_plans() {
    fn reject(input: &[u8]) {
        assert_eq!(Lane::new(C, Some(input)).err(), Some(Encoding));
    }

    let mut lane = Lane::new(C, None).expect("baseline");
    let mut sink = Vec::new();
    assert_eq!(lane.writer().write(&mut sink, P), Ok(()));
    assert_eq!(sink, P);
    let baseline = single(lane, Kind::Write, &[(1, None, Ok(()))], Ok(()));
    let plan = baseline.sites[0].plan(WriteError, First).expect("write");
    let end = plan.len();
    for i in 0..end {
        reject(&plan[..i]);
    }
    reject(&bytes(&[&plan, &[0]]));
    for i in [0, 4] {
        let mut bad = plan.clone();
        bad[i] = b'?';
        reject(&bad);
    }
    reject(&bytes(&[&plan[..8], &u(3), &plan[16..]]));
    reject(&bytes(&[&plan[..16], &u(u64::MAX), &plan[24..]]));
    reject(&bytes(&[&plan[..16], &u(0), &plan[25..]]));
    reject(&bytes(&[&plan[..end - 11], &u(0), &plan[end - 3..]]));
    for i in [end - 3, end - 2, end - 1] {
        let mut bad = plan.clone();
        bad[i] = b'?';
        reject(&bad);
    }
    for i in 0..4 {
        let mut scope = C;
        scope[i] = b"";
        assert_eq!(Lane::new(scope, Some(&plan)).err(), Some(EmptyScope));
        scope[i] = b"else";
        assert_eq!(Lane::new(scope, Some(&plan)).err(), Some(Scope));
    }
    let mut empty = C;
    empty[0] = b"";
    assert_eq!(Lane::new(empty, Some(&[])).err(), Some(EmptyScope));
    let mut foreign = C;
    foreign[1] = b"other";
    assert_eq!(
        Lane::new(foreign, Some(&plan[..end - 1])).err(),
        Some(Encoding)
    );
    let mut wrong_kind = plan.clone();
    wrong_kind[end - 2] = b'r';
    assert_eq!(Lane::new(foreign, Some(&wrong_kind)).err(), Some(Scope));

    let mut lane = Lane::new(C, Some(&plan)).expect("unchanged plan");
    let mut sink = Vec::new();
    assert_eq!(lane.writer().write(&mut sink, P), INJECTED);
    assert_eq!(sink, b"");
    let _ = single(
        lane,
        Kind::Write,
        &[(1, Some(WriteError), INJECTED)],
        INJECTED,
    );

    let k = site(C, 1, Kind::Write);
    for prefix in [b"U6P".as_slice(), b"U6", b"U", b""] {
        reject(&bytes(&[prefix, &k.key, b"w1"]));
    }

    fn malformed_length(bad: &[u8]) {
        reject(bad);
        let forged = Site {
            key: bad[4..bad.len() - 2].to_vec(),
            kind: Kind::Write,
        };
        assert_eq!(forged.plan(ReadError, Every).err(), Some(Encoding));
    }
    let wire = bytes(&[b"U6P1", &k.key, b"w1"]);
    for (offset, n) in [(16, 1), (25, 3), (36, 4), (48, 4)] {
        for length in [u64::MAX - 3, u64::MAX - 32, (1_u64 << 32) + n, 0] {
            let mut bad = wire.clone();
            bad[offset..offset + 8].copy_from_slice(&u(length));
            malformed_length(&bad);
        }
        for count in 0..8 {
            malformed_length(&bytes(&[&wire[..offset + count], b"w1"]));
        }
    }
    let mut lane = Lane::new(C, None).expect("maximum expected length");
    let failure = Length {
        expected: usize::MAX,
        actual: 5,
    };
    assert_eq!(
        lane.reader().read(&mut Cursor::new(P), usize::MAX),
        Err(failure)
    );
    let _ = single(lane, Kind::Read, &[(1, None, Err(failure))], Err(failure));
}

#[test]
fn first_write_error_is_local_and_retry_is_real() {
    fn run(plan: Option<&[u8]>, fault: Option<Fault>, first: Outcome) -> Report {
        let mut lane = Lane::new(C, plan).expect("three writers");
        let mut sink = Vec::new();
        assert_eq!(lane.writer().write(&mut sink, b"L"), Ok(()));
        assert_eq!(sink, b"L");
        let mut middle = lane.writer();
        assert_eq!(middle.write(&mut sink, P), first);
        let prefix = if fault.is_some() {
            bytes(&[b"L"])
        } else {
            bytes(&[b"L", P])
        };
        assert_eq!(sink, prefix);
        assert_eq!(middle.write(&mut sink, P), Ok(()));
        assert_eq!(sink, bytes(&[&prefix, P]));
        assert_eq!(lane.writer().write(&mut sink, b"R"), Ok(()));
        assert_eq!(sink, bytes(&[&prefix, P, b"R"]));
        let a = site(C, 1, Kind::Write);
        let b = site(C, 2, Kind::Write);
        let c = site(C, 3, Kind::Write);
        let events = [
            event(&a, 1, None, Ok(())),
            event(&b, 1, fault, first),
            event(&b, 2, None, Ok(())),
            event(&c, 1, None, Ok(())),
        ];
        check(lane.finish(), &[a, b, c], &events, first)
    }
    let baseline = run(None, None, Ok(()));
    let plan = baseline.sites[1].plan(WriteError, First).expect("middle");
    let _ = run(Some(&plan), Some(WriteError), INJECTED);
}

#[derive(Default)]
struct Sink {
    bytes: Vec<u8>,
    writes: usize,
    flushes: usize,
    short: bool,
    zero_second: bool,
    broken: bool,
}

impl Write for Sink {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.writes += 1;
        if self.zero_second && self.writes == 2 {
            return Ok(0);
        }
        let count = if self.short {
            buf.len().min(2)
        } else {
            buf.len()
        };
        self.bytes.extend_from_slice(&buf[..count]);
        Ok(count)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.flushes += 1;
        if self.broken {
            Err(BrokenPipe.into())
        } else {
            Ok(())
        }
    }
}

#[test]
fn after_output_preserves_real_bytes_and_flushes() {
    fn run(
        payload: &[u8],
        plan: Option<&[u8]>,
        calls: [(u64, Option<Fault>, Outcome); 2],
    ) -> Report {
        let mut lane = Lane::new(C, plan).expect("after output");
        let mut writer = lane.writer();
        let mut sink = Sink::default();
        let mut expected = Vec::new();
        for (i, (_, _, result)) in calls.iter().enumerate() {
            expected.extend_from_slice(payload);
            let actual = writer.write(&mut sink, payload);
            assert_eq!(sink.flushes, i + 1);
            assert_eq!(sink.bytes, expected);
            assert_eq!(actual, *result);
        }
        single(lane, Kind::Write, &calls, calls[0].2)
    }
    for payload in [P, b""] {
        let baseline = run(payload, None, [(1, None, Ok(())), (2, None, Ok(()))]);
        let first = baseline.sites[0].plan(AfterOutput, First).expect("first");
        let _ = run(
            payload,
            Some(&first),
            [(1, Some(AfterOutput), INJECTED), (2, None, Ok(()))],
        );
        let every = baseline.sites[0].plan(AfterOutput, Every).expect("every");
        let _ = run(
            payload,
            Some(&every),
            [
                (1, Some(AfterOutput), INJECTED),
                (2, Some(AfterOutput), INJECTED),
            ],
        );
    }
}

#[test]
fn every_write_error_never_touches_sink() {
    fn run(plan: Option<&[u8]>, fault: Option<Fault>, result: Outcome) -> Report {
        let mut lane = Lane::new(C, plan).expect("write error");
        let mut writer = lane.writer();
        let mut sink = Sink::default();
        for (i, payload) in [P, b""].into_iter().enumerate() {
            assert_eq!(writer.write(&mut sink, payload), result);
            if fault.is_some() {
                assert_eq!(sink.writes, 0);
                assert_eq!(sink.flushes, 0);
                assert_eq!(sink.bytes, b"");
            } else {
                assert_eq!(sink.flushes, i + 1);
                assert_eq!(sink.bytes, P);
            }
        }
        single(
            lane,
            Kind::Write,
            &[(1, fault, result), (2, fault, result)],
            result,
        )
    }
    let baseline = run(None, None, Ok(()));
    let plan = baseline.sites[0].plan(WriteError, Every).expect("every");
    let _ = run(Some(&plan), Some(WriteError), INJECTED);
}

#[test]
fn read_fault_consumption_and_retry() {
    fn run(plan: Option<&[u8]>, calls: [(u64, Option<Fault>, Outcome); 2]) -> Report {
        let mut lane = Lane::new(C, plan).expect("read error");
        let mut reader = lane.reader();
        for (_, _, result) in calls {
            let mut source = Cursor::new(P);
            assert_eq!(reader.read(&mut source, 5), result.map(|()| P.to_vec()));
            assert_eq!(source.position(), if result.is_ok() { 5 } else { 0 });
        }
        single(lane, Kind::Read, &calls, calls[0].2)
    }
    let baseline = run(None, [(1, None, Ok(())), (2, None, Ok(()))]);
    let first = baseline.sites[0].plan(ReadError, First).expect("first");
    let _ = run(
        Some(&first),
        [(1, Some(ReadError), INJECTED), (2, None, Ok(()))],
    );
    let every = baseline.sites[0].plan(ReadError, Every).expect("every");
    let _ = run(
        Some(&every),
        [
            (1, Some(ReadError), INJECTED),
            (2, Some(ReadError), INJECTED),
        ],
    );
}

struct EndProbe {
    data: Cursor<&'static [u8]>,
    deny: bool,
    queried: bool,
}

impl Read for EndProbe {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let count = self.data.read(buf)?;
        if !buf.is_empty() && count == 0 {
            self.queried = true;
            if self.deny {
                return Err(PermissionDenied.into());
            }
        }
        Ok(count)
    }
}

#[test]
fn whole_reads_reject_short_long_and_abnormal_end() {
    for (payload, expected, result, position) in [
        (P, 5, Ok(()), 5),
        (
            P,
            6,
            Err(Length {
                expected: 6,
                actual: 5,
            }),
            5,
        ),
        (
            P,
            4,
            Err(Length {
                expected: 4,
                actual: 5,
            }),
            5,
        ),
        (b"", 0, Ok(()), 0),
    ] {
        let mut lane = Lane::new(C, None).expect("length");
        let mut source = Cursor::new(payload);
        assert_eq!(
            lane.reader().read(&mut source, expected),
            result.map(|()| payload.to_vec())
        );
        assert_eq!(source.position(), position);
        let _ = single(lane, Kind::Read, &[(1, None, result)], result);
    }
    for (deny, expected, result) in [
        (false, 5, Ok(())),
        (true, 5, Err(Io(PermissionDenied))),
        (true, 6, Err(Io(PermissionDenied))),
    ] {
        let mut lane = Lane::new(C, None).expect("end probe");
        let mut source = EndProbe {
            data: Cursor::new(P),
            deny,
            queried: false,
        };
        assert_eq!(
            lane.reader().read(&mut source, expected),
            result.map(|()| P.to_vec())
        );
        assert!(source.queried);
        let _ = single(lane, Kind::Read, &[(1, None, result)], result);
    }

    struct Interrupted(usize);
    impl Read for Interrupted {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if buf.is_empty() {
                return Ok(0);
            }
            self.0 += 1;
            buf[0] = match self.0 {
                1 => P[0],
                2 => return Err(io::ErrorKind::Interrupted.into()),
                3..=6 => P[self.0 - 2],
                _ => return Ok(0),
            };
            Ok(1)
        }
    }
    let mut source = Interrupted(0);
    let mut lane = Lane::new(C, None).expect("interrupted");
    assert_eq!(lane.reader().read(&mut source, 5), Ok(P.to_vec()));
    assert_eq!(source.0, 7);
    let _ = single(lane, Kind::Read, &[(1, None, Ok(()))], Ok(()));
}

#[test]
fn short_writes_flush_errors_and_first_error_win() {
    const ZERO: Outcome = Err(Io(WriteZero));
    const BROKEN: Outcome = Err(Io(BrokenPipe));

    fn fresh(writer: &mut Writer<'_>, result: Outcome) {
        let mut sink = Sink {
            short: true,
            zero_second: result == ZERO,
            broken: result == BROKEN,
            ..Sink::default()
        };
        assert_eq!(writer.write(&mut sink, P), result);
        if result == ZERO {
            assert_eq!(sink.writes, 2);
            assert_eq!(sink.flushes, 0);
            assert_eq!(sink.bytes, &P[..2]);
        } else {
            assert_eq!(sink.writes, 3);
            assert_eq!(sink.flushes, 1);
            assert_eq!(sink.bytes, P);
        }
    }

    fn once(result: Outcome) -> Report {
        let mut lane = Lane::new(C, None).expect("short write");
        fresh(&mut lane.writer(), result);
        single(lane, Kind::Write, &[(1, None, result)], result)
    }

    fn zero_then(plan: Option<&[u8]>, second: Outcome) {
        let mut lane = Lane::new(C, plan).expect("zero then retry");
        let mut writer = lane.writer();
        fresh(&mut writer, ZERO);
        fresh(&mut writer, second);
        let _ = single(
            lane,
            Kind::Write,
            &[(1, None, ZERO), (2, None, second)],
            ZERO,
        );
    }

    fn broken_then(plan: Option<&[u8]>, fault: Option<Fault>, second: Outcome) {
        let mut lane = Lane::new(C, plan).expect("broken then retry");
        let mut writer = lane.writer();
        let mut sink = Sink {
            short: true,
            broken: true,
            ..Sink::default()
        };
        assert_eq!(writer.write(&mut sink, P), BROKEN);
        assert_eq!(sink.bytes, P);
        assert_eq!(sink.writes, 3);
        assert_eq!(sink.flushes, 1);
        sink.broken = false;
        assert_eq!(writer.write(&mut sink, P), second);
        assert_eq!(sink.bytes, bytes(&[P, P]));
        assert_eq!(sink.writes, 6);
        assert_eq!(sink.flushes, 2);
        let _ = single(
            lane,
            Kind::Write,
            &[(1, None, BROKEN), (2, fault, second)],
            BROKEN,
        );
    }

    let healthy = once(Ok(()));
    let _ = once(BROKEN);
    let _ = once(ZERO);
    zero_then(None, Ok(()));
    let first = healthy.sites[0].plan(AfterOutput, First).expect("first");
    zero_then(Some(&first), Ok(()));
    zero_then(None, BROKEN);

    broken_then(None, None, Ok(()));
    broken_then(Some(&first), None, Ok(()));
    broken_then(None, None, Ok(()));
    let every = healthy.sites[0].plan(AfterOutput, Every).expect("every");
    broken_then(Some(&every), Some(AfterOutput), INJECTED);

    fn after_output_plan() -> Vec<u8> {
        let mut lane = Lane::new(C, None).expect("healthy write");
        let mut sink = Sink::default();
        assert_eq!(lane.writer().write(&mut sink, P), Ok(()));
        assert_eq!(sink.bytes, P);
        let report = single(lane, Kind::Write, &[(1, None, Ok(()))], Ok(()));
        report.sites[0].plan(AfterOutput, Every).expect("every")
    }
    let plan = after_output_plan();
    for (wire, fault, first, outcome) in [
        (None, None, Ok(()), BROKEN),
        (Some(plan.as_slice()), Some(AfterOutput), INJECTED, INJECTED),
    ] {
        let mut lane = Lane::new(C, wire).expect("then natural failure");
        let mut writer = lane.writer();
        let mut sink = Sink::default();
        assert_eq!(writer.write(&mut sink, P), first);
        assert_eq!(sink.bytes, P);
        sink.broken = true;
        assert_eq!(writer.write(&mut sink, P), BROKEN);
        assert_eq!(sink.bytes, bytes(&[P, P]));
        let _ = single(
            lane,
            Kind::Write,
            &[(1, fault, first), (2, None, BROKEN)],
            outcome,
        );
    }

    struct NaturalOther(Vec<u8>);
    impl Write for NaturalOther {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.0.write(buf)
        }
        fn flush(&mut self) -> io::Result<()> {
            Err(Other.into())
        }
    }
    let plan = after_output_plan();
    for wire in [None, Some(plan.as_slice())] {
        let mut lane = Lane::new(C, wire).expect("natural Other");
        let mut sink = NaturalOther(Vec::new());
        assert_eq!(lane.writer().write(&mut sink, P), Err(Io(Other)));
        assert_eq!(sink.0, P);
        let _ = single(
            lane,
            Kind::Write,
            &[(1, None, Err(Io(Other)))],
            Err(Io(Other)),
        );
    }
}

#[test]
fn unreached_key_is_not_detection() {
    fn writers(plan: Option<&[u8]>, two: bool) -> Report {
        let mut lane = Lane::new(C, plan).expect("unreached key");
        let mut sink = Vec::new();
        assert_eq!(lane.writer().write(&mut sink, P), Ok(()));
        assert_eq!(sink, P);
        let mut sites = vec![site(C, 1, Kind::Write)];
        let mut events = vec![event(&sites[0], 1, None, Ok(()))];
        if two {
            assert_eq!(lane.writer().write(&mut sink, P), Ok(()));
            assert_eq!(sink, bytes(&[P, P]));
            sites.push(site(C, 2, Kind::Write));
            events.push(event(&sites[1], 1, None, Ok(())));
        }
        check(lane.finish(), &sites, &events, Ok(()))
    }

    let mut lane = Lane::new(C, None).expect("baseline");
    let mut sink = Vec::new();
    assert_eq!(lane.writer().write(&mut sink, P), Ok(()));
    assert_eq!(sink, P);
    assert_eq!(lane.reader().read(&mut Cursor::new(P), 5), Ok(P.to_vec()));
    let write = site(C, 1, Kind::Write);
    let read = site(C, 2, Kind::Read);
    let events = [
        event(&write, 1, None, Ok(())),
        event(&read, 1, None, Ok(())),
    ];
    let baseline = check(lane.finish(), &[write, read], &events, Ok(()));
    let plan = baseline.sites[1].plan(ReadError, First).expect("read");
    for two in [false, true] {
        let clean = writers(None, two);
        assert_eq!(writers(Some(&plan), two), clean);
    }
}
