use crate::error::{Error, Result};
use alloy::primitives::{Bytes, U256};

use super::abi::*;
use super::diamond::{parse_bounded_usize, ContractClient};

impl ContractClient {
    pub async fn get_models(&self, offset: u64, limit: u64) -> Result<Vec<[u8; 32]>> {
        let registry = IModelRegistry::new(self.diamond_address, &self.provider);
        let result = registry
            .getActiveModelIds(U256::from(offset), U256::from(limit))
            .call()
            .await
            .map_err(|e| Error::sdk("contract_call", format!("Failed to get models: {}", e)))?;

        Ok(result.modelIds.iter().map(|id| id.0).collect())
    }

    pub async fn get_model(&self, model_id: [u8; 32]) -> Result<super::ModelInfo> {
        let registry = IModelRegistry::new(self.diamond_address, &self.provider);
        let result = registry
            .getModel(model_id.into())
            .call()
            .await
            .map_err(|e| Error::sdk("contract_call", format!("Failed to get model: {}", e)))?;

        Ok(super::ModelInfo {
            id: result._0.id.0,
            name: result._0.name,
            owner: result._0.owner,
            stake: result._0.stake,
            is_active: !result._0.isDeleted,
        })
    }

    pub async fn get_model_name(&self, model_id: [u8; 32]) -> Result<Option<String>> {
        use alloy::primitives::keccak256;
        use alloy::providers::Provider;

        let selector = &keccak256("getModel(bytes32)".as_bytes())[..4];
        let mut calldata = Vec::with_capacity(4 + 32);
        calldata.extend_from_slice(selector);
        calldata.extend_from_slice(&model_id);

        let tx = alloy::rpc::types::TransactionRequest::default()
            .to(self.diamond_address)
            .input(Bytes::from(calldata).into());

        let result = self
            .provider
            .call(&tx)
            .await
            .map_err(|e| Error::sdk("contract_call", format!("Failed to get model: {}", e)))?;

        let data = result.as_ref();
        if data.len() < 256 {
            return Ok(None);
        }

        if data.len() < 224 {
            return Ok(None);
        }

        let name_offset =
            match parse_bounded_usize(&data[160..192], "model name offset", data.len()) {
                Ok(v) => v,
                Err(_) => return Ok(None),
            };
        let actual_offset = 32 + name_offset;

        if actual_offset + 32 > data.len() {
            return Ok(None);
        }

        let name_len = match parse_bounded_usize(
            &data[actual_offset..actual_offset + 32],
            "model name length",
            200,
        ) {
            Ok(v) => v,
            Err(_) => return Ok(None),
        };

        if name_len == 0 || name_len > 200 || actual_offset + 32 + name_len > data.len() {
            return Ok(None);
        }

        let name =
            String::from_utf8_lossy(&data[actual_offset + 32..actual_offset + 32 + name_len])
                .trim_matches('\0')
                .to_string();

        if name.is_empty() {
            return Ok(None);
        }

        Ok(Some(name))
    }

    pub async fn get_model_count(&self) -> Result<u64> {
        let models = self.get_models(0, 1000).await?;
        Ok(models.len() as u64)
    }
}
