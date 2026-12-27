// Copyright (C) 2026 Industrial Algebra
// SPDX-License-Identifier: Apache-2.0

use std::io::{ErrorKind, Read, Write};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    Read,
    Write,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Fault {
    ReadError,
    WriteError,
    AfterOutput,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Frequency {
    First,
    Every,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Invalid {
    EmptyScope,
    Encoding,
    Scope,
    Inapplicable,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Failure {
    Io(ErrorKind),
    Length { expected: usize, actual: usize },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Site {
    pub key: Vec<u8>,
    pub kind: Kind,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Event {
    pub key: Vec<u8>,
    pub invocation: u64,
    pub delivered: Option<Fault>,
    pub result: Result<(), Failure>,
}
#[derive(Debug, Eq, PartialEq)]
#[must_use]
pub struct Report {
    pub sites: Vec<Site>,
    pub events: Vec<Event>,
    pub outcome: Result<(), Failure>,
}

fn length(n: usize) -> u64 {
    u64::try_from(n).expect("in-memory length exceeds u64")
}

pub fn frame(fields: &[&[u8]]) -> Vec<u8> {
    let mut bytes = length(fields.len()).to_be_bytes().to_vec();
    for field in fields {
        bytes.extend(length(field.len()).to_be_bytes());
        bytes.extend_from_slice(field);
    }
    bytes
}

fn number(input: &mut &[u8]) -> Result<u64, Invalid> {
    let (bytes, rest) = input.split_first_chunk().ok_or(Invalid::Encoding)?;
    *input = rest;
    Ok(u64::from_be_bytes(*bytes))
}

type Scope<'a> = [&'a [u8]; 4];

fn decode_key(key: &[u8]) -> Result<(Scope<'_>, Kind), Invalid> {
    let mut input = key.strip_prefix(b"U6S1").ok_or(Invalid::Encoding)?;
    if number(&mut input)? != 4 {
        return Err(Invalid::Encoding);
    }
    let mut scope: Scope<'_> = [&[]; 4];
    for field in &mut scope {
        let size = usize::try_from(number(&mut input)?).map_err(|_| Invalid::Encoding)?;
        if size == 0 {
            return Err(Invalid::Encoding);
        }
        (*field, input) = input.split_at_checked(size).ok_or(Invalid::Encoding)?;
    }
    if number(&mut input)? == 0 {
        return Err(Invalid::Encoding);
    }
    let kind = match input {
        b"r" => Kind::Read,
        b"w" => Kind::Write,
        _ => return Err(Invalid::Encoding),
    };
    Ok((scope, kind))
}

struct Plan {
    key: Vec<u8>,
    fault: Fault,
    frequency: Frequency,
}

impl Plan {
    fn decode(bytes: &[u8]) -> Result<(Scope<'_>, Kind, Self), Invalid> {
        let input = bytes.strip_prefix(b"U6P1").ok_or(Invalid::Encoding)?;
        let (key, &[fault, frequency]) = input.split_last_chunk().ok_or(Invalid::Encoding)?;
        let (scope, kind) = decode_key(key)?;
        let fault = match fault {
            b'r' => Fault::ReadError,
            b'w' => Fault::WriteError,
            b'a' => Fault::AfterOutput,
            _ => return Err(Invalid::Encoding),
        };
        let frequency = match frequency {
            b'1' => Frequency::First,
            b'*' => Frequency::Every,
            _ => return Err(Invalid::Encoding),
        };
        Ok((
            scope,
            kind,
            Self {
                key: key.to_vec(),
                fault,
                frequency,
            },
        ))
    }
}

impl Kind {
    fn faults(self) -> &'static [Fault] {
        match self {
            Self::Read => &[Fault::ReadError],
            Self::Write => &[Fault::WriteError, Fault::AfterOutput],
        }
    }
}

impl Site {
    pub fn faults(&self) -> &'static [Fault] {
        self.kind.faults()
    }

    pub fn plan(&self, fault: Fault, frequency: Frequency) -> Result<Vec<u8>, Invalid> {
        let (_, kind) = decode_key(&self.key)?;
        if kind != self.kind {
            return Err(Invalid::Encoding);
        }
        if !self.faults().contains(&fault) {
            return Err(Invalid::Inapplicable);
        }
        let mut bytes = b"U6P1".to_vec();
        bytes.extend_from_slice(&self.key);
        bytes.push(match fault {
            Fault::ReadError => b'r',
            Fault::WriteError => b'w',
            Fault::AfterOutput => b'a',
        });
        bytes.push(match frequency {
            Frequency::First => b'1',
            Frequency::Every => b'*',
        });
        Ok(bytes)
    }
}

pub struct Lane {
    prefix: Vec<u8>,
    plan: Option<Plan>,
    report: Report,
}

pub struct Reader<'a> {
    operation: Operation<'a>,
}

pub struct Writer<'a> {
    operation: Operation<'a>,
}

fn validate_scope(scope: Scope<'_>) -> Result<(), Invalid> {
    if scope.iter().any(|field| field.is_empty()) {
        return Err(Invalid::EmptyScope);
    }
    Ok(())
}

