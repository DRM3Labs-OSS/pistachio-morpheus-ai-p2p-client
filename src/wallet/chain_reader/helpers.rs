//! Bucketing and formatting helpers for the chain-only wallet reader.

use alloy::primitives::U256;

use crate::contracts::SessionInfo;

use super::types::{EnumeratedSession, SessionEnumeration};

pub(super) fn bucket_session_infos(infos: Vec<SessionInfo>, partial: bool) -> SessionEnumeration {
    let now_secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let now_u256 = U256::from(now_secs);
    let mut out = SessionEnumeration {
        partial,
        ..Default::default()
    };

    for s in infos {
        if s.closed_at != U256::ZERO {
            continue;
        }
        let ends_at_secs = s.ends_at.try_into().unwrap_or(u64::MAX);
        let entry = EnumeratedSession {
            id: s.id,
            stake: s.stake,
            model_id: s.model_id,
            bid_id: s.bid_id,
            ends_at: ends_at_secs,
        };
        if s.ends_at > now_u256 {
            out.active.push(entry);
        } else {
            out.claimable.push(entry);
        }
    }

    out
}

/// Format wei as a decimal MOR string with 4 decimal places.
pub(super) fn wei_to_decimal(wei: U256) -> String {
    let mor_f = wei.to_string().parse::<f64>().unwrap_or(0.0) / 1e18;
    format!("{:.4}", mor_f)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wei_to_decimal_zero() {
        assert_eq!(wei_to_decimal(U256::ZERO), "0.0000");
    }

    #[test]
    fn wei_to_decimal_one_mor() {
        let one_mor = U256::from(1_000_000_000_000_000_000u128);
        assert_eq!(wei_to_decimal(one_mor), "1.0000");
    }

    #[test]
    fn wei_to_decimal_fractional() {
        let v = U256::from(3_258_400_000_000_000_000u128);
        assert_eq!(wei_to_decimal(v), "3.2584");
    }
}
