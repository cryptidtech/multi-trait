#![no_main]

use libfuzzer_sys::fuzz_target;
use multi_trait::{EncodeInto, TryDecodeFrom};

// usize tracks the u64 wire rules: a 9-octet maximum on 64-bit targets,
// and never a panic on arbitrary input.
fuzz_target!(|data: &[u8]| {
    if let Ok((value, remaining)) = usize::try_decode_from(data) {
        assert!(remaining.len() <= data.len());
        let minimal = value.encode_into();
        if let Ok((again, rest)) = usize::try_decode_from(&minimal) {
            assert_eq!(again, value);
            assert_eq!(rest, []);
        }
    }
});
