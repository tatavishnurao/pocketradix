use runner::{
    config::{ConfigError, ModelConfig},
    kv::{FlatKv, KvError},
};
fn config() -> ModelConfig {
    ModelConfig {
        hidden_size: 1024,
        num_hidden_layers: 2,
        num_attention_heads: 16,
        num_key_value_heads: 8,
        head_dim: 128,
        vocab_size: 151936,
        max_position_embeddings: 16,
    }
}
#[test]
fn model_config_accepts_separate_attention_width_and_rejects_bad_shapes() {
    let json = r#"{"hidden_size":1024,"num_hidden_layers":2,"num_attention_heads":16,"num_key_value_heads":8,"head_dim":128,"vocab_size":151936,"max_position_embeddings":16,"model_type":"qwen3"}"#;
    assert_eq!(ModelConfig::parse(json).unwrap(), config());
    assert_eq!(config().kv_elements(4).unwrap(), 2 * 2 * 4 * 8 * 128);
    assert!(matches!(
        config().kv_elements(17),
        Err(ConfigError::Invalid(_))
    ));
    let mut bad = config();
    bad.num_key_value_heads = 3;
    assert!(matches!(bad.validate(), Err(ConfigError::Invalid(_))));
    assert!(ModelConfig::parse("{}").is_err());
}
#[test]
fn flat_kv_keeps_layers_positions_and_heads_independent() {
    let mut kv = FlatKv::new(&config(), 4).unwrap();
    assert_eq!(kv.bytes(), 2 * 2 * 4 * 8 * 128 * 4);
    let first = vec![1.0; 128];
    let second = vec![2.0; 128];
    kv.write(1, 3, 7, &first, &second).unwrap();
    assert_eq!(
        kv.read(1, 3, 7).unwrap(),
        (first.as_slice(), second.as_slice())
    );
    assert_eq!(kv.read(0, 3, 7).unwrap().0, &[0.0; 128]);
    assert_eq!(kv.read(1, 2, 7).unwrap().0, &[0.0; 128]);
    assert_eq!(kv.read(1, 3, 6).unwrap().0, &[0.0; 128]);
    assert_eq!(
        kv.write(1, 4, 7, &first, &second),
        Err(KvError::OutOfBounds)
    );
    assert_eq!(
        kv.write(1, 3, 7, &[1.0], &second),
        Err(KvError::WrongHeadWidth)
    );
    assert_eq!(kv.read(1, 3, 7).unwrap().0, first);
}
