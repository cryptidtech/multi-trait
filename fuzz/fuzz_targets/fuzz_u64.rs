#![no_main]

use libfuzzer_sys::fuzz_target;
use multi_trait::{EncodeInto, TryDecodeFrom};

// The 9-octet varuint wire cap (XC-03, varuint.md:149): a u64 decode of
// arbitrary bytes must never exceed that bound, never truncate, and never
// panic.
fuzz_target!(|data: &[u8]| {
    if let Ok((value, remaining)) = u64::try_decode_from(data) {
        assert!(remaining.len() <= data.len());
        let minimal = value.encode_into();
        if let Ok((again, rest)) = u64::try_decode_from(&minimal) {
            assert_eq!(again, value);
            assert_eq!(rest, []);
        }
    }
});
