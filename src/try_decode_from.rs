// SPDX-License-Identifier: Apache-2.0
use crate::Error;
use unsigned_varint::decode;

/// The octet maximum for `u64`, `usize`, and every narrower unsigned type.
///
/// Seven payload bits per octet give 63 value bits at 9 octets. The varuint
/// specification: "Implementations MUST restrict varuints to a maximum of 9
/// bytes (63 bits) to prevent denial-of-service attacks involving
/// arbitrarily large encoded integers" (provenance-specifications,
/// `specifications/varuint.md:149`).
pub(crate) const MAX_VARINT_OCTETS_SMALL: usize = 9;

/// The octet maximum for `u128`.
///
/// 128 value bits need 19 octets (18 continuation octets at 7 payload bits
/// each, plus one terminal octet). This is the full-width extension of the
/// 9-octet rule and keeps the `u128::MAX` round-trip contract.
pub(crate) const MAX_VARINT_OCTETS_U128: usize = 19;

/// Trait for fallibly decoding values from byte slices.
///
/// This trait provides zero-copy parsing of varint-encoded values from byte slices,
/// returning both the decoded value and the remaining unconsumed bytes. This design
/// enables efficient sequential parsing of multiple values from a single buffer.
///
/// # Lifetime Parameter
///
/// The `'a` lifetime parameter ties the returned slice reference to the input buffer,
/// preventing dangling references and enabling zero-copy parsing.
///
/// # Error Handling
///
/// Decoding can fail for several reasons:
/// - Insufficient bytes in the input
/// - Invalid varint encoding
/// - Truncated data
///
/// Errors are returned as structured [`Error`] types with proper
/// source chains for debugging.
///
/// # Performance
///
/// Decoding is highly optimized:
/// - Zero allocations (returns slice references)
/// - No data copying
/// - Constant-time validation
///
/// # Thread Safety
///
/// This trait is `Send + Sync` safe. Implementations are stateless and can be
/// called concurrently from multiple threads.
///
/// # Examples
///
/// ## Basic Decoding
///
/// ```rust
/// use multi_trait::TryDecodeFrom;
///
/// // Decode a single value
/// let bytes = vec![42];
/// let (value, remaining) = u8::try_decode_from(&bytes).unwrap();
/// assert_eq!(value, 42);
/// assert!(remaining.is_empty());
/// ```
///
/// ## Sequential Decoding
///
/// ```rust
/// use multi_trait::TryDecodeFrom;
///
/// // Decode multiple values from one buffer
/// let bytes = vec![0x01, 0x02, 0x03];
/// let (first, rest) = u8::try_decode_from(&bytes).unwrap();
/// let (second, rest) = u8::try_decode_from(rest).unwrap();
/// let (third, rest) = u8::try_decode_from(rest).unwrap();
///
/// assert_eq!(first, 1);
/// assert_eq!(second, 2);
/// assert_eq!(third, 3);
/// assert!(rest.is_empty());
/// ```
///
/// ## Error Handling
///
/// ```rust
/// use multi_trait::{TryDecodeFrom, Error};
///
/// // Handle decode errors
/// let empty: &[u8] = &[];
/// match u32::try_decode_from(empty) {
///     Ok((value, _)) => {
///         // The decoded value and the remaining bytes are available here.
///         let _ = (value, 0);
///     }
///     Err(Error::UnsignedVarintDecode { .. }) => {
///         // Expected for empty input
///     }
///     Err(e) => panic!("Unexpected error: {}", e),
/// }
/// ```
///
/// # Implemented For
///
/// - `bool`: Decodes the varint 0 as false and 1 as true; any other varint
///   value is rejected
/// - `u8`, `u16`, `u32`, `u64`, `u128`: Variable-length decoding
/// - `usize`: Platform-dependent (32-bit or 64-bit)
///
/// # Length Bounds
///
/// Decoded varints follow the family wire rules:
///
/// - `u64`, `usize`, and every narrower unsigned type accept at most
///   9 octets (`MAX_VARINT_OCTETS_SMALL`, 63 value bits). The varuint
///   specification says: "Implementations MUST restrict varuints to a
///   maximum of 9 bytes (63 bits) to prevent denial-of-service attacks
///   involving arbitrarily large encoded integers"
///   (provenance-specifications, `specifications/varuint.md:149`).
/// - `u128` accepts at most 19 octets (`MAX_VARINT_OCTETS_U128`, 128 value
///   bits). The terminal octet of a 19-octet encoding may carry at most
///   two payload bits; a bigger payload would drop its surplus bits and
///   alias one value onto two encodings, so the decoder rejects it
///   instead of truncating.
///
/// The decoders keep the minimal-encoding check of the `unsigned-varint`
/// crate: an encoding that ends in a zero payload octet is rejected. Note
/// that `u128::MAX` still round-trips through its minimal 19-octet
/// encoding, while values at 10 octets for `u64` (from 2^63 up) have no
/// wire form and fail to decode.
///
/// These bounds do **not** cap the size of higher-level structures built
/// on top of varints. Callers that decode length-prefixed payloads (e.g.
/// `Varbytes` in `multi-util`) should enforce their own upper bound on the
/// claimed length before allocating.
pub trait TryDecodeFrom<'a>: Sized {
    /// The error type returned on decoding failure.
    ///
    /// For built-in implementations, this is [`Error`].
    type Error;

    /// Try to decode a value from a byte slice.
    ///
    /// On success, returns a tuple containing:
    /// 1. The decoded value
    /// 2. A slice reference to the remaining unconsumed bytes
    ///
    /// The remaining bytes slice shares the same lifetime as the input,
    /// enabling zero-copy sequential parsing.
    ///
    /// # Errors
    ///
    /// Returns an error if:
    /// - The input slice is too short
    /// - The varint encoding is invalid
    /// - The encoded value is truncated
    ///
    /// # Examples
    ///
    /// ```rust
    /// use multi_trait::TryDecodeFrom;
    ///
    /// let bytes = vec![0xFF, 0x01]; // Varint encoding of 255
    /// let (value, remaining) = u8::try_decode_from(&bytes).unwrap();
    /// assert_eq!(value, 255);
    /// assert!(remaining.is_empty());
    /// ```
    fn try_decode_from(bytes: &'a [u8]) -> Result<(Self, &'a [u8]), Self::Error>;
}

