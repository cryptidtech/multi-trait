// SPDX-License-Identifier: Apache-2.0
//! Security-audit behavior tests for plan 0005 phase 2 (multi-trait).
//!
//! Findings covered:
//!
//! - **MT-01** (Low): `bool` decode accepted any non-zero value. The
//!   decoder rejects every varint value other than 0 or 1.
//! - **XC-03** (Low): the varuint wire maximum was not enforced. The
//!   decoders now reject any `u64`, `usize`, or smaller-width encoding
//!   longer than 9 octets. The wire spec says: "Implementations MUST
//!   restrict varuints to a maximum of 9 bytes (63 bits) to prevent
//!   denial-of-service attacks involving arbitrarily large encoded
//!   integers" (provenance-specifications e2f7bb1,
//!   `specifications/varuint.md:149`).
//! - **MT-02** (new, Low): a terminal octet of a maximum-length `u128`
//!   varint silently dropped its surplus bits. `u128` decoding now caps
//!   at 19 octets and rejects any terminal octet whose upper bits do not
//!   fit in 128.
//!
//! The secure behavior is asserted here. A test that fails on the base
//! commit proves the finding; each test must pass after the fix.

use multi_trait::{EncodeInto, EncodedBytes, Error, TryDecodeFrom};

/// The 10-octet wire encoding of 2^63: nine continuation octets, one
/// terminal payload bit. The wire maximum is 9 octets.
const TEN_OCTET_2POW63: [u8; 10] = [0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x01];

/// A 10-octet encoding whose terminal octet carries a large payload; a
/// second malleable shape the 9-octet cap removes.
const TEN_OCTET_HIGH_TERMINAL: [u8; 10] =
    [0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x41];

/// The minimal 9-octet encoding of 2^63 - 1, the largest value the wire
/// rule lets a `u64`-and-smaller varint carry.
const NINE_OCTET_MAX: [u8; 9] = [0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x7f];

/// The minimal 19-octet encoding of `u128::MAX` (18 continuation octets,
/// then terminal octet 0x03 for bits 126 and 127).
const U128_MAX_ENCODING: [u8; 19] = [
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
    0xff, 0xff, 0x03,
];

/// A 19-octet `u128` encoding whose terminal octet carries all 7 payload
/// bits (0x7f). Only the low 2 bits fit in `u128`; the rest dropped in
/// silence before the fix.
const U128_TRUNCATING_ENCODING: [u8; 19] = [
    0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80,
    0x80, 0x80, 0x7f,
];

/// A 20-octet `u128` encoding. Longest accepted `u128` form is 19 octets.
const U128_TWENTY_OCTETS: [u8; 20] = [
    0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80,
    0x80, 0x80, 0x80, 0x01,
];

// ------------------------------------------------------------------------
// MT-01: strict bool wire values
// ------------------------------------------------------------------------

#[test]
fn mt01_bool_zero_and_one_still_decode() {
    let (value, rest) = bool::try_decode_from(&[0x00]).unwrap();
    assert!(!value, "0 must decode as false");
    assert_eq!(rest, []);

    let (value, rest) = bool::try_decode_from(&[0x01]).unwrap();
    assert!(value, "1 must decode as true");
    assert_eq!(rest, []);
}

#[test]
fn mt01_bool_rejects_nonzero_octet() {
    // Base behavior: `bool::try_decode_from(&[0x02])` returned Ok(true).
    assert!(
        bool::try_decode_from(&[0x02]).is_err(),
        "varint value 2 is a boolean on no wire format and must be rejected"
    );
}

#[test]
fn mt01_bool_rejects_wide_nonzero_varint() {
    // A two-octet non-minimal shape whose masked value is not 0 or 1.
    // Base behavior: Ok(true).
    assert!(
        bool::try_decode_from(&[0xff, 0x01]).is_err(),
        "a varint that is not 0 or 1 must not decode as a bool"
    );
    assert!(
        bool::try_decode_from(&[0x81, 0x01]).is_err(),
        "a 129 varint must not decode as a bool"
    );
}

#[test]
fn mt01_bool_roundtrip_still_holds() {
    for value in [true, false] {
        let encoded = value.encode_into();
        let (decoded, rest) = bool::try_decode_from(&encoded).unwrap();
        assert_eq!(decoded, value);
        assert_eq!(rest, []);
    }
}

// ------------------------------------------------------------------------
// XC-03: 9-octet varuint maximum for u64, usize, and smaller
// ------------------------------------------------------------------------

