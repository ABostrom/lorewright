//! The language model: a table with a list of numbers for each of some 63,000 pieces of words, made so
//! that pieces used alike have like numbers. A text's meaning is the average of its pieces'. There is no
//! network to run, so it is quick enough for a sandbox. `model/make.py` writes the file.

use std::collections::HashMap;

use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

const MAGIC: &[u8] = b"LWMEAN1\n";
/// As the model's own tokeniser has it: a longer word is no word.
const LONGEST: usize = 100;

pub struct Model<'a> {
    pub dims: usize,
    pieces: HashMap<&'a str, usize>,
    /// What each row was divided by to fit in bytes.
    scales: Vec<f32>,
    rows: &'a [u8],
}

impl<'a> Model<'a> {
    /// The file: the magic word, how many rows and numbers in a row (u32), a scale for each row (f32),
    /// the rows (i8), then the pieces, one per line. Little-endian.
    pub fn read(file: &'a [u8]) -> Result<Model<'a>, String> {
        let bad = || "the model file is damaged".to_string();
        let rest = file.strip_prefix(MAGIC).ok_or_else(bad)?;
        let (count, rest) = rest.split_first_chunk().ok_or_else(bad)?;
        let (dims, rest) = rest.split_first_chunk().ok_or_else(bad)?;
        let (count, dims) = (
            u32::from_le_bytes(*count) as usize,
            u32::from_le_bytes(*dims) as usize,
        );
        let (scales, rest) = rest.split_at_checked(count * 4).ok_or_else(bad)?;
        let (rows, pieces) = rest.split_at_checked(count * dims).ok_or_else(bad)?;
        let pieces: HashMap<&str, usize> = std::str::from_utf8(pieces)
            .map_err(|_| bad())?
            .lines()
            .enumerate()
            .map(|(i, p)| (p, i))
            .collect();
        if pieces.len() != count || dims == 0 {
            return Err(bad());
        }
        let scales = scales
            .as_chunks()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b))
            .collect();
        Ok(Model {
            dims,
            pieces,
            scales,
            rows,
        })
    }

    /// What a text means, as a direction: a list of numbers of length 1. All zero when it has no word
    /// the model knows.
    pub fn meaning(&self, text: &str) -> Vec<f32> {
        let mut sum = vec![0f32; self.dims];
        for word in words(text) {
            self.pieces_of(&word, |piece| {
                let row = &self.rows[piece * self.dims..][..self.dims];
                let scale = self.scales[piece];
                for (s, r) in sum.iter_mut().zip(row) {
                    *s += *r as i8 as f32 * scale;
                }
            });
        }
        to_length_one(&mut sum);
        sum
    }

    /// The longest piece the word starts with, then the longest the rest starts with, and so on. A
    /// word that can't be made of pieces has none.
    fn pieces_of(&self, word: &str, mut each: impl FnMut(usize)) {
        if word.chars().count() > LONGEST {
            return;
        }
        let mut found = Vec::new();
        let mut from = 0;
        let mut key = String::new();
        while from < word.len() {
            let mut end = word.len();
            let piece = loop {
                key.clear();
                if from > 0 {
                    key.push_str("##");
                }
                key.push_str(&word[from..end]);
                if let Some(p) = self.pieces.get(key.as_str()) {
                    break *p;
                }
                match word[from..end].char_indices().next_back() {
                    Some((i, _)) if i > 0 => end = from + i,
                    _ => return,
                }
            };
            found.push(piece);
            from = end;
        }
        found.into_iter().for_each(&mut each);
    }
}

/// How alike two meanings are: 1 the same, 0 nothing in common.
pub fn alike(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

pub fn to_length_one(v: &mut [f32]) {
    let length = alike(v, v).sqrt();
    if length > 0. {
        v.iter_mut().for_each(|x| *x /= length);
    }
}

/// A text's words in lower case without accents, each mark of punctuation a word of its own.
pub fn words(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut word = String::new();
    for c in text.nfd().filter(|c| !is_combining_mark(*c)) {
        if c.is_alphanumeric() {
            word.extend(c.to_lowercase());
            continue;
        }
        if !word.is_empty() {
            out.push(std::mem::take(&mut word));
        }
        if !c.is_whitespace() && !c.is_control() {
            out.push(c.into());
        }
    }
    if !word.is_empty() {
        out.push(word);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(rows: &[(&str, [i8; 2])]) -> Vec<u8> {
        let mut out = MAGIC.to_vec();
        out.extend((rows.len() as u32).to_le_bytes());
        out.extend(2u32.to_le_bytes());
        rows.iter().for_each(|_| out.extend(0.5f32.to_le_bytes()));
        rows.iter().for_each(|r| out.extend(r.1.map(|x| x as u8)));
        let names: Vec<&str> = rows.iter().map(|r| r.0).collect();
        out.extend(names.join("\n").as_bytes());
        out
    }

    #[test]
    fn a_word_is_made_of_the_longest_pieces() {
        let file = file(&[("king", [3, 4]), ("##dom", [0, -4]), ("k", [9, 9]), (",", [0, 0])]);
        let model = Model::read(&file).unwrap();
        assert_eq!(model.meaning("King"), [0.6, 0.8]);
        assert_eq!(model.meaning("KINGDOM,"), [1., 0.], "3, 4 and 0, -4");
        assert_eq!(
            model.meaning("kingship"),
            [0., 0.],
            "no pieces for the rest of it"
        );
    }

    #[test]
    fn a_damaged_file_is_refused() {
        let whole = file(&[("a", [1, 1]), ("b", [1, 1])]);
        assert!(Model::read(&whole).is_ok());
        for cut in [0, 4, 12, 20, 26, whole.len() - 2] {
            assert!(Model::read(&whole[..cut]).is_err(), "cut at {cut}");
        }
    }

    #[test]
    fn words_lose_case_and_accents() {
        assert_eq!(words("The Émir's  gate"), ["the", "emir", "'", "s", "gate"]);
    }
}
