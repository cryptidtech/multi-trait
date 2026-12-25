// SPDX-License-Identifier: Apache-2.0
//! Validated newtype for varint-encoded byte sequences.
//!
//! This module provides the [`EncodedBytes`] type, a validated wrapper around
//! `Vec<u8>` that guarantees the bytes represent a valid, complete varint-encoded
//! value. This follows the "parse, don't validate" principle by making invalid
//! states unrepresentable at the type level.

#[cfg(not(feature = "std"))]
use alloc::{format, vec::Vec};

use crate::error::Error;
use crate::try_decode_from::MAX_VARINT_OCTETS_U128;
use core::ops::Deref;
use unsigned_varint::decode;

/// A validated wrapper for varint-encoded bytes.
///
/// This newtype ensures that the contained bytes form a valid, complete
/// varint-encoded value. The validation is performed at construction time,
/// making it impossible to create an `EncodedBytes` instance with invalid data.
///
/// # Type Safety Benefits
///
/// Using `EncodedBytes` provides several advantages:
///
/// - **Validation at the boundary**: Invalid data is rejected at construction
/// - **Type-level guarantees**: If you have an `EncodedBytes`, it's valid
/// - **Clear API contracts**: Functions accepting `EncodedBytes` don't need validation
/// - **Zero-cost abstraction**: No runtime overhead after construction
///
/// # Thread Safety
///
/// `EncodedBytes` is both `Send` and `Sync`, making it safe to share across
/// thread boundaries. The contained data is immutable after validation.
///
/// # Examples
///
/// ## Creating from valid data
///
/// ```rust
/// use multi_trait::EncodedBytes;
///
/// // Valid varint encoding of 42
/// let bytes = vec![42u8];
/// let encoded = EncodedBytes::try_from(bytes).unwrap();
/// assert_eq!(encoded.as_ref(), &[42]);
/// ```
///
/// ## Validation catches invalid data
///
/// ```rust
/// use multi_trait::EncodedBytes;
///
/// // Invalid: continuation bit set but no following byte
/// let invalid = vec![0x80];
/// let result = EncodedBytes::try_from(invalid);
/// assert!(result.is_err());
/// ```
///
/// ## Zero-cost unwrapping
///
/// ```rust
/// use multi_trait::EncodedBytes;
///
/// let bytes = vec![42u8];
/// let encoded = EncodedBytes::try_from(bytes).unwrap();
///
/// // Convert back to Vec<u8> with no allocation
/// let original: Vec<u8> = encoded.into();
/// assert_eq!(original, vec![42]);
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct EncodedBytes(Vec<u8>);

impl EncodedBytes {
    /// Create a new `EncodedBytes` from a byte slice, validating the data.
    ///
    /// This performs the same validation as `TryFrom<Vec<u8>>` but works
    /// with slices, requiring an allocation.
    ///
    /// # Errors
    ///
    /// Returns an error if the bytes don't form a valid, complete varint.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use multi_trait::EncodedBytes;
    ///
    /// let encoded = EncodedBytes::new(&[42]).unwrap();
    /// assert_eq!(encoded.as_ref(), &[42]);
    /// ```
    pub fn new(bytes: &[u8]) -> Result<Self, Error> {
        Self::try_from(bytes.to_vec())
    }

    /// Returns the length of the encoded data in bytes.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use multi_trait::EncodedBytes;
    ///
    /// let encoded = EncodedBytes::new(&[42]).unwrap();
    /// assert_eq!(encoded.len(), 1);
    /// ```
    #[inline]
    #[must_use]
    pub const fn len(&self) -> usize {
        self.0.len()
    }

    /// Returns `true` if the encoded data is empty.
    ///
    /// Note: Empty `EncodedBytes` cannot be constructed through normal means,
    /// as empty bytes don't represent a valid varint. This method exists for
    /// API completeness.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use multi_trait::EncodedBytes;
    ///
    /// let encoded = EncodedBytes::new(&[42]).unwrap();
    /// assert!(!encoded.is_empty());
    /// ```
    #[inline]
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Returns a reference to the underlying bytes.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use multi_trait::EncodedBytes;
    ///
    /// let encoded = EncodedBytes::new(&[42]).unwrap();
    /// assert_eq!(encoded.as_bytes(), &[42]);
    /// ```
    #[inline]
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    /// Consumes the `EncodedBytes` and returns the underlying `Vec<u8>`.
    ///
    /// This is a zero-cost operation that transfers ownership without cloning.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use multi_trait::EncodedBytes;
    ///
    /// let encoded = EncodedBytes::new(&[42]).unwrap();
    /// let bytes = encoded.into_vec();
    /// assert_eq!(bytes, vec![42]);
    /// ```
    #[inline]
    #[must_use]
    pub fn into_vec(self) -> Vec<u8> {
        self.0
    }
}

