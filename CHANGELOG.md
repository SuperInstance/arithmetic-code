# Changelog

## 0.2.0

Data written by 0.1.0 cannot be read by 0.2.0, and the other way round.

Fixed:
- Messages of 65536 symbols or more lost their length and came back short.
- A symbol with a tiny probability could decode as another symbol.
- A symbol rarer than about one in a billion could make `encode` loop until memory ran out.
- `BinaryArithmeticCoder::decode` with a huge `n` panicked.

Changed:
- The header is now a 32-bit length and a CRC-32.
- The coder uses 62-bit integer arithmetic.
- The second argument of `ArithmeticDecoder::decode` is now a limit on the message length. It was ignored before.

Added:
- `ArithmeticDecoder::try_decode` and `DecodeError`.
