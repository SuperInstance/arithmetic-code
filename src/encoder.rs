//! Arithmetic encoder.
//!
//! Encodes symbol sequences into compressed bitstreams using probability ranges.
//!
//! The output is: the message length (4 bytes, big-endian), a CRC-32 of the
//! length and the symbols (4 bytes, big-endian), then the coded bits.

use crate::model::FrequencyModel;

// The coder works on integers in [0, WHOLE).
pub(crate) const PRECISION_BITS: u32 = 62;
pub(crate) const WHOLE: u64 = 1 << PRECISION_BITS;
pub(crate) const HALF: u64 = WHOLE >> 1;
pub(crate) const QUARTER: u64 = HALF >> 1;
pub(crate) const HEADER: usize = 8;

/// Narrow `[low, high)` to the part that belongs to the counts `[cum_lo, cum_hi)`.
pub(crate) fn narrow(low: u64, high: u64, cum_lo: u64, cum_hi: u64, total: u64) -> (u64, u64) {
    let range = (high - low) as u128;
    let at = |cum: u64| low + (range * cum as u128 / total as u128) as u64;
    (at(cum_lo), at(cum_hi))
}

/// CRC-32 (IEEE) of the length and the symbols.
pub(crate) fn checksum(message: &[usize]) -> u32 {
    let mut crc = !0u32;
    let mut feed = |byte: u8| {
        crc ^= byte as u32;
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 & 0u32.wrapping_sub(crc & 1));
        }
    };
    (message.len() as u32)
        .to_le_bytes()
        .into_iter()
        .for_each(&mut feed);
    for &s in message {
        (s as u64).to_le_bytes().into_iter().for_each(&mut feed);
    }
    !crc
}

/// Arithmetic encoder.
pub struct ArithmeticEncoder;

impl ArithmeticEncoder {
    /// Encode a message using the given frequency model.
    ///
    /// Returns a vector of bytes representing the compressed bitstream.
    /// The same model is needed to decode it.
    ///
    /// # Panics
    ///
    /// If a symbol is outside the model's alphabet, or the message has more
    /// than `u32::MAX` symbols.
    pub fn encode(message: &[usize], model: &FrequencyModel) -> Vec<u8> {
        let len = u32::try_from(message.len()).expect("message longer than u32::MAX symbols");

        let mut bytes = Vec::new();
        bytes.extend_from_slice(&len.to_be_bytes());
        bytes.extend_from_slice(&checksum(message).to_be_bytes());
        if message.is_empty() {
            return bytes;
        }

        let mut low: u64 = 0;
        let mut high: u64 = WHOLE;
        let mut pending: usize = 0;
        let mut output_bits: Vec<u8> = Vec::new();

        for &sym in message {
            let (cum_lo, cum_hi) = model.counts_for(sym);
            (low, high) = narrow(low, high, cum_lo, cum_hi, model.total());

            loop {
                if high <= HALF {
                    output_bits.push(0);
                    output_bits.extend(std::iter::repeat_n(1, pending));
                    pending = 0;
                    low <<= 1;
                    high <<= 1;
                } else if low >= HALF {
                    output_bits.push(1);
                    output_bits.extend(std::iter::repeat_n(0, pending));
                    pending = 0;
                    low = (low - HALF) << 1;
                    high = (high - HALF) << 1;
                } else if low >= QUARTER && high <= HALF + QUARTER {
                    pending += 1;
                    low = (low - QUARTER) << 1;
                    high = (high - QUARTER) << 1;
                } else {
                    break;
                }
            }
        }

        // Flush
        pending += 1;
        if low <= QUARTER {
            output_bits.push(0);
            output_bits.extend(std::iter::repeat_n(1, pending));
        } else {
            output_bits.push(1);
            output_bits.extend(std::iter::repeat_n(0, pending));
        }

        // Pack into bytes
        for chunk in output_bits.chunks(8) {
            let mut byte = 0u8;
            for (i, &bit) in chunk.iter().enumerate() {
                if bit != 0 {
                    byte |= 1 << (7 - i);
                }
            }
            bytes.push(byte);
        }

        bytes
    }
}
