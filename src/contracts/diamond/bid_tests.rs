use super::{decode_session_bid, Address};

#[test]
fn test_bid_data_too_short() {
    let data = [0u8; 50];
    assert!(decode_session_bid(&data).is_err());
}

#[test]
fn session_bid_starts_with_provider_without_an_offset() {
    let mut data = [0u8; 192];
    data[12..32].fill(0x11);
    data[32..64].fill(0x22);
    data[95] = 37;
    data[127] = 99;
    let bid = decode_session_bid(&data).unwrap();
    assert_eq!(bid.provider, Address::from([0x11; 20]));
    assert_eq!(bid.modelId.0, [0x22; 32]);
    assert_eq!(bid.pricePerSecond, alloy::primitives::U256::from(37));
}