#[test]
fn xc03_u64_rejects_ten_octet_encoding() {
    // Base behavior: Ok(2^63).
    assert!(
        u64::try_decode_from(&TEN_OCTET_2POW63).is_err(),
        "a 10-octet u64 varint exceeds the 9-octet wire maximum"
    );
}

#[test]
fn xc03_usize_rejects_ten_octet_encoding() {
    // Base behavior: Ok(2^63).
    assert!(
        usize::try_decode_from(&TEN_OCTET_2POW63).is_err(),
        "a 10-octet usize varint exceeds the 9-octet wire maximum"
    );
}

#[test]
fn xc03_u64_max_wire_encoding_rejected() {
    // u64::MAX encodes to 10 octets; that shape is no longer decodable.
    let encoded = u64::MAX.encode_into();
    assert_eq!(encoded.len(), 10, "u64::MAX still encodes to 10 octets");
    assert!(
        u64::try_decode_from(&encoded).is_err(),
        "the 10-octet wire form of u64::MAX exceeds the 9-octet maximum"
    );
}

#[test]
fn xc03_u64_max_malleable_terminal_rejected() {
    // Ten octets with a high terminal payload decode to the same value as
    // TEN_OCTET_2POW63 after truncation. Base behavior: Ok(2^63).
    assert!(
        u64::try_decode_from(&TEN_OCTET_HIGH_TERMINAL).is_err(),
        "a 10-octet encoding with a truncating terminal must be rejected"
    );
}

#[test]
fn xc03_u64_nine_octet_max_value_ok() {
    // The largest decodable u64 wire value: 2^63 - 1 in 9 octets.
    let (value, rest) = u64::try_decode_from(&NINE_OCTET_MAX).unwrap();
    assert_eq!(value, (1u64 << 63) - 1);
    assert_eq!(rest, []);
}

#[test]
fn xc03_cap_counts_varint_octets_not_input_length() {
    // Trailing bytes belong to the next value; the cap applies to the
    // varint itself.
    let mut with_trailing = NINE_OCTET_MAX.to_vec();
    with_trailing.push(0xaa);
    let (value, rest) = u64::try_decode_from(&with_trailing).unwrap();
    assert_eq!(value, (1u64 << 63) - 1);
    assert_eq!(rest, &[0xaa]);
}

#[test]
fn xc03_minimal_encoding_check_retained() {
    // The unsigned-varint minimal-encoding rule must survive the cap: an
    // encoding that pads with a trailing zero octet is not minimal.
    // Base behavior: Err(NotMinimal).
    assert!(u64::try_decode_from(&[0x81, 0x00]).is_err());
    assert!(u64::try_decode_from(&[0x81, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x00]).is_err());
}

#[test]
fn xc03_smaller_widths_unaffected() {
    // The narrower types keep their round-trips at full range: their
    // minimal encodings are at most 5 octets, under the 9-octet cap.
    let encoded8 = 255u8.encode_into();
    let (v8, rest) = u8::try_decode_from(&encoded8).unwrap();
    assert_eq!(v8, 255);
    assert_eq!(rest, []);
    let encoded16 = 65535u16.encode_into();
    let (v16, rest) = u16::try_decode_from(&encoded16).unwrap();
    assert_eq!(v16, 65535);
    assert_eq!(rest, []);
    let encoded32 = u32::MAX.encode_into();
    let (v32, rest) = u32::try_decode_from(&encoded32).unwrap();
    assert_eq!(v32, u32::MAX);
    assert_eq!(rest, []);
}

#[test]
fn xc03_u64_below_wire_maximum_roundtrips() {
    for value in [
        0u64,
        1,
        127,
        128,
        65536,
        u64::from(u32::MAX),
        (1u64 << 63) - 1,
    ] {
        let encoded = value.encode_into();
        assert!(
            encoded.len() <= 9,
            "values below 2^63 encode within the 9-octet maximum"
        );
        let (decoded, rest) = u64::try_decode_from(&encoded).unwrap();
        assert_eq!(decoded, value, "roundtrip failed for {value}");
        assert_eq!(rest, []);
    }
}

// ------------------------------------------------------------------------
// MT-02: u128 rule (19-octet cap, terminal-octet value fit)
// ------------------------------------------------------------------------

