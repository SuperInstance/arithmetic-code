//! Arithmetic decoder.
//!
//! Decodes compressed bitstreams back to symbol sequences.

use std::fmt;

use crate::encoder::{checksum, narrow, ArithmeticEncoder, HALF, HEADER, PRECISION_BITS};
use crate::encoder::{QUARTER, WHOLE};
use crate::model::FrequencyModel;

/// Why a stream could not be decoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeError {
    /// The data ends before the header does.
    Truncated,
    /// The header asks for more symbols than the caller allows.
    TooLong {
        /// Symbols the header asks for.
        claimed: usize,
        /// Most symbols the caller accepts.
        limit: usize,
    },
    /// The data is damaged, or it was encoded with a different model.
    Corrupt,
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated => write!(f, "data is shorter than the header"),
            Self::TooLong { claimed, limit } => {
                write!(f, "header claims {claimed} symbols, limit is {limit}")
            }
            Self::Corrupt => write!(f, "data is damaged or the model is different"),
        }
    }
}

impl std::error::Error for DecodeError {}

/// Arithmetic decoder.
pub struct ArithmeticDecoder;

impl ArithmeticDecoder {
    /// Decode a compressed byte stream back to symbols using the given model.
    ///
    /// `n` is the most symbols to accept. Returns an empty vector on any error;
    /// use [`try_decode`](Self::try_decode) to tell an error from an empty message.
    pub fn decode(data: &[u8], n: usize, model: &FrequencyModel) -> Vec<usize> {
        Self::try_decode(data, n, model).unwrap_or_default()
    }

    /// Decode, reporting damaged input as an error.
    ///
    /// `n` is the most symbols to accept. It limits the work and memory that a
    /// damaged or hostile header can ask for.
    pub fn try_decode(
        data: &[u8],
        n: usize,
        model: &FrequencyModel,
    ) -> Result<Vec<usize>, DecodeError> {
        if data.len() < HEADER {
            return Err(DecodeError::Truncated);
        }
        let expected = u32::from_be_bytes([data[0], data[1], data[2], data[3]]) as usize;
        let crc = u32::from_be_bytes([data[4], data[5], data[6], data[7]]);
        if expected > n {
            return Err(DecodeError::TooLong {
                claimed: expected,
                limit: n,
            });
        }
        if expected > 0 && model.alphabet_size() == 0 {
            return Err(DecodeError::Corrupt);
        }

        let payload = &data[HEADER..];
        let total_bits = payload.len() * 8;
        let bit = |i: usize| -> u64 {
            payload
                .get(i / 8)
                .map_or(0, |b| u64::from((b >> (7 - i % 8)) & 1))
        };

        let mut low: u64 = 0;
        let mut high: u64 = WHOLE;
        let mut code: u64 = 0;
        for i in 0..PRECISION_BITS as usize {
            code = (code << 1) | bit(i);
        }
        let mut shifts: usize = 0;
        // Grown as symbols arrive, so the header alone allocates nothing.
        let mut result = Vec::new();

        for _ in 0..expected {
            // `low <= code < high` holds here for any input.
            let range = (high - low) as u128;
            let total = model.total();
            let target = (((code - low) as u128 + 1) * total as u128 - 1) / range;
            let sym = model.symbol_for_count(target as u64);
            let (cum_lo, cum_hi) = model.counts_for(sym);
            (low, high) = narrow(low, high, cum_lo, cum_hi, total);
            result.push(sym);

            loop {
                let offset = if high <= HALF {
                    0
                } else if low >= HALF {
                    HALF
                } else if low >= QUARTER && high <= HALF + QUARTER {
                    QUARTER
                } else {
                    break;
                };
                low = (low - offset) << 1;
                high = (high - offset) << 1;
                code = ((code - offset) << 1) | bit(PRECISION_BITS as usize + shifts);
                shifts += 1;
                // The encoder writes one bit per shift and two more at the end.
                if shifts + 2 > total_bits {
                    return Err(DecodeError::Corrupt);
                }
            }
        }

        // Only the exact bytes the encoder would write are accepted.
        if checksum(&result) != crc || ArithmeticEncoder::encode(&result, model) != data {
            return Err(DecodeError::Corrupt);
        }
        Ok(result)
    }
}
