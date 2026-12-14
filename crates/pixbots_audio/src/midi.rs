//! Reading a Standard MIDI File (`.mid`) into notes, for music a player or mod brings (`config/music/<mood>.mid`). The file is untrusted: every
//! length is checked before it is used, the size, note count and playing time are capped, and nothing in a MIDI file is ever run (it is notes).

pub const MAX_BYTES: usize = 1024 * 1024;
pub const MAX_NOTES: usize = 20_000;
pub const MAX_SECONDS: f32 = 300.0;

/// One note, in seconds from the start.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Note {
    pub at: f32,
    pub len: f32,
    pub pitch: u8,
    pub velocity: u8,
    /// 0 to 15; 9 is the drum kit.
    pub channel: u8,
    pub program: u8,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Song {
    pub notes: Vec<Note>,
    /// Where the last note ends.
    pub seconds: f32,
    /// Instruments made for this song (`crate::instruments`); none: the game's own play it.
    pub instruments: Vec<crate::instruments::Instrument>,
}

struct Reader<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let end = self.i.checked_add(n).filter(|e| *e <= self.b.len()).ok_or("the file ends early")?;
        let s = &self.b[self.i..end];
        self.i = end;
        Ok(s)
    }
    fn byte(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    fn word(&mut self, n: usize) -> Result<u32, String> {
        Ok(self.take(n)?.iter().fold(0, |v, b| v << 8 | *b as u32))
    }
    /// A variable-length quantity (at most four bytes, as the format says).
    fn var(&mut self) -> Result<u32, String> {
        let mut v = 0u32;
        for _ in 0..4 {
            let b = self.byte()?;
            v = v << 7 | (b & 0x7f) as u32;
            if b < 0x80 {
                return Ok(v);
            }
        }
        Err("a number runs on too long".into())
    }
}

enum Event {
    Tempo(u32),
    Program(u8, u8),
    On(u8, u8, u8),
    Off(u8, u8),
}

fn track(data: &[u8], out: &mut Vec<(u64, Event)>) -> Result<(), String> {
    let mut r = Reader { b: data, i: 0 };
    let (mut tick, mut status) = (0u64, 0u8);
    while r.i < data.len() {
        tick += r.var()? as u64;
        let first = r.byte()?;
        let s = if first >= 0x80 {
            first
        } else {
            r.i -= 1; // running status: the byte is data
            status
        };
        match s {
            0xff => {
                let kind = r.byte()?;
                let n = r.var()? as usize;
                let d = r.take(n)?;
                if kind == 0x51 && d.len() == 3 {
                    out.push((tick, Event::Tempo((d[0] as u32) << 16 | (d[1] as u32) << 8 | d[2] as u32)));
                }
                if kind == 0x2f {
                    break;
                }
            }
            0xf0 | 0xf7 => {
                let n = r.var()? as usize;
                r.take(n)?;
            }
            0x80..=0xef => {
                status = s;
                let (kind, ch) = (s & 0xf0, s & 0x0f);
                let a = r.byte()? & 0x7f;
                let b = if kind == 0xc0 || kind == 0xd0 { 0 } else { r.byte()? & 0x7f };
                match kind {
                    0x90 if b > 0 => out.push((tick, Event::On(ch, a, b))),
                    0x80 | 0x90 => out.push((tick, Event::Off(ch, a))),
                    0xc0 => out.push((tick, Event::Program(ch, a))),
                    _ => {}
                }
            }
            _ => return Err("an event the format does not have".into()),
        }
        if out.len() > MAX_NOTES * 4 {
            return Err("too many events".into());
        }
    }
    Ok(())
}

