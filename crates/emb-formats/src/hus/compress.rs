//! The compression of HUS files (P33 Milestone 6, ADR 0335), our own code:
//! the inverse of the decompressor in `hus`.
//!
//! A stream is a list of blocks. A block has the number of its tokens, the
//! Huffman code lengths of the tokens (themselves with a Huffman code), the
//! code of the distances, and the tokens. The writer makes no
//! back-references: each byte is a token of its own, and the distances have
//! the shortest form (one value of 0 bits). So a file is a little larger
//! than one with back-references, and each part of it is simple.

/// The token of the end of a stream.
const END: usize = 510;
/// The number of token values: the bytes, the back-references and the end.
const TOKENS: usize = END + 1;
/// The number of values for the lengths of the token codes: three for
/// lengths of 0, and the lengths 1 to 16.
const LENGTHS: usize = 19;
/// The longest code: the decompressor looks at 16 bits.
const MAX_BITS: u32 = 16;
/// The most tokens of one block: the count has 16 bits.
const BLOCK: usize = 60_000;

#[derive(Default)]
struct Bits {
    out: Vec<u8>,
    used: u32,
}

impl Bits {
    /// The lowest `n` bits of `v`, the highest of them first.
    fn push(&mut self, v: u32, n: u32) {
        for i in (0..n).rev() {
            if self.used.is_multiple_of(8) {
                self.out.push(0);
            }
            if (v >> i) & 1 == 1
                && let Some(b) = self.out.last_mut()
            {
                *b |= 0x80 >> (self.used % 8);
            }
            self.used += 1;
        }
    }
}

/// The code length of each value for the counts `counts`: 0 for a value
/// that is not there, at most [`MAX_BITS`]. With one value only, its length
/// is 1.
fn code_lengths(counts: &[u32]) -> Vec<u32> {
    let mut weights: Vec<u32> = counts.to_vec();
    loop {
        // (weight, values of this branch); the two lightest branches join.
        let mut lengths = vec![0u32; counts.len()];
        let mut branches: Vec<(u64, Vec<usize>)> = (weights.iter().enumerate())
            .filter(|(_, w)| **w > 0)
            .map(|(i, w)| (u64::from(*w), vec![i]))
            .collect();
        if let [(_, only)] = &branches[..] {
            lengths[only[0]] = 1;
            return lengths;
        }
        while branches.len() > 1 {
            // The heaviest first, so the lightest are at the end. Equal
            // ones by their first value: the same file each time.
            branches.sort_by(|a, b| b.0.cmp(&a.0).then(b.1[0].cmp(&a.1[0])));
            let (Some(a), Some(b)) = (branches.pop(), branches.pop()) else {
                break;
            };
            let mut values = a.1;
            values.extend(b.1);
            for v in &values {
                lengths[*v] += 1;
            }
            branches.push((a.0 + b.0, values));
        }
        if lengths.iter().all(|l| *l <= MAX_BITS) {
            return lengths;
        }
        // Flatter counts give shorter codes.
        for w in weights.iter_mut().filter(|w| **w > 0) {
            *w = (*w).div_ceil(2);
        }
    }
}

/// The code of each value: the shortest codes first, the lowest value first
/// for one length (as the table of the decompressor).
fn codes(lengths: &[u32]) -> Vec<u32> {
    let mut out = vec![0; lengths.len()];
    let mut next = 0u32;
    for bits in 1..=MAX_BITS {
        next <<= 1;
        for (i, _) in lengths.iter().enumerate().filter(|(_, l)| **l == bits) {
            out[i] = next;
            next += 1;
        }
    }
    out
}

/// A length of 0 to 20: three bits, and above 6 a 1 bit for each more, then
/// a 0 bit.
fn push_length(b: &mut Bits, l: u32) {
    if l < 7 {
        b.push(l, 3);
        return;
    }
    b.push(7, 3);
    for _ in 7..l {
        b.push(1, 1);
    }
    b.push(0, 1);
}

/// The lengths of the token codes as the values of the length code, each
/// with its extra bits (value, bits).
fn length_values(lengths: &[u32]) -> Vec<(usize, u32, u32)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < lengths.len() {
        if lengths[i] > 0 {
            out.push((lengths[i] as usize + 2, 0, 0));
            i += 1;
            continue;
        }
        let zeros = lengths[i..].iter().take_while(|l| **l == 0).count();
        // 1 zero; 3 to 18 zeros; 20 to 531 zeros.
        let n = match zeros {
            0..=2 => {
                out.push((0, 0, 0));
                1
            }
            3..=19 => {
                let n = zeros.min(18);
                out.push((1, n as u32 - 3, 4));
                n
            }
            _ => {
                let n = zeros.min(531);
                out.push((2, n as u32 - 20, 9));
                n
            }
        };
        i += n;
    }
    out
}

