#![no_main]

use libfuzzer_sys::fuzz_target;
use multi_trait::{EncodeInto, TryDecodeFrom};

// The strict bool wire rule (MT-01): only the varint 0 and 1 decode. The
// decoder must either return one of those values or a structured error,
// never a panic.
fuzz_target!(|data: &[u8]| {
    if let Ok((value, remaining)) = bool::try_decode_from(data) {
        assert!(remaining.len() <= data.len());
        // A decoded bool re-encodes to its minimal form and decodes back.
        let minimal = value.encode_into();
        let (again, rest) = bool::try_decode_from(&minimal).expect("bool minimal re-encode");
        assert_eq!(again, value);
        assert_eq!(rest, []);
    }
});
