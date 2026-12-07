//! Shape metadata read from a Hugging Face model's config.json.
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct ModelConfig {
    pub hidden_size: usize,
    pub num_hidden_layers: usize,
    pub num_attention_heads: usize,
    pub num_key_value_heads: usize,
    pub head_dim: usize,
    pub vocab_size: usize,
    pub max_position_embeddings: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigError {
    Json(String),
    Invalid(&'static str),
    CapacityOverflow,
}

impl ModelConfig {
    pub fn parse(json: &str) -> Result<Self, ConfigError> {
        let config: Self =
            serde_json::from_str(json).map_err(|e| ConfigError::Json(e.to_string()))?;
        config.validate()?;
        Ok(config)
    }

    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.hidden_size == 0
            || self.num_hidden_layers == 0
            || self.num_attention_heads == 0
            || self.num_key_value_heads == 0
            || self.head_dim == 0
            || self.vocab_size == 0
            || self.max_position_embeddings == 0
        {
            return Err(ConfigError::Invalid("model dimensions must be positive"));
        }
        if !self
            .num_attention_heads
            .is_multiple_of(self.num_key_value_heads)
        {
            return Err(ConfigError::Invalid(
                "attention heads must be divisible by KV heads",
            ));
        }
        // Attention projection width can differ from the residual hidden size.
        self.num_attention_heads
            .checked_mul(self.head_dim)
            .ok_or(ConfigError::CapacityOverflow)?;
        Ok(())
    }

    /// Number of f32 scalars needed for keys and values at `positions` tokens.
    pub fn kv_elements(&self, positions: usize) -> Result<usize, ConfigError> {
        self.validate()?;
        if positions > self.max_position_embeddings {
            return Err(ConfigError::Invalid(
                "KV capacity exceeds model context length",
            ));
        }
        [
            2,
            self.num_hidden_layers,
            positions,
            self.num_key_value_heads,
            self.head_dim,
        ]
        .into_iter()
        .try_fold(1usize, |size, dim| {
            size.checked_mul(dim).ok_or(ConfigError::CapacityOverflow)
        })
    }
}