impl Lane {
    pub fn new(scope: [&[u8]; 4], plan: Option<&[u8]>) -> Result<Self, Invalid> {
        validate_scope(scope)?;
        let decoded = plan.map(Plan::decode).transpose()?;
        let plan = if let Some((fields, kind, plan)) = decoded {
            if fields != scope {
                return Err(Invalid::Scope);
            }
            if !kind.faults().contains(&plan.fault) {
                return Err(Invalid::Inapplicable);
            }
            Some(plan)
        } else {
            None
        };
        let mut prefix = b"U6S1".to_vec();
        prefix.extend(frame(&scope));
        Ok(Self {
            prefix,
            plan,
            report: Report {
                sites: Vec::new(),
                events: Vec::new(),
                outcome: Ok(()),
            },
        })
    }

    pub fn reader(&mut self) -> Reader<'_> {
        Reader {
            operation: Operation::new(self, Kind::Read),
        }
    }

    pub fn writer(&mut self) -> Writer<'_> {
        Writer {
            operation: Operation::new(self, Kind::Write),
        }
    }

    pub fn finish(self) -> Report {
        self.report
    }

    fn issue(&mut self, kind: Kind) -> usize {
        let index = self.report.sites.len();
        let slot = length(index).checked_add(1).expect("site slot overflow");
        let mut key = self.prefix.clone();
        key.extend(slot.to_be_bytes());
        key.push(match kind {
            Kind::Read => b'r',
            Kind::Write => b'w',
        });
        self.report.sites.push(Site { key, kind });
        index
    }
}

struct Operation<'a> {
    lane: &'a mut Lane,
    kind: Kind,
    index: Option<usize>,
    invocation: u64,
}

impl<'a> Operation<'a> {
    fn new(lane: &'a mut Lane, kind: Kind) -> Self {
        Self {
            lane,
            kind,
            index: None,
            invocation: 0,
        }
    }

    fn dispatch<S: ?Sized, T>(
        &mut self,
        stream: &mut S,
        call: impl FnOnce(&mut Boundary<'_, S>) -> Result<T, Failure>,
    ) -> Result<T, Failure> {
        let index = *self.index.get_or_insert_with(|| self.lane.issue(self.kind));
        self.invocation = self.invocation.checked_add(1).expect("invocation overflow");
        let invocation = self.invocation;
        let report = &mut self.lane.report;
        let key = report.sites[index].key.clone();
        let selected = self
            .lane
            .plan
            .as_ref()
            .filter(|plan| plan.key == key)
            .filter(|plan| plan.frequency == Frequency::Every || invocation == 1)
            .map(|plan| plan.fault);
        let mut boundary = Boundary {
            stream,
            selected,
            delivered: None,
        };
        let result = call(&mut boundary);
        let unit = result.as_ref().map(|_| ()).map_err(|e| *e);
        report.outcome = report.outcome.and(unit);
        report.events.push(Event {
            key,
            invocation,
            delivered: boundary.delivered,
            result: unit,
        });
        result
    }
}

// Selection is not delivery: a short write or a failed real flush can prevent
// a selected AfterOutput boundary from ever being reached.
struct Boundary<'a, S: ?Sized> {
    stream: &'a mut S,
    selected: Option<Fault>,
    delivered: Option<Fault>,
}

impl<S: ?Sized> Boundary<'_, S> {
    fn fail_if_selected(&mut self, fault: Fault) -> std::io::Result<()> {
        if self.selected == Some(fault) {
            self.delivered = Some(fault);
            return Err(ErrorKind::Other.into());
        }
        Ok(())
    }
}

impl<S: Read + ?Sized> Read for Boundary<'_, S> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.fail_if_selected(Fault::ReadError)?;
        self.stream.read(buf)
    }
}

impl<S: Write + ?Sized> Write for Boundary<'_, S> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.fail_if_selected(Fault::WriteError)?;
        self.stream.write(buf)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.fail_if_selected(Fault::WriteError)?;
        self.stream.flush()?;
        self.fail_if_selected(Fault::AfterOutput)
    }
}

fn io_failure(error: std::io::Error) -> Failure {
    Failure::Io(error.kind())
}

impl Reader<'_> {
    pub fn read(&mut self, source: &mut dyn Read, expected: usize) -> Result<Vec<u8>, Failure> {
        self.operation.dispatch(source, |reader| {
            let mut bytes = Vec::new();
            reader.read_to_end(&mut bytes).map_err(io_failure)?;
            if bytes.len() != expected {
                return Err(Failure::Length {
                    expected,
                    actual: bytes.len(),
                });
            }
            Ok(bytes)
        })
    }
}

impl Writer<'_> {
    pub fn write(&mut self, sink: &mut dyn Write, bytes: &[u8]) -> Result<(), Failure> {
        self.operation.dispatch(sink, |writer| {
            writer.write_all(bytes).map_err(io_failure)?;
            writer.flush().map_err(io_failure)
        })
    }
}
