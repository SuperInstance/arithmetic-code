# arithmetic-code

Arithmetic coding encoder/decoder with a frequency model you train yourself — pure Rust, no external dependencies.

## Features

- **Arithmetic encoder/decoder**: Near-optimal entropy coding, for whatever the model predicts well
- **Frequency model**: Symbol counts with Laplace smoothing. The coder does not change it, so it is not adaptive on its own
- **Checked decoding**: `try_decode` returns an error for damaged data
- **Range**: A small `f64` interval type. The coder does not use it
- **Boolean packing**: `BinaryArithmeticCoder` stores eight booleans per byte. Despite its name it does no arithmetic coding

## Usage

```rust
use arithmetic_code::*;

// Create a frequency model
let mut model = FrequencyModel::new(4);
for &s in &[0, 1, 2, 3] { model.update(s); }

// Encode and decode
let msg = vec![0, 1, 2, 3, 0, 1, 2, 3];
let encoded = ArithmeticEncoder::encode(&msg, &model);
let decoded = ArithmeticDecoder::decode(&encoded, msg.len(), &model);
assert_eq!(decoded, msg);

// Damaged data is an error
let mut bad = ArithmeticEncoder::encode(&msg, &model);
bad[8] ^= 1;
assert!(ArithmeticDecoder::try_decode(&bad, msg.len(), &model).is_err());

// Boolean packing
let bits = vec![true, false, true, true, false];
let encoded = BinaryArithmeticCoder::encode(&bits);
let decoded = BinaryArithmeticCoder::decode(&encoded, bits.len());
assert_eq!(decoded, bits);
```

## Good to know

- The decoder needs the same model as the encoder. The model is not stored in the output.
- The second argument of `decode` is the most symbols you accept.
- The output starts with 8 bytes: length and CRC-32. The CRC catches accidents, not someone who means harm.
- Each symbol costs time in proportion to the alphabet size.
- A one-symbol model costs no bits, so only your limit bounds the work a bad header can ask for. Do not pass `usize::MAX` for data you do not trust.
- The boolean packer does not detect damage.

## License

MIT
