//! Long lists of numbers as one value of bytes for serde (`#[serde(with =
//! "emb_geom::packed")]`): the messages between a page and its worker (ADR
//! 0391) have the pixels of surfaces and the bytes of font files, and a list
//! of single numbers is slow there. The numbers come back to the bit.

use serde::de::{Deserializer, Error, SeqAccess, Visitor};

/// A number, or a few numbers, with a fixed size in bytes.
pub trait Plain: Copy {
    const SIZE: usize;

    fn put(self, out: &mut Vec<u8>);

    /// The value of `SIZE` bytes.
    fn get(bytes: &[u8]) -> Self;
}

impl Plain for u8 {
    const SIZE: usize = 1;

    fn put(self, out: &mut Vec<u8>) {
        out.push(self);
    }

    fn get(bytes: &[u8]) -> Self {
        bytes[0]
    }
}

impl Plain for i8 {
    const SIZE: usize = 1;

    fn put(self, out: &mut Vec<u8>) {
        out.push(self.cast_unsigned());
    }

    fn get(bytes: &[u8]) -> Self {
        bytes[0].cast_signed()
    }
}

impl Plain for u16 {
    const SIZE: usize = 2;

    fn put(self, out: &mut Vec<u8>) {
        out.extend(self.to_le_bytes());
    }

    fn get(bytes: &[u8]) -> Self {
        u16::from_le_bytes([bytes[0], bytes[1]])
    }
}

impl Plain for f32 {
    const SIZE: usize = 4;

    fn put(self, out: &mut Vec<u8>) {
        out.extend(self.to_le_bytes());
    }

    fn get(bytes: &[u8]) -> Self {
        f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
    }
}

impl<T: Plain, const N: usize> Plain for [T; N] {
    const SIZE: usize = N * T::SIZE;

    fn put(self, out: &mut Vec<u8>) {
        for v in self {
            v.put(out);
        }
    }

    fn get(bytes: &[u8]) -> Self {
        std::array::from_fn(|i| T::get(&bytes[i * T::SIZE..]))
    }
}

pub fn serialize<T: Plain, S: serde::Serializer>(list: &[T], s: S) -> Result<S::Ok, S::Error> {
    let mut out = Vec::with_capacity(list.len() * T::SIZE);
    for v in list {
        v.put(&mut out);
    }
    s.serialize_bytes(&out)
}

pub fn deserialize<'de, T: Plain, D: Deserializer<'de>>(d: D) -> Result<Vec<T>, D::Error> {
    struct Bytes<T>(std::marker::PhantomData<T>);

    impl<'de, T: Plain> Visitor<'de> for Bytes<T> {
        type Value = Vec<T>;

        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("bytes")
        }

        fn visit_bytes<E: Error>(self, b: &[u8]) -> Result<Vec<T>, E> {
            if !b.len().is_multiple_of(T::SIZE) {
                return Err(E::invalid_length(b.len(), &self));
            }
            // (`as_chunks` cannot take the size of a type.)
            #[allow(clippy::chunks_exact_to_as_chunks)]
            Ok(b.chunks_exact(T::SIZE).map(T::get).collect())
        }

        // A format that writes bytes as a list (JSON).
        fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Vec<T>, A::Error> {
            let mut out: Vec<u8> = Vec::new();
            while let Some(b) = seq.next_element()? {
                out.push(b);
            }
            self.visit_bytes(&out)
        }
    }
    d.deserialize_bytes(Bytes(std::marker::PhantomData))
}

#[cfg(test)]
mod tests {
    #[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
    struct Pixels {
        #[serde(with = "crate::packed")]
        height: Vec<f32>,
        #[serde(with = "crate::packed")]
        normal: Vec<[i8; 3]>,
    }

    #[test]
    fn the_numbers_come_back_to_the_bit() {
        let p = Pixels {
            height: vec![0.1, -0.0, f32::MIN_POSITIVE, 1e30],
            normal: vec![[1, -2, 127], [-128, 0, 3]],
        };
        let text = serde_json::to_string(&p).unwrap();
        let back: Pixels = serde_json::from_str(&text).unwrap();
        assert_eq!(back, p);
        assert_eq!(back.height[1].to_bits(), p.height[1].to_bits());
        // Bytes that are not whole numbers.
        assert!(serde_json::from_str::<Pixels>(r#"{"height":[1,2,3],"normal":[]}"#).is_err());
    }
}
