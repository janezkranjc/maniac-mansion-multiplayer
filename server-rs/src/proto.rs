//! Wire formats: what goes to the browser and what goes to the engine.

pub const WIDTH: usize = 320;
pub const HEIGHT: usize = 200;
pub const FRAME_BYTES: usize = WIDTH * HEIGHT;
pub const MAX_SAY: usize = 160;

// Server -> browser message types (first byte of a binary message).
pub const MSG_FRAME: u8 = 1;
pub const MSG_PALETTE: u8 = 2;
pub const MSG_LOBBY: u8 = 3;
pub const MSG_AUDIO: u8 = 4;
/// Pictures of rooms for the map: [count] then, for each,
/// [room][width u16][height u16][length u32][PackBits pixels].
pub const MSG_ROOMS: u8 = 5;

/// Player number the engine uses for the kid selection screen.
pub const LOBBY_FRAME: u8 = 255;

/// Nurse Edna, whom one player may be in an Edna mode game.
pub const EDNA: u8 = 10;

pub const KIDS: [(u8, &str); 7] = [
    (3, "Dave"),
    (1, "Syd"),
    (2, "Razor"),
    (4, "Michael"),
    (5, "Bernard"),
    (6, "Wendy"),
    (7, "Jeff"),
];

/// Keys the browser may send on to the game: full stop and letters.
/// (No escape: cutscenes are watched by everybody and cannot be skipped.)
pub fn key_allowed(code: u8) -> bool {
    code == 46 || (97..=122).contains(&code)
}

/// Plain printable ASCII only, single spaces, no '@' (it means something to
/// the engine), at most MAX_SAY characters, swear words hidden.
pub fn clean_say(text: &str) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::with_capacity(MAX_SAY);
    let mut space = true; // also trims the start
    for ch in text.chars().take(4 * MAX_SAY) {
        let ch = plain_letter(ch);
        let c = if (' '..='~').contains(&ch) && ch != '@' { ch as u8 } else { b' ' };
        if c == b' ' {
            if !space {
                out.push(b' ');
            }
            space = true;
        } else {
            out.push(c);
            space = false;
        }
        if out.len() >= MAX_SAY {
            break;
        }
    }
    while out.last() == Some(&b' ') {
        out.pop();
    }
    crate::profanity::censor(&out)
}

/// A game's password: as typed, without spaces around it, at most 32
/// characters. None when there is none.
pub fn clean_password(text: &str) -> Option<String> {
    let pw: String = text.trim().chars().filter(|c| !c.is_control()).take(32).collect();
    if pw.is_empty() {
        None
    } else {
        Some(pw)
    }
}

/// The game's font has no accented letters: write them without the accent.
fn plain_letter(ch: char) -> char {
    const FROM: &str = "čćšžđČĆŠŽĐáàâäãåéèêëíìîïóòôöõúùûüýÿñçÁÀÂÄÃÅÉÈÊËÍÌÎÏÓÒÔÖÕÚÙÛÜÝÑÇ";
    const TO: &str = "ccszdCCSZDaaaaaaeeeeiiiiooooouuuuyyncAAAAAAEEEEIIIIOOOOOUUUUYNC";
    match FROM.chars().position(|c| c == ch) {
        Some(i) => TO.chars().nth(i).unwrap_or(' '),
        None => ch,
    }
}

/// A name for a game: printable ASCII, single spaces, at most 24 characters,
/// swear words hidden.
pub fn clean_name(text: &str) -> String {
    let bytes = clean_say(text);
    let mut name: String = bytes.iter().take(24).map(|&b| b as char).collect();
    name = name.trim().to_string();
    if name.is_empty() {
        name = "A game".to_string();
    }
    name
}

/// A frame as a list of changed runs relative to the previous frame the same
/// browser received: `[skip u16][count u16][count bytes] ...`. Returns None
/// when nothing changed.
pub fn delta_runs(frame: &[u8], prev: Option<&[u8]>) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(4096);
    let put16 = |out: &mut Vec<u8>, v: usize| out.extend_from_slice(&(v as u16).to_le_bytes());

    match prev {
        None => {
            let mut pos = 0;
            while pos < FRAME_BYTES {
                let n = (FRAME_BYTES - pos).min(0xFFFF);
                put16(&mut out, 0);
                put16(&mut out, n);
                out.extend_from_slice(&frame[pos..pos + n]);
                pos += n;
            }
        }
        Some(prev) => {
            let mut pos = 0;
            let mut last = 0;
            while pos < FRAME_BYTES {
                if frame[pos] == prev[pos] {
                    pos += 1;
                    continue;
                }
                // Extend the run over short unchanged gaps; a run header costs 4 bytes.
                let mut end = pos + 1;
                let mut same = 0;
                while end < FRAME_BYTES && same < 8 && end - pos < 0xFFFF {
                    if frame[end] == prev[end] {
                        same += 1;
                    } else {
                        same = 0;
                    }
                    end += 1;
                }
                end -= same;
                let mut skip = pos - last;
                while skip > 0xFFFF {
                    put16(&mut out, 0xFFFF);
                    put16(&mut out, 0);
                    skip -= 0xFFFF;
                }
                put16(&mut out, skip);
                put16(&mut out, end - pos);
                out.extend_from_slice(&frame[pos..end]);
                pos = end;
                last = end;
            }
            if out.is_empty() {
                return None;
            }
        }
    }
    Some(out)
}

