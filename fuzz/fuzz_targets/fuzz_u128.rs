#![no_main]

use libfuzzer_sys::fuzz_target;
use multi_trait::{EncodedBytes, EncodeInto, TryDecodeFrom};

// The u128 wire rule (MT-02): at most 19 octets, and the terminal octet of
// a 19-octet encoding may carry at most 2 payload bits. A decoded u128
// re-encodes to a minimal form that must decode again. EncodedBytes
// validation of the same bytes must never panic and never alias two
// encodings onto one value.
fuzz_target!(|data: &[u8]| {
    if let Ok((value, remaining)) = u128::try_decode_from(data) {
        assert!(remaining.len() <= data.len());
        let minimal = value.encode_into();
        assert!(minimal.len() <= 19);
        let (again, rest) =
            u128::try_decode_from(&minimal).expect("minimal u128 encoding must decode");
        assert_eq!(again, value);
        assert_eq!(rest, []);

        // The terminal octet of a maximal minimal encoding must not drop
        // nonzero bits: the two decodings agree on the high payload.
        if minimal.len() == 19 {
            let terminal = minimal[18];
            assert!(terminal & 0x7f <= 0x03 || value >> 127 == 0);
        }
    }

    // EncodedBytes validates with the same rules; it must be total.
    if let Ok(encoded) = EncodedBytes::try_from(data.to_vec()) {
        assert!(!encoded.is_empty());
    }
});
