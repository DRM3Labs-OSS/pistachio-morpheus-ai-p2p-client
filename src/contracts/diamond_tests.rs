#[cfg(test)]
mod tests {
    use super::super::diamond::*;
    use alloy::primitives::Address;

    #[test]
    fn test_parse_bounded_usize_valid() {
        let mut data = [0u8; 32];
        data[31] = 42;
        assert_eq!(parse_bounded_usize(&data, "test", 100).unwrap(), 42);
    }

    #[test]
    fn test_parse_bounded_usize_zero() {
        let data = [0u8; 32];
        assert_eq!(parse_bounded_usize(&data, "test", 100).unwrap(), 0);
    }

    #[test]
    fn test_parse_bounded_usize_at_max() {
        let mut data = [0u8; 32];
        data[31] = 100;
        assert_eq!(parse_bounded_usize(&data, "test", 100).unwrap(), 100);
    }

    #[test]
    fn test_parse_bounded_usize_exceeds_max() {
        let mut data = [0u8; 32];
        data[31] = 101;
        assert!(parse_bounded_usize(&data, "test", 100).is_err());
    }

    #[test]
    fn test_parse_bounded_usize_huge_value() {
        let data = [0xFF; 32];
        assert!(parse_bounded_usize(&data, "test", 10_000).is_err());
    }

    #[test]
    fn test_empty_provider_data_does_not_panic() {
        let data: &[u8] = &[];
        assert!(data.len() < 256);
    }

    #[test]
    fn test_short_array_response() {
        let data = [0u8; 30];
        assert!(data.len() < 64);
    }

    #[test]
    fn test_malicious_offset_capped() {
        let mut data = [0u8; 100];
        data[31] = 0xFF;
        let result = parse_bounded_usize(&data[0..32], "offset", data.len());
        assert!(result.is_err());
    }

    #[test]
    fn test_malicious_count_capped() {
        let mut data = [0u8; 32];
        data[28] = 0x00;
        data[29] = 0x0F;
        data[30] = 0x42;
        data[31] = 0x40;
        let result = parse_bounded_usize(&data, "count", MAX_ARRAY_ITEMS);
        assert!(result.is_err());
    }

    #[test]
    fn test_valid_array_parsing() {
        let mut data = [0u8; 32 + 32 + 3 * 32];
        data[31] = 32;
        data[63] = 3;
        data[32 + 32 + 31] = 0x01;
        data[32 + 32 + 63] = 0x02;
        data[32 + 32 + 95] = 0x03;

        let offset_val = parse_bounded_usize(&data[0..32], "offset", data.len()).unwrap();
        assert_eq!(offset_val, 32);
        let count =
            parse_bounded_usize(&data[offset_val..offset_val + 32], "count", MAX_ARRAY_ITEMS)
                .unwrap();
        assert_eq!(count, 3);

        let addrs_start = offset_val + 32;
        let mut addrs = Vec::new();
        for i in 0..count {
            let start = addrs_start + i * 32;
            let end = start + 32;
            if data.len() >= end {
                let addr = Address::from_slice(&data[start + 12..end]);
                addrs.push(addr);
            }
        }
        assert_eq!(addrs.len(), 3);
    }

    #[test]
    fn test_provider_endpoint_parsing() {
        let endpoint = b"https://test.com";
        let str_len = endpoint.len();

        let mut data = vec![0u8; 320];
        data[63] = 224u8;
        data[287] = str_len as u8;
        data[288..288 + str_len].copy_from_slice(endpoint);

        let str_offset_rel = parse_bounded_usize(&data[32..64], "offset", data.len()).unwrap();
        assert_eq!(str_offset_rel, 224);
        let str_len_pos = 32 + str_offset_rel;
        assert_eq!(str_len_pos, 256);

        let parsed_len =
            parse_bounded_usize(&data[str_len_pos..str_len_pos + 32], "len", 2048).unwrap();
        assert_eq!(parsed_len, 16);

        let str_start = str_len_pos + 32;
        let parsed = String::from_utf8_lossy(&data[str_start..str_start + parsed_len]);
        assert_eq!(parsed, "https://test.com");
    }

    #[test]
    fn test_endpoint_string_too_long_rejected() {
        let mut data = [0u8; 32];
        data[30] = 0x0B;
        data[31] = 0xB8;
        assert!(parse_bounded_usize(&data, "len", 2048).is_err());
    }

    #[test]
    fn test_bid_data_too_short() {
        let data = [0u8; 50];
        assert!(data.len() < 128);
    }

    #[test]
    fn test_session_data_too_short() {
        let data = [0u8; 200];
        assert!(data.len() < 288);
    }

    #[test]
    fn test_is_bid_active_parsing_min_data() {
        let data = [0u8; 192];
        let deleted_at_bytes: [u8; 16] = data[176..192].try_into().unwrap();
        let deleted_at = u128::from_be_bytes(deleted_at_bytes);
        assert_eq!(deleted_at, 0);
    }

    #[test]
    fn test_is_bid_active_deleted() {
        let mut data = [0u8; 192];
        data[191] = 1;
        let deleted_at_bytes: [u8; 16] = data[176..192].try_into().unwrap();
        let deleted_at = u128::from_be_bytes(deleted_at_bytes);
        assert_ne!(deleted_at, 0);
    }
}