fn push_block(b: &mut Bits, tokens: &[usize]) {
    let mut counts = vec![0u32; TOKENS];
    for t in tokens {
        counts[*t] += 1;
    }
    b.push(tokens.len() as u32, 16);
    let one = counts.iter().filter(|c| **c > 0).count() == 1;
    let lengths = code_lengths(&counts);
    let code = codes(&lengths);
    if one {
        // One value: a code of 0 bits.
        b.push(0, 5);
        b.push(0, 5);
        b.push(0, 9);
        b.push(tokens[0] as u32, 9);
    } else {
        let last = lengths.iter().rposition(|l| *l > 0).unwrap_or(0) + 1;
        let values = length_values(&lengths[..last]);
        let mut counts = vec![0u32; LENGTHS];
        for (v, _, _) in &values {
            counts[*v] += 1;
        }
        let of_length = code_lengths(&counts);
        let length_code = codes(&of_length);
        let n = of_length.iter().rposition(|l| *l > 0).unwrap_or(0) + 1;
        let single = counts.iter().filter(|c| **c > 0).count() == 1;
        if single {
            b.push(0, 5);
            b.push(n as u32 - 1, 5);
        } else {
            b.push(n as u32, 5);
            let mut i = 0;
            while i < n {
                // After the third length, two bits skip up to three zeros.
                if i == 3 {
                    let zeros = of_length[i..n].iter().take(3).take_while(|l| **l == 0).count();
                    b.push(zeros as u32, 2);
                    i += zeros;
                }
                push_length(b, of_length[i]);
                i += 1;
            }
        }
        b.push(last as u32, 9);
        for (v, extra, bits) in values {
            if !single {
                b.push(length_code[v], of_length[v]);
            }
            b.push(extra, bits);
        }
    }
    // The distances: one value of 0 bits.
    b.push(0, 5);
    b.push(0, 5);
    if !one {
        for t in tokens {
            b.push(code[*t], lengths[*t]);
        }
    }
}

/// The stream of `data`.
pub(crate) fn compress(data: &[u8]) -> Vec<u8> {
    let mut tokens: Vec<usize> = data.iter().map(|b| usize::from(*b)).collect();
    tokens.push(END);
    let mut b = Bits::default();
    for block in tokens.chunks(BLOCK) {
        push_block(&mut b, block);
    }
    b.out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hus::expand;

    fn random(n: usize, seed: u32, f: impl Fn(u32) -> u8) -> Vec<u8> {
        let mut s = seed;
        (0..n)
            .map(|_| {
                s = s.wrapping_mul(1_103_515_245).wrapping_add(12345);
                f(s >> 16)
            })
            .collect()
    }

    #[test]
    fn each_stream_comes_back() {
        let mut all = vec![vec![], vec![7], vec![0x80; 5000], vec![0, 255], (0..=255).collect()];
        for (k, n) in [1usize, 2, 19, 300, 5000, 59_999, 60_000, 60_001, 200_000]
            .into_iter()
            .enumerate()
        {
            let k = k as u32;
            all.push(random(n, k + 1, |v| v as u8));
            // Small moves, as in a design, and a few large ones.
            all.push(random(n, k + 50, |v| (v % 7 * (v / 7 % 5)) as u8));
            all.push(random(n, k + 90, |v| if v % 97 == 0 { v as u8 } else { 0x80 }));
        }
        for data in all {
            let c = compress(&data);
            // The end code stops the read, with no help from the size.
            assert_eq!(expand(&c, data.len() + 1000), data, "{} bytes", data.len());
            assert_eq!(expand(&c, data.len()), data);
            assert!(c.len() <= data.len() + data.len() / 50 + 300);
        }
    }

    /// Counts as the Fibonacci numbers make the longest codes.
    #[test]
    fn no_code_is_longer_than_16_bits() {
        let mut counts = vec![1u32, 1];
        while counts.len() < 30 {
            counts.push(counts[counts.len() - 1] + counts[counts.len() - 2]);
        }
        let l = code_lengths(&counts);
        assert!(l.iter().all(|l| (1..=16).contains(l)), "{l:?}");
        let full: f64 = l.iter().map(|l| 0.5f64.powi(*l as i32)).sum();
        assert!((full - 1.0).abs() < 1e-12, "each code is used");
    }
}
