mod crypto;
mod persistent;
mod protocol;
mod session_init;
mod signing;
mod tcp;
mod types;

pub use protocol::TcpContext;
pub use signing::MorRpc;
pub use types::{
    RpcError, RpcMessage, RpcResponse, SessionInitRes, SessionPromptReq, SessionPromptReqUnsigned,
    SessionPromptRes, SessionReportReq, SessionReportReqUnsigned, SessionReportRes, SessionReq,
    SessionReqUnsigned,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sign() {
        let rpc = MorRpc::new("0x0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef")
            .unwrap();

        let params = SessionPromptReqUnsigned {
            sessionid: "0x123".to_string(),
            message: "test".to_string(),
            timestamp: 1234567890,
        };

        let sig = rpc.sign(&params).unwrap();
        assert!(sig.starts_with("0x"));
        assert_eq!(sig.len(), 132);
    }
}