#[test]
fn mt02_u128_truncating_terminal_rejected() {
    // Base behavior: Ok(3 * 2^126) for both U128_TRUNCATING_ENCODING and
    // the 0x03-terminal variant below - one value, two encodings.
    assert!(
        u128::try_decode_from(&U128_TRUNCATING_ENCODING).is_err(),
        "the 19-octet terminal 0x7f drops 5 nonzero bits and must be rejected"
    );
}

#[test]
fn mt02_u128_terminal_three_still_decodes() {
    // Terminal 0x03 at octet 19 maps onto bits 126 and 127, which fit.
    // This is the terminal octet the minimal u128::MAX encoding uses.
    let (value, rest) = u128::try_decode_from(&U128_MAX_ENCODING).unwrap();
    assert_eq!(value, u128::MAX);
    assert_eq!(rest, []);
}

#[test]
fn mt02_u128_eighteen_octets_keep_all_bits() {
    // 18 octets cover 126 value bits; every terminal payload at that
    // length fits in u128.
    let mut encoding = vec![0xff; 17];
    encoding.push(0x7f);
    let (value, rest) = u128::try_decode_from(&encoding).unwrap();
    assert_eq!(value, (1u128 << 126) - 1);
    assert_eq!(rest, []);
}

#[test]
fn mt02_u128_twenty_octets_rejected() {
    // Base behavior: Err(Overflow) from unsigned-varint.
    assert!(
        u128::try_decode_from(&U128_TWENTY_OCTETS).is_err(),
        "a 20-octet u128 varint exceeds the 19-octet maximum"
    );
}

#[test]
fn mt02_encoded_bytes_truncating_terminal_rejected() {
    // Base behavior: Ok.
    assert!(
        EncodedBytes::try_from(U128_TRUNCATING_ENCODING.to_vec()).is_err(),
        "EncodedBytes must reject a terminal octet that drops value bits"
    );
}

#[test]
fn mt02_encoded_bytes_u128_max_ok() {
    let encoded = EncodedBytes::try_from(U128_MAX_ENCODING.to_vec()).unwrap();
    assert_eq!(encoded.as_ref(), &U128_MAX_ENCODING);
}

#[test]
fn mt02_encoded_bytes_ten_octets_still_valid() {
    // The u128-form rule caps EncodedBytes at 19 octets, so the 10-octet
    // encoding of 2^63 stays a valid "any varint" value.
    let encoded = EncodedBytes::try_from(TEN_OCTET_2POW63.to_vec()).unwrap();
    assert_eq!(encoded.len(), 10);
}

#[test]
fn mt02_encoded_bytes_twenty_octets_rejected() {
    assert!(
        EncodedBytes::try_from(U128_TWENTY_OCTETS.to_vec()).is_err(),
        "EncodedBytes must reject encodings past 19 octets"
    );
}

proptest::proptest! {
    /// The cap must never reject a minimal u128 encoding: minimal
    /// encodings are at most 19 octets and their terminal octet carries
    /// at most 2 payload bits at that length.
    #[test]
    fn mt02_minimal_u128_encodings_roundtrip(value: u128) {
        let encoded = value.encode_into();
        proptest::prop_assert!(encoded.len() <= 19);
        proptest::prop_assert!(u128::try_decode_from(&encoded).is_ok(), "minimal encoding of {value} must decode");
    }
}

// ------------------------------------------------------------------------
// Structured error variants (the public surface of the fixes)
// ------------------------------------------------------------------------

#[test]
fn mt01_bool_error_variant_is_structured() {
    match bool::try_decode_from(&[0x02]) {
        Err(Error::InvalidBool { value }) => assert_eq!(value, 2),
        other => panic!("expected Error::InvalidBool, got {other:?}"),
    }
}

#[test]
fn xc03_u64_length_error_variant_is_structured() {
    match u64::try_decode_from(&TEN_OCTET_2POW63) {
        Err(Error::VarintTooLong {
            max_octets,
            actual_octets,
        }) => {
            assert_eq!(max_octets, 9);
            assert_eq!(actual_octets, 10);
        }
        other => panic!("expected Error::VarintTooLong, got {other:?}"),
    }
}

#[test]
fn mt02_u128_truncation_error_variant_is_structured() {
    match u128::try_decode_from(&U128_TRUNCATING_ENCODING) {
        Err(Error::VarintTerminalTruncation { terminal }) => {
            assert_eq!(terminal, 0x7f);
        }
        other => panic!("expected Error::VarintTerminalTruncation, got {other:?}"),
    }
}
