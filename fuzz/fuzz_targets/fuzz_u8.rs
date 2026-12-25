#![no_main]

use libfuzzer_sys::fuzz_target;
use multi_trait::{EncodeInto, TryDecodeFrom};

// Arbitrary bytes must decode in bounds or return an error, never panic.
// A successful decode re-encodes to the minimal form, which decodes back
// to the same value whenever the minimal form respects the 9-octet
// u64-family wire cap.
fuzz_target!(|data: &[u8]| {
    if let Ok((value, remaining)) = u8::try_decode_from(data) {
        assert!(remaining.len() <= data.len());
        let minimal = value.encode_into();
        if let Ok((again, rest)) = u8::try_decode_from(&minimal) {
            assert_eq!(again, value);
            assert_eq!(rest, []);
        }
    }
});
