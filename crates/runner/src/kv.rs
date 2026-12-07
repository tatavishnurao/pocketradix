//! Flat [layer, position, KV head, dimension] key and value arrays.
use crate::config::{ConfigError, ModelConfig};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KvError {
    Config(ConfigError),
    OutOfBounds,
    WrongHeadWidth,
}

#[derive(Debug)]
pub struct FlatKv {
    layers: usize,
    positions: usize,
    heads: usize,
    width: usize,
    keys: Vec<f32>,
    values: Vec<f32>,
}
impl FlatKv {
    pub fn new(config: &ModelConfig, positions: usize) -> Result<Self, KvError> {
        let elements = config.kv_elements(positions).map_err(KvError::Config)?;
        let half = elements / 2;
        Ok(Self {
            layers: config.num_hidden_layers,
            positions,
            heads: config.num_key_value_heads,
            width: config.head_dim,
            keys: vec![0.0; half],
            values: vec![0.0; half],
        })
    }
    pub fn capacity(&self) -> usize {
        self.positions
    }
    pub fn bytes(&self) -> usize {
        (self.keys.len() + self.values.len()) * std::mem::size_of::<f32>()
    }
    fn range(
        &self,
        layer: usize,
        position: usize,
        head: usize,
    ) -> Result<std::ops::Range<usize>, KvError> {
        if layer >= self.layers || position >= self.positions || head >= self.heads {
            return Err(KvError::OutOfBounds);
        }
        let start = ((layer * self.positions + position) * self.heads + head) * self.width;
        Ok(start..start + self.width)
    }
    pub fn write(
        &mut self,
        layer: usize,
        position: usize,
        head: usize,
        key: &[f32],
        value: &[f32],
    ) -> Result<(), KvError> {
        if key.len() != self.width || value.len() != self.width {
            return Err(KvError::WrongHeadWidth);
        }
        let range = self.range(layer, position, head)?;
        self.keys[range.clone()].copy_from_slice(key);
        self.values[range].copy_from_slice(value);
        Ok(())
    }
    pub fn read(
        &self,
        layer: usize,
        position: usize,
        head: usize,
    ) -> Result<(&[f32], &[f32]), KvError> {
        let range = self.range(layer, position, head)?;
        Ok((&self.keys[range.clone()], &self.values[range]))
    }
}
