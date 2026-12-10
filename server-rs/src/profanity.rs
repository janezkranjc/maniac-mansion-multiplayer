//! Swear words in what players type are shown as a row of symbols, the way
//! comics print them: "#$&*!". Only symbols the game's font can draw are
//! used ('%' would come out as dots).
//!
//! A word is caught however it is written: in capitals, with letters
//! doubled ("fuuuck"), with digits or symbols for letters ("sh1t", "$hit",
//! "f*ck") or spelt out one letter at a time ("f u c k").

/// Caught anywhere inside a word ("fucking", "bullshit").
const ROOTS: &[&str] = &[
    "fuck", "fuk", "shit", "cunt", "bitch", "whore", "slut", "wank", "twat", "bastard", "bollock",
    "asshole", "arsehole", "dumbass", "jackass", "dickhead", "cocksucker", "jizz", "dildo",
    "nigger", "nigga", "faggot", "fagot", "retard", "wetback",
    // Slovenian and the languages around it.
    "pizd", "kurac", "kurc", "kurb", "jebi", "jebe", "jebo", "jeba", "peder",
];

/// Caught only as a whole word (also with an "s" on the end), because they
/// sit inside harmless words: "class", "Dickens", "cocktail", "title".
const WORDS: &[&str] = &[
    "ass", "arse", "dick", "cock", "prick", "pussy", "tit", "tits", "titties", "cum", "piss",
    "asses", "fag", "dyke", "spic", "chink", "kike", "tranny", "fck", "picka", "picke", "picki", "picko",
];

const GRAWLIX: &[u8] = b"#$&*!";

/// Replace swear words in `text` (printable ASCII) with symbols of the same length.
pub fn censor(text: &[u8]) -> Vec<u8> {
    let tokens = tokenize(text);
    let mut hide = vec![false; text.len()];

    for t in &tokens {
        if is_profane(&text[t.0..t.1]) {
            hide[t.0..t.1].iter_mut().for_each(|h| *h = true);
        }
    }

    // A word spelt one letter at a time: "f u c k", "s.h.i.t".
    let mut i = 0;
    while i < tokens.len() {
        let mut j = i;
        while j < tokens.len()
            && tokens[j].1 - tokens[j].0 == 1
            && (j == i || text[tokens[j - 1].1..tokens[j].0].iter().all(|c| b" .-_,".contains(c)))
        {
            j += 1;
        }
        if j - i >= 3 {
            let joined: Vec<u8> = tokens[i..j].iter().map(|t| text[t.0]).collect();
            if is_profane(&joined) {
                hide[tokens[i].0..tokens[j - 1].1].iter_mut().for_each(|h| *h = true);
            }
        }
        i = j.max(i + 1);
    }

    let mut out = text.to_vec();
    let mut n = 0;
    for (k, c) in out.iter_mut().enumerate() {
        if hide[k] {
            *c = GRAWLIX[n % GRAWLIX.len()];
            n += 1;
        } else {
            n = 0;
        }
    }
    out
}

/// The spans of `text` that make up words. Symbols that stand for letters
/// belong to the word; a '!' or '?' at its end does not.
fn tokenize(text: &[u8]) -> Vec<(usize, usize)> {
    let in_word = |c: u8| c.is_ascii_alphanumeric() || b"$*!|+".contains(&c);
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < text.len() {
        if !in_word(text[i]) {
            i += 1;
            continue;
        }
        let start = i;
        while i < text.len() && in_word(text[i]) {
            i += 1;
        }
        let mut end = i;
        while end > start && b"!*".contains(&text[end - 1]) {
            end -= 1;
        }
        let mut s = start;
        while s < end && b"!*".contains(&text[s]) {
            s += 1;
        }
        if s < end {
            tokens.push((s, end));
        }
    }
    tokens
}

/// A letter and how many times in a row it is written. '*' stands for any letter.
type Run = (u8, usize);

fn runs(word: &[u8]) -> Vec<Run> {
    let mut out: Vec<Run> = Vec::new();
    for &c in word {
        let c = match c.to_ascii_lowercase() {
            b'0' => b'o',
            b'1' | b'!' | b'|' => b'i',
            b'3' => b'e',
            b'4' => b'a',
            b'5' | b'$' => b's',
            b'7' | b'+' => b't',
            c => c,
        };
        match out.last_mut() {
            Some(last) if last.0 == c && c != b'*' => last.1 += 1,
            _ => out.push((c, 1)),
        }
    }
    out
}

/// Whether `have` written from `at` on spells `want`, letters possibly doubled.
fn spells(have: &[Run], at: usize, want: &[Run]) -> bool {
    want.iter().enumerate().all(|(k, w)| {
        let h = have[at + k];
        h.0 == b'*' || (h.0 == w.0 && h.1 >= w.1)
    })
}

fn is_profane(word: &[u8]) -> bool {
    let have = runs(word);
    if have.iter().all(|r| r.0 == b'*') {
        return false;
    }
    for root in ROOTS {
        let want = runs(root.as_bytes());
        if have.len() >= want.len() && (0..=have.len() - want.len()).any(|at| spells(&have, at, &want)) {
            return true;
        }
    }
    for w in WORDS {
        let want = runs(w.as_bytes());
        let plural = have.len() == want.len() + 1 && have.last().map(|r| r.0) == Some(b's');
        if (have.len() == want.len() || plural) && spells(&have, 0, &want) {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(s: &str) -> String {
        String::from_utf8(censor(s.as_bytes())).unwrap()
    }

    #[test]
    fn swearing_is_hidden() {
        assert_eq!(c("fuck"), "#$&*");
        assert_eq!(c("oh shit!"), "oh #$&*!");
        assert_eq!(c("What the FUCK is this"), "What the #$&* is this");
        assert_eq!(c("fucking hell"), "#$&*!#$ hell");
        assert_eq!(c("bullshit"), "#$&*!#$&");
        assert_eq!(c("you ass"), "you #$&");
        assert_eq!(c("asses"), "#$&*!");
        assert_eq!(c("pizda"), "#$&*!");
        assert_eq!(c("jebemti"), "#$&*!#$");
    }

    #[test]
    fn disguises_are_seen_through() {
        for s in ["fuuuuck", "f*ck", "sh1t", "$hit", "5h!t", "FuCk", "a55", "f u c k", "s.h.i.t", "c-u-n-t"] {
            let out = c(s);
            assert!(out.bytes().all(|b| GRAWLIX.contains(&b) || b" .-".contains(&b)), "{} -> {}", s, out);
        }
    }

    #[test]
    fn harmless_words_stay() {
        for s in [
            "class", "pass the assistant", "Dickens", "cocktail", "title", "cumulative", "Niger",
            "niggle", "pickaxe", "pick a key", "as", "hello there", "Is it?", "a b c", "I! am! here!",
            "use the key on the door", "Purple Tentacle", "***", "Hi!!!",
        ] {
            assert_eq!(c(s), s);
        }
    }
}
