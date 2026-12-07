//! Inspect a local Hugging Face config before loading model weights.
use runner::config::ModelConfig;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args()
        .nth(1)
        .ok_or("usage: cargo run -p runner -- <model-dir>/config.json")?;
    let json = std::fs::read_to_string(path)?;
    let config =
        ModelConfig::parse(&json).map_err(|e| format!("invalid model configuration: {e:?}"))?;
    let elements = config
        .kv_elements(config.max_position_embeddings)
        .map_err(|e| format!("invalid KV capacity: {e:?}"))?;
    println!(
        "layers={} attention_heads={} kv_heads={} head_dim={} vocabulary={} max_positions={} full_context_f32_kv_bytes={}",
        config.num_hidden_layers,
        config.num_attention_heads,
        config.num_key_value_heads,
        config.head_dim,
        config.vocab_size,
        config.max_position_embeddings,
        elements
            .checked_mul(std::mem::size_of::<f32>())
            .ok_or("KV byte size overflow")?
    );
    Ok(())
}