pub fn parse(bytes: &[u8]) -> Result<Song, String> {
    if bytes.len() > MAX_BYTES {
        return Err(format!("larger than {} KB", MAX_BYTES / 1024));
    }
    let mut r = Reader { b: bytes, i: 0 };
    if r.take(4)? != b"MThd" {
        return Err("not a MIDI file".into());
    }
    let header = r.word(4)? as usize;
    let mut h = Reader { b: r.take(header)?, i: 0 };
    let (format, tracks, division) = (h.word(2)?, h.word(2)?, h.word(2)?);
    if format > 1 {
        return Err("only format 0 and 1 MIDI files are read".into());
    }
    if division & 0x8000 != 0 || division == 0 {
        return Err("time-code timing is not read: export with ticks per beat".into());
    }
    let mut events = Vec::new();
    for _ in 0..tracks.min(64) {
        if r.i >= bytes.len() {
            break;
        }
        let id = r.take(4)?;
        let n = r.word(4)? as usize;
        let data = r.take(n)?;
        if id == b"MTrk" {
            track(data, &mut events)?;
        }
    }
    events.sort_by_key(|e| e.0); // stable: events at the same tick keep their order
    let (mut tempo, mut last_tick, mut time) = (500_000u32, 0u64, 0.0f64);
    let mut programs = [0u8; 16];
    let mut open: Vec<(u8, u8, f32, u8)> = Vec::new();
    let mut song = Song::default();
    for (tick, e) in events {
        time += (tick - last_tick) as f64 * tempo as f64 / 1e6 / division as f64;
        last_tick = tick;
        if time > MAX_SECONDS as f64 {
            break;
        }
        let now = time as f32;
        let close = |song: &mut Song, (ch, pitch, at, velocity): (u8, u8, f32, u8), programs: &[u8; 16]| {
            if song.notes.len() < MAX_NOTES && now > at {
                song.notes.push(Note { at, len: now - at, pitch, velocity, channel: ch, program: programs[ch as usize] });
                song.seconds = song.seconds.max(now);
            }
        };
        match e {
            Event::Tempo(t) => tempo = t.clamp(100_000, 4_000_000),
            Event::Program(ch, p) => programs[ch as usize] = p,
            Event::On(ch, pitch, v) => {
                if open.len() < 256 {
                    open.push((ch, pitch, now, v));
                }
            }
            Event::Off(ch, pitch) => {
                if let Some(i) = open.iter().position(|o| o.0 == ch && o.1 == pitch) {
                    let n = open.remove(i);
                    close(&mut song, n, &programs);
                }
            }
        }
    }
    if song.notes.is_empty() {
        return Err("no notes in it".into());
    }
    Ok(song)
}

/// A format 0 file of `notes` (channel, pitch, start and length in beats) at 120 beats a minute: for tests and tools.
pub fn write(notes: &[(u8, u8, f32, f32)]) -> Vec<u8> {
    const TPB: f32 = 480.0;
    let mut ev: Vec<(u32, [u8; 3])> = Vec::new();
    for &(ch, pitch, at, len) in notes {
        ev.push(((at * TPB) as u32, [0x90 | ch, pitch, 100]));
        ev.push((((at + len) * TPB) as u32, [0x80 | ch, pitch, 0]));
    }
    ev.sort_by_key(|e| (e.0, e.1[0] & 0xf0));
    let mut t = Vec::new();
    let mut last = 0;
    for (tick, m) in ev {
        let mut d = tick - last;
        last = tick;
        let mut var = vec![(d & 0x7f) as u8];
        while d >= 0x80 {
            d >>= 7;
            var.push((d & 0x7f) as u8 | 0x80);
        }
        var.reverse();
        t.extend(var);
        t.extend(m);
    }
    t.extend([0, 0xff, 0x2f, 0]);
    let mut out = b"MThd\0\0\0\x06\0\0\0\x01\x01\xe0MTrk".to_vec();
    out.extend((t.len() as u32).to_be_bytes());
    out.extend(t);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_come_back_in_seconds_and_broken_files_are_refused_without_a_panic() {
        let bytes = write(&[(0, 60, 0.0, 1.0), (9, 36, 1.0, 0.5)]);
        let s = parse(&bytes).unwrap();
        assert_eq!(s.notes.len(), 2);
        assert_eq!((s.notes[0].pitch, s.notes[0].at, s.notes[0].len), (60, 0.0, 0.5));
        assert!((s.seconds - 0.75).abs() < 1e-3);
        for n in 0..bytes.len() {
            let _ = parse(&bytes[..n]);
        }
        for i in 0..bytes.len() {
            for v in [0u8, 0x7f, 0x80, 0xff] {
                let mut b = bytes.clone();
                b[i] = v;
                let _ = parse(&b);
            }
        }
        assert!(parse(b"ID3 an mp3").is_err());
        assert!(parse(&vec![0; MAX_BYTES + 1]).is_err());
    }
}