/// Macro to implement `TryDecodeFrom` for unsigned integer types using varint decoding.
///
/// This macro eliminates code duplication by generating identical implementations
/// for different numeric types. Each implementation:
/// 1. Calls the appropriate decode function from `unsigned_varint`
/// 2. Maps any decode error to a properly structured Error with source chain
/// 3. Returns the decoded value and remaining bytes
///
/// # Usage
///
/// ```text
/// impl_try_decode_from! {
///     u8 => u8;
///     u16 => u16;
/// }
/// ```
///
/// # Error Handling
///
/// The macro properly constructs errors with source chains for debugging,
/// following Rust error handling best practices.
///
/// # Hygiene
///
/// This macro uses fully qualified paths to ensure proper hygiene and avoid
/// namespace collisions with user code.
macro_rules! impl_try_decode_from {
    ($($type:ty => $decode_fn:ident);+ $(;)?) => {
        $(
            #[doc = concat!("Try to decode a varuint encoded ", stringify!($type))]
            impl<'a> TryDecodeFrom<'a> for $type {
                type Error = Error;

                #[inline]
                fn try_decode_from(bytes: &'a [u8]) -> Result<(Self, &'a [u8]), Self::Error> {
                    let (value, remaining) = decode::$decode_fn(bytes).map_err(|source| {
                        #[cfg(feature = "std")]
                        { Self::Error::UnsignedVarintDecode { source } }
                        #[cfg(not(feature = "std"))]
                        { Self::Error::UnsignedVarintDecode { message: alloc::format!("{:?}", source) } }
                    })?;

                    // Wire rule: the varint itself may not exceed the 9-octet
                    // family maximum (see `MAX_VARINT_OCTETS_SMALL` and the
                    // `TryDecodeFrom` length-bounds document). Trailing
                    // bytes belong to the next value and are returned.
                    let octets = bytes.len() - remaining.len();
                    if octets > MAX_VARINT_OCTETS_SMALL {
                        return Err(Error::VarintTooLong {
                            max_octets: MAX_VARINT_OCTETS_SMALL,
                            actual_octets: octets,
                        });
                    }

                    Ok((value, remaining))
                }
            }
        )+
    };
}