impl TryFrom<Vec<u8>> for EncodedBytes {
    type Error = Error;

    /// Attempt to create `EncodedBytes` from a `Vec<u8>`, validating the data.
    ///
    /// This validates that the bytes form a complete, valid varint encoding.
    /// The validation checks:
    /// 1. The bytes are not empty
    /// 2. The varint can be successfully decoded
    /// 3. All bytes are consumed (no trailing data)
    /// 4. The varint respects the family wire length rules: at most 19
    ///    octets, and at 19 octets a terminal octet that would drop
    ///    value bits is rejected (see [`TryDecodeFrom`](crate::TryDecodeFrom))
    ///
    /// # Errors
    ///
    /// Returns [`Error::InsufficientData`] if the bytes are empty or incomplete.
    /// Returns [`Error::UnsignedVarintDecode`] if the varint encoding is invalid.
    /// Returns [`Error::InvalidEncoding`] if there are trailing bytes after a
    /// valid varint.
    /// Returns [`Error::VarintTooLong`] if the encoding exceeds 19 octets.
    /// Returns [`Error::VarintTerminalTruncation`] if the 19-octet terminal
    /// octet carries bits beyond `u128`.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use multi_trait::EncodedBytes;
    ///
    /// // Valid single-byte encoding
    /// let valid = vec![42];
    /// assert!(EncodedBytes::try_from(valid).is_ok());
    ///
    /// // Invalid: continuation bit without following byte
    /// let invalid = vec![0x80];
    /// assert!(EncodedBytes::try_from(invalid).is_err());
    /// ```
    fn try_from(bytes: Vec<u8>) -> Result<Self, Self::Error> {
        // Check for empty input
        if bytes.is_empty() {
            return Err(Error::InsufficientData {
                expected: 1,
                actual: 0,
            });
        }

        // Wire rule: this container holds the u128-form varint, so a valid
        // encoding is at most 19 octets. A longer input can never validate.
        if bytes.len() > MAX_VARINT_OCTETS_U128 {
            return Err(Error::VarintTooLong {
                max_octets: MAX_VARINT_OCTETS_U128,
                actual_octets: bytes.len(),
            });
        }

        // Validate that bytes form a complete varint by attempting decode
        // We use u128 as it can represent any varint value
        let remaining = match decode::u128(&bytes) {
            Ok((_, remaining)) => remaining,
            Err(source) => {
                #[cfg(feature = "std")]
                {
                    return Err(Error::UnsignedVarintDecode { source });
                }
                #[cfg(not(feature = "std"))]
                {
                    return Err(Error::UnsignedVarintDecode {
                        message: format!("{:?}", source),
                    });
                }
            }
        };

        // Ensure no trailing bytes
        if !remaining.is_empty() {
            return Err(Error::InvalidEncoding {
                reason: format!(
                    "trailing bytes after valid varint: {} bytes remaining",
                    remaining.len()
                ),
            });
        }

        // Terminal-octet value fit (the same rule as `u128` decoding): at
        // 19 octets the terminal payload maps onto value bits 126 and 127.
        // A bigger payload would silently alias one value onto two
        // encodings.
        if bytes.len() == MAX_VARINT_OCTETS_U128 {
            let terminal = bytes[bytes.len() - 1] & 0x7f;
            if terminal > 0x03 {
                return Err(Error::VarintTerminalTruncation { terminal });
            }
        }

        Ok(Self(bytes))
    }
}

impl From<EncodedBytes> for Vec<u8> {
    /// Convert `EncodedBytes` back into a `Vec<u8>`.
    ///
    /// This is a zero-cost operation that consumes the `EncodedBytes`.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use multi_trait::EncodedBytes;
    ///
    /// let encoded = EncodedBytes::new(&[42]).unwrap();
    /// let bytes: Vec<u8> = encoded.into();
    /// assert_eq!(bytes, vec![42]);
    /// ```
    #[inline]
    fn from(encoded: EncodedBytes) -> Self {
        encoded.0
    }
}

