use super::*;
use crate::domains::chat::{catalog::CatalogVersion, model::GIB};

fn variant() -> ModelVariant {
    ModelVariant {
        id: "Q4_K_M.gguf".into(),
        quantization: "Q4_K_M".into(),
        runtime: "llama.cpp".into(),
        artifact_source: "https://modelscope.cn/Qwen/Qwen3-8B/resolve/master/model.gguf".into(),
        expected_sha256: format!("sha256:{}", "a".repeat(64)),
        ram_bytes: GIB,
        vram_bytes: 0,
        disk_bytes: GIB,
        file_size_bytes: Some(1),
    }
}

fn preference() -> SavedModelPreference {
    let selection = CatalogSelection {
        name: "Qwen3-8B".into(),
        preset: Some("qwen3-8b".into()),
        version: CatalogVersion {
            name: "Qwen3-8B".into(),
            model: "Qwen/Qwen3-8B".into(),
            source: "modelscope".into(),
            revision: "master".into(),
            resource_url: "https://modelscope.cn/models/Qwen/Qwen3-8B?token=do-not-save".into(),
            variants: vec![variant()],
            verified_variants: Vec::new(),
        },
    };
    let mut preference = SavedModelPreference::from_selection(&selection);
    preference.variant_id = Some(variant().id);
    preference.checksum = Some(variant().expected_sha256);
    preference
}

#[test]
fn preference_round_trip_keeps_identity_but_never_contains_runtime_credentials() {
    let mut preference = preference();
    preference.deployment_task_id = Some("c9471f6d-649f-464d-8a3d-1ab02be7bcf9".into());
    let serialized = serde_json::to_string(&preference).expect("偏好序列化");
    let restored: SavedModelPreference = serde_json::from_str(&serialized).expect("偏好反序列化");

    assert_eq!(restored, preference);
    assert!(restored.is_valid());
    assert!(!serialized.contains("local_path"));
    assert!(!serialized.contains("artifact_source"));
    assert!(!serialized.contains("token"));
    assert!(!serialized.contains("do-not-save"));
    assert!(!serialized.contains("conversation"));
}

#[test]
fn invalid_or_incomplete_saved_identity_is_rejected_safely() {
    let mut invalid = preference();
    invalid.checksum = Some("not-a-checksum".into());
    assert!(!invalid.is_valid());

    let mut invalid_task = preference();
    invalid_task.deployment_task_id = Some("../deployment".into());
    assert!(!invalid_task.is_valid());

    let mut invalid_source = preference();
    invalid_source.source = "file".into();
    assert!(!invalid_source.is_valid());

    let mut incomplete_variant = preference();
    incomplete_variant.checksum = None;
    assert!(!incomplete_variant.is_valid());
}

#[test]
fn variant_identity_requires_both_variant_id_and_checksum() {
    let preference = preference();
    assert!(preference.matches_variant(&variant()));

    let mut changed = variant();
    changed.expected_sha256 = format!("sha256:{}", "b".repeat(64));
    assert!(!preference.matches_variant(&changed));
    changed.expected_sha256 = variant().expected_sha256;
    changed.id = "Q5_K_M.gguf".into();
    assert!(!preference.matches_variant(&changed));
}
