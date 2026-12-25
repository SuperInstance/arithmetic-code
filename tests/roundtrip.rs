//! Round trips on many inputs, against counts and limits worked out the slow way.

use arithmetic_code::*;
use std::panic::catch_unwind;

/// Small xorshift generator, so the tests need no dependencies.
struct Rng(u64);
impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }
}

fn model_of(alphabet: usize, training: &[usize]) -> FrequencyModel {
    let mut m = FrequencyModel::new(alphabet);
    for &s in training {
        m.update(s);
    }
    m
}

fn check(msg: &[usize], model: &FrequencyModel) {
    let enc = ArithmeticEncoder::encode(msg, model);
    let dec = ArithmeticDecoder::decode(&enc, msg.len(), model);
    assert_eq!(dec.len(), msg.len(), "length");
    assert!(dec == msg, "content differs, len {}", msg.len());
    // Never more than the information content plus the header and a few bytes.
    let bits: f64 = msg
        .iter()
        .map(|&s| -((model.freq(s) as f64 / model.total() as f64).log2()))
        .sum();
    assert!(
        enc.len() as f64 <= bits / 8.0 + 12.0,
        "too long: {} bytes for {bits} bits",
        enc.len()
    );
}

#[test]
fn random_small_messages() {
    let mut r = Rng(1);
    for _ in 0..20_000 {
        let alphabet = 1 + r.below(9) as usize;
        let training: Vec<usize> = (0..r.below(30))
            .map(|_| r.below(alphabet as u64) as usize)
            .collect();
        let msg: Vec<usize> = (0..r.below(60))
            .map(|_| r.below(alphabet as u64) as usize)
            .collect();
        check(&msg, &model_of(alphabet, &training));
    }
}

#[test]
fn byte_inputs() {
    let mut r = Rng(2);
    let random: Vec<usize> = (0..5000).map(|_| r.below(256) as usize).collect();
    let every: Vec<usize> = (0..256).collect();
    for data in [vec![], vec![0], vec![255], vec![7; 5000], every, random] {
        check(&data, &model_of(256, &[]));
        check(&data, &model_of(256, &data));
    }
}

#[test]
fn longer_than_16_bits_of_length() {
    for len in [65_535, 65_536, 70_000] {
        let msg: Vec<usize> = (0..len).map(|i| i % 4).collect();
        check(&msg, &model_of(4, &[]));
    }
}

#[test]
fn rare_symbol_in_a_very_skewed_model() {
    let mut model = FrequencyModel::new(2);
    for _ in 0..3_000_000 {
        model.update(0);
    }
    check(&[1], &model);
    check(&[0, 0, 1, 0, 1, 1, 0], &model);
}

#[test]
fn damaged_input_never_panics() {
    let model = model_of(5, &[0, 0, 0, 1, 2]);
    let mut r = Rng(3);
    for _ in 0..20_000 {
        let mut data: Vec<u8> = (0..r.below(24)).map(|_| r.below(256) as u8).collect();
        // Keep the claimed length small so the test is quick.
        if data.len() >= 2 {
            data[0] = 0;
            data[1] %= 100;
        }
        let ok = catch_unwind(|| ArithmeticDecoder::decode(&data, 100, &model)).is_ok();
        assert!(ok, "panic on {data:?}");
    }
}

#[test]
fn binary_coder_round_trips() {
    let mut r = Rng(4);
    for len in (0..200).chain([65_535, 65_536, 70_000]) {
        let bits: Vec<bool> = (0..len).map(|_| r.below(2) == 1).collect();
        let enc = BinaryArithmeticCoder::encode(&bits);
        assert_eq!(BinaryArithmeticCoder::decode(&enc, len), bits);
    }
}

#[test]
fn binary_decoder_does_not_trust_n() {
    let got = BinaryArithmeticCoder::decode(&[0, 1, 0xFF], usize::MAX);
    assert_eq!(got, vec![true; 8]);
}

#[test]
fn every_one_bit_and_truncation_damage_is_an_error() {
    let msg: Vec<usize> = (0..40).map(|i| [0, 0, 0, 1, 2, 3, 4][i % 7]).collect();
    let model = model_of(5, &msg);
    let good = ArithmeticEncoder::encode(&msg, &model);
    assert_eq!(
        ArithmeticDecoder::try_decode(&good, msg.len(), &model),
        Ok(msg.clone())
    );
    for i in 0..good.len() * 8 {
        let mut bad = good.clone();
        bad[i / 8] ^= 1 << (i % 8);
        let got = ArithmeticDecoder::try_decode(&bad, msg.len(), &model);
        assert!(got.is_err(), "bit {i} flipped: {got:?}");
    }
    for cut in 0..good.len() {
        assert!(ArithmeticDecoder::try_decode(&good[..cut], msg.len(), &model).is_err());
    }
    let mut longer = good.clone();
    longer.push(0);
    assert_eq!(
        ArithmeticDecoder::try_decode(&longer, msg.len(), &model),
        Err(DecodeError::Corrupt)
    );
}

#[test]
fn huge_claimed_length_is_refused() {
    let mut data = vec![0xFF; 4];
    data.extend([0; 12]);
    for alphabet in [0, 1, 2, 256] {
        let model = FrequencyModel::new(alphabet);
        assert_eq!(
            ArithmeticDecoder::try_decode(&data, 1000, &model),
            Err(DecodeError::TooLong {
                claimed: u32::MAX as usize,
                limit: 1000
            })
        );
        // With no limit from the caller it still stops when the bits run out,
        // except for a one-symbol model, where symbols cost no bits.
        if alphabet != 1 {
            assert!(ArithmeticDecoder::try_decode(&data, usize::MAX, &model).is_err());
        }
    }
}

/// A count so large that a 30-bit coder gives the middle symbol no width.
/// Slow, so run it with `cargo test --release -- --ignored`.
#[test]
#[ignore = "needs 1.5 billion model updates"]
fn symbol_rarer_than_one_in_a_billion() {
    let mut model = FrequencyModel::new(3);
    for _ in 0..(1u64 << 29) {
        model.update(0);
        model.update(0);
        model.update(2);
    }
    check(&[1], &model);
    check(&[0, 1, 2, 1, 1, 0], &model);
}