/// PackBits run-length coding. Control byte n: 0..=127 copies the next n+1
/// bytes; 129..=255 repeats the next byte 257-n times. The game's pictures
/// are mostly flat colour, so this does well without real compression.
pub fn pack_bits(data: &[u8], out: &mut Vec<u8>) {
    let n = data.len();
    let mut i = 0;
    while i < n {
        // Length of the run starting here.
        let mut run = 1;
        while i + run < n && run < 128 && data[i + run] == data[i] {
            run += 1;
        }
        if run >= 3 {
            out.push((257 - run) as u8);
            out.push(data[i]);
            i += run;
            continue;
        }
        // Literals up to the next run of three or more.
        let start = i;
        while i < n && i - start < 128 {
            if i + 2 < n && data[i] == data[i + 1] && data[i] == data[i + 2] {
                break;
            }
            i += 1;
        }
        out.push((i - start - 1) as u8);
        out.extend_from_slice(&data[start..i]);
    }
}

/// A complete frame message for the browser, or None if nothing changed.
pub fn frame_message(frame: &[u8], prev: Option<&[u8]>, cursor: u8, room: u8, cursor_changed: bool) -> Option<Vec<u8>> {
    let runs = delta_runs(frame, prev);
    if runs.is_none() && !cursor_changed {
        return None;
    }
    let runs = runs.unwrap_or_default();
    let mut out = Vec::with_capacity(4 + runs.len() / 2 + 16);
    out.push(MSG_FRAME);
    out.push(cursor);
    out.push(room);
    out.push(if prev.is_none() { 1 } else { 0 }); // 1 = key frame
    pack_bits(&runs, &mut out);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unpack(data: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut i = 0;
        while i < data.len() {
            let c = data[i] as usize;
            i += 1;
            if c < 128 {
                out.extend_from_slice(&data[i..i + c + 1]);
                i += c + 1;
            } else if c > 128 {
                out.extend(std::iter::repeat(data[i]).take(257 - c));
                i += 1;
            }
        }
        out
    }

    #[test]
    fn pack_bits_round_trips() {
        let mut data = Vec::new();
        for i in 0..5000u32 {
            let v = if i % 97 < 40 { 7 } else { (i * 31 % 251) as u8 };
            data.push(v);
        }
        data.extend(std::iter::repeat(0).take(1000));
        data.push(1);
        for sample in [&data[..], &[][..], &[5][..], &[5, 5][..], &[5, 5, 5][..], &[1, 2, 3][..]] {
            let mut packed = Vec::new();
            pack_bits(sample, &mut packed);
            assert_eq!(unpack(&packed), sample);
        }
    }

    #[test]
    fn delta_applies() {
        let mut prev = vec![0u8; FRAME_BYTES];
        for (i, p) in prev.iter_mut().enumerate() {
            *p = (i % 13) as u8;
        }
        let mut next = prev.clone();
        next[5] = 200;
        next[6] = 201;
        next[40000] = 9;
        next[FRAME_BYTES - 1] = 77;
        let runs = delta_runs(&next, Some(&prev)).unwrap();
        let mut got = prev.clone();
        let (mut pos, mut i) = (0usize, 0usize);
        while i + 4 <= runs.len() {
            pos += u16::from_le_bytes([runs[i], runs[i + 1]]) as usize;
            let n = u16::from_le_bytes([runs[i + 2], runs[i + 3]]) as usize;
            i += 4;
            got[pos..pos + n].copy_from_slice(&runs[i..i + n]);
            pos += n;
            i += n;
        }
        assert_eq!(got, next);
        assert!(delta_runs(&next, Some(&next)).is_none());
    }

    #[test]
    fn say_is_cleaned() {
        assert_eq!(clean_say("  hi\u{0}\u{1}@@ there\n\r "), b"hi there".to_vec());
        assert_eq!(clean_say(&"x".repeat(900)).len(), MAX_SAY);
        assert!(clean_say("\u{fe}\u{7f}\u{2603}").is_empty());
        assert_eq!(clean_name("<b>My   game</b> with a very long name indeed"), "<b>My game</b> with a ve");
        assert_eq!(clean_name("@@"), "A game");
        assert_eq!(clean_password("  "), None);
        assert_eq!(clean_password(" Tentacle 2! "), Some("Tentacle 2!".to_string()));
        assert_eq!(clean_password(&"x".repeat(50)).unwrap().len(), 32);
        assert_eq!(clean_name("Shit happens"), "#$&* happens");
        assert_eq!(clean_say("oh fuck!"), b"oh #$&*!".to_vec());
        assert_eq!(clean_say("Živjo, čaša šalice Đurđa"), b"Zivjo, casa salice Durda".to_vec());
        assert_eq!(clean_say("ti pička"), b"ti #$&*!".to_vec());
    }

    #[test]
    fn keys() {
        assert!(key_allowed(b'.') && key_allowed(b'a') && key_allowed(b'z'));
        assert!(!key_allowed(27) && !key_allowed(b'A') && !key_allowed(0));
    }
}