impl AsRef<[u8]> for EncodedBytes {
    /// Returns a reference to the encoded bytes as a slice.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use multi_trait::EncodedBytes;
    ///
    /// let encoded = EncodedBytes::new(&[42]).unwrap();
    /// let slice: &[u8] = encoded.as_ref();
    /// assert_eq!(slice, &[42]);
    /// ```
    #[inline]
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

impl Deref for EncodedBytes {
    type Target = [u8];

    /// Dereferences to the underlying byte slice.
    ///
    /// This allows `EncodedBytes` to be used anywhere a `&[u8]` is expected.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use multi_trait::EncodedBytes;
    ///
    /// let encoded = EncodedBytes::new(&[42]).unwrap();
    /// assert_eq!(encoded[0], 42); // Deref enables indexing
    /// ```
    #[inline]
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

// `EncodedBytes` is `Send + Sync` automatically because its only field is a
// `Vec<u8>` (which is `Send + Sync`), the data is immutable after
// construction, and there is no interior mutability. No `unsafe impl` is
// required; this is documented here because an earlier revision carried
// redundant `unsafe impl Send/Sync` that violated the crate's
// `#![deny(unsafe_code)]` policy.

#[cfg(test)]
mod tests {
    use super::*;

    // The test body uses Vec and vec! macros; pull the alloc forms in for
    // the no_std build (the std prelude provides both otherwise).
    #[cfg(not(feature = "std"))]
    use alloc::{vec, vec::Vec};

    #[test]
    fn test_valid_single_byte() {
        let bytes = vec![42];
        let encoded = EncodedBytes::try_from(bytes).unwrap();
        assert_eq!(encoded.as_ref(), &[42]);
        assert_eq!(encoded.len(), 1);
        assert!(!encoded.is_empty());
    }

    #[test]
    fn test_valid_multi_byte() {
        // Varint encoding of 128 requires 2 bytes
        let bytes = vec![0x80, 0x01];
        let encoded = EncodedBytes::try_from(bytes).unwrap();
        assert_eq!(encoded.len(), 2);
    }

    #[test]
    fn test_empty_bytes_rejected() {
        let empty: Vec<u8> = vec![];
        let result = EncodedBytes::try_from(empty);
        assert!(result.is_err());
        if let Err(Error::InsufficientData { expected, actual }) = result {
            assert_eq!(expected, 1);
            assert_eq!(actual, 0);
        } else {
            panic!("Expected InsufficientData error");
        }
    }

    #[test]
    fn test_truncated_varint_rejected() {
        // Continuation bit set but no following byte
        let truncated = vec![0x80];
        let result = EncodedBytes::try_from(truncated);
        assert!(result.is_err());
    }

    #[test]
    fn test_trailing_bytes_rejected() {
        // Valid varint followed by extra bytes
        let mut bytes = vec![42];
        bytes.extend_from_slice(&[0xFF, 0xEE]);
        let result = EncodedBytes::try_from(bytes);
        assert!(result.is_err());
        if let Err(Error::InvalidEncoding { reason }) = result {
            assert!(reason.contains("trailing bytes"));
        } else {
            panic!("Expected InvalidEncoding error");
        }
    }

    #[test]
    fn test_into_vec() {
        // Use proper varint encoding
        let original = vec![0x80, 0x01]; // Varint encoding of 128
        let encoded = EncodedBytes::try_from(original.clone()).unwrap();
        let recovered: Vec<u8> = encoded.into();
        assert_eq!(recovered, original);
    }

    #[test]
    fn test_deref() {
        let encoded = EncodedBytes::new(&[42]).unwrap();
        assert_eq!(encoded[0], 42); // Tests Deref
    }

    #[test]
    fn test_clone() {
        let encoded = EncodedBytes::new(&[42]).unwrap();
        let cloned = encoded.clone();
        assert_eq!(encoded, cloned);
    }

    #[test]
    fn test_debug() {
        let encoded = EncodedBytes::new(&[42]).unwrap();
        let debug_str = format!("{encoded:?}");
        assert!(debug_str.contains("EncodedBytes"));
    }

    // Compile-time verification of Send + Sync
    #[test]
    fn assert_send_sync() {
        fn is_send<T: Send>() {}
        fn is_sync<T: Sync>() {}
        is_send::<EncodedBytes>();
        is_sync::<EncodedBytes>();
    }
}
