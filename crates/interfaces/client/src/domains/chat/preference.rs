//! 本机客户端最近选择的模型偏好；不保存会话、访问凭据或运行路径。

use super::{catalog::CatalogSelection, model::ModelVariant};
use serde::{Deserialize, Serialize};

/// 仅用于恢复目录身份、精确 Variant 摘要与对应部署任务。
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SavedModelPreference {
    pub(super) name: String,
    pub(super) preset_id: Option<String>,
    pub(super) model: String,
    pub(super) source: String,
    pub(super) revision: String,
    pub(super) variant_id: Option<String>,
    pub(super) checksum: Option<String>,
    pub(super) deployment_task_id: Option<String>,
    pub(super) restore_attempted: bool,
    pub(super) user_cancelled: bool,
}

impl SavedModelPreference {
    /// 从用户确认的目录快照创建本地偏好；制品摘要在 Variant 确认后补充。
    pub(super) fn from_selection(selection: &CatalogSelection) -> Self {
        Self {
            name: selection.name.clone(),
            preset_id: selection.preset.clone(),
            model: selection.version.model.clone(),
            source: selection.version.source.clone(),
            revision: selection.version.revision.clone(),
            variant_id: None,
            checksum: None,
            deployment_task_id: None,
            restore_attempted: false,
            user_cancelled: false,
        }
    }

    /// 拒绝损坏的本机偏好，外部目录字段仍由新鲜状态接口再次校验。
    pub(super) fn is_valid(&self) -> bool {
        !self.name.trim().is_empty()
            && !self.model.trim().is_empty()
            && !self.revision.trim().is_empty()
            && matches!(
                self.source.as_str(),
                "modelscope" | "hf-mirror" | "huggingface"
            )
            && match (&self.variant_id, &self.checksum) {
                (None, None) => true,
                (Some(variant_id), Some(checksum)) => {
                    !variant_id.trim().is_empty()
                        && super::model::valid_digest(checksum)
                        && checksum.starts_with("sha256:")
                }
                _ => false,
            }
            && self
                .deployment_task_id
                .as_deref()
                .is_none_or(valid_deployment_task_id)
    }

    /// 从本机身份和新鲜目录清单重建选择；不恢复缓存的工件路径或下载地址。
    pub(super) fn selection(&self, variants: Vec<ModelVariant>) -> CatalogSelection {
        let host = match self.source.as_str() {
            "modelscope" => "modelscope.cn",
            "hf-mirror" => "hf-mirror.com",
            _ => "huggingface.co",
        };
        CatalogSelection {
            name: self.name.clone(),
            preset: self.preset_id.clone(),
            version: super::catalog::CatalogVersion {
                name: self.name.clone(),
                model: self.model.clone(),
                source: self.source.clone(),
                revision: self.revision.clone(),
                resource_url: format!("https://{host}/{}", self.model),
                variants,
                verified_variants: Vec::new(),
            },
        }
    }

    /// 比较新鲜目录快照中的 Variant ID 与完整 SHA-256 摘要。
    pub(super) fn matches_variant(&self, variant: &ModelVariant) -> bool {
        self.variant_id.as_deref() == Some(variant.id.as_str())
            && self
                .checksum
                .as_deref()
                .is_some_and(|checksum| checksum.eq_ignore_ascii_case(&variant.expected_sha256))
    }
}

fn valid_deployment_task_id(value: &str) -> bool {
    value.len() == 36
        && value.bytes().enumerate().all(|(index, byte)| match index {
            8 | 13 | 18 | 23 => byte == b'-',
            _ => byte.is_ascii_hexdigit(),
        })
        && value
            .bytes()
            .any(|byte| byte.is_ascii_hexdigit() && byte != b'0')
}

#[cfg(test)]
#[path = "preference_tests.rs"]
mod tests;
