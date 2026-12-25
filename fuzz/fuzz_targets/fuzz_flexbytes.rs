#![no_main]

use libfuzzer_sys::fuzz_target;
use multi_trait::TryDecodeFrom;

// Fixed-length byte arrays (the BARE flexbytes share identifier form):
// an OK decode consumes exactly N bytes; the remainder never outgrows the
// input. No panic on arbitrary input.
fuzz_target!(|data: &[u8]| {
    let result = <[u8; 4] as TryDecodeFrom>::try_decode_from(data);
    if let Ok((_values, remaining)) = result {
        assert_eq!(remaining.len(), data.len() - 4);
    }
});
