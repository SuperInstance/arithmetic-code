// Compile-verified copy of the CONTRACT.md example.
fn main() {
    use arithmetic_code::{ArithmeticDecoder, ArithmeticEncoder, FrequencyModel};
    let mut model = FrequencyModel::new(4);
    for s in [0, 1, 2, 3] {
        model.update(s);
    }
    let msg = vec![0, 1, 2, 3];
    let encoded = ArithmeticEncoder::encode(&msg, &model);
    assert_eq!(ArithmeticDecoder::decode(&encoded, msg.len(), &model), msg);
}