/// Try to decode a varuint encoded bool
///
/// The wire form of `bool` is the varint 0 (false) or 1 (true). Any other
/// varint value is rejected with [`Error::InvalidBool`]; no other value
/// is a boolean on the wire (finding MT-01).
impl<'a> TryDecodeFrom<'a> for bool {
    type Error = Error;

    #[inline]
    fn try_decode_from(bytes: &'a [u8]) -> Result<(Self, &'a [u8]), Self::Error> {
        let (value, remaining) = decode::u8(bytes).map_err(|source| {
            #[cfg(feature = "std")]
            {
                Error::UnsignedVarintDecode { source }
            }
            #[cfg(not(feature = "std"))]
            {
                Error::UnsignedVarintDecode {
                    message: alloc::format!("{:?}", source),
                }
            }
        })?;

        // Strict wire rule: only 0 and 1 are boolean values.
        if value > 1 {
            return Err(Error::InvalidBool { value });
        }

        Ok((value != 0, remaining))
    }
}

/// Try to decode a varuint encoded `u128`
///
/// The wire rules for the full-width type: the encoding uses at most
/// [`MAX_VARINT_OCTETS_U128`] octets, and the terminal octet of a
/// 19-octet encoding may carry at most two payload bits (bits 126 and
/// 127). A terminal payload with more bits is rejected with
/// [`Error::VarintTerminalTruncation`] instead of truncating in silence
/// (finding MT-02). `u128::MAX` round-trips through its minimal
/// 19-octet encoding.
impl<'a> TryDecodeFrom<'a> for u128 {
    type Error = Error;

    #[inline]
    fn try_decode_from(bytes: &'a [u8]) -> Result<(Self, &'a [u8]), Self::Error> {
        let (value, remaining) = decode::u128(bytes).map_err(|source| {
            #[cfg(feature = "std")]
            {
                Error::UnsignedVarintDecode { source }
            }
            #[cfg(not(feature = "std"))]
            {
                Error::UnsignedVarintDecode {
                    message: alloc::format!("{:?}", source),
                }
            }
        })?;

        let octets = bytes.len() - remaining.len();

        // Wire rule: the u128 varint itself uses at most 19 octets.
        if octets > MAX_VARINT_OCTETS_U128 {
            return Err(Error::VarintTooLong {
                max_octets: MAX_VARINT_OCTETS_U128,
                actual_octets: octets,
            });
        }

        // Terminal-octet value fit: at 19 octets the terminal payload maps
        // onto value bits 126 and 127. A bigger payload would drop its
        // surplus bits and alias one value onto two encodings.
        if octets == MAX_VARINT_OCTETS_U128 {
            let terminal = bytes[octets - 1] & 0x7f;
            if terminal > 0x03 {
                return Err(Error::VarintTerminalTruncation { terminal });
            }
        }

        Ok((value, remaining))
    }
}

// Implement TryDecodeFrom for the unsigned integer types that stay within
// the 9-octet wire maximum. u128 has its own impl above: its 19-octet
// bound and terminal-octet rule differ from the family cap.
impl_try_decode_from! {
    u8 => u8;
    u16 => u16;
    u32 => u32;
    u64 => u64;
    usize => usize;
}

/// Decode a fixed-length byte array (reads N bytes; used for BLS share identifiers).
impl<'a, const N: usize> TryDecodeFrom<'a> for [u8; N] {
    type Error = Error;

    #[inline]
    fn try_decode_from(bytes: &'a [u8]) -> Result<([u8; N], &'a [u8]), Self::Error> {
        if bytes.len() < N {
            return Err(Error::InsufficientData {
                expected: N,
                actual: bytes.len(),
            });
        }
        let (head, rest) = bytes.split_at(N);
        let arr = <[u8; N]>::try_from(head).map_err(|_| Error::InsufficientData {
            expected: N,
            actual: bytes.len(),
        })?;
        Ok((arr, rest))
    }
}
