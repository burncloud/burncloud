//! Chat 对话记录的本地文件读写。

use super::{
    model::{ConversationModelIdentity, InferenceMetrics},
    state::ChatState,
};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub(super) struct ChatHistory {
    pub(super) active_conversation_id: Option<String>,
    #[serde(default)]
    pub(super) revision: u64,
    #[serde(default)]
    pub(super) next_conversation_number: u64,
    pub(super) conversations: Vec<StoredConversation>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub(super) struct StoredConversation {
    pub(super) id: String,
    pub(super) title: String,
    pub(super) model_id: Option<String>,
    #[serde(default)]
    pub(super) model_identity: Option<ConversationModelIdentity>,
    pub(super) messages: Vec<StoredMessage>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub(super) struct StoredMessage {
    pub(super) role: StoredRole,
    pub(super) content: String,
    pub(super) thinking: Option<String>,
    #[serde(default)]
    pub(super) metrics: Option<InferenceMetrics>,
    #[serde(default)]
    pub(super) model_identity: Option<ConversationModelIdentity>,
    #[serde(default = "completed_by_default")]
    pub(super) completed: bool,
}

// 缺少完成标记的旧记录按已完成处理，避免历史消息被误判为中断。
fn completed_by_default() -> bool {
    true
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum StoredRole {
    User,
    Assistant,
}

#[cfg(feature = "liveview")]
pub(super) fn local_history_enabled(_has_desktop_context: bool) -> bool {
    true
}

#[cfg(not(feature = "liveview"))]
pub(super) fn local_history_enabled(has_desktop_context: bool) -> bool {
    has_desktop_context
}

pub(super) fn load_state() -> io::Result<Option<ChatState>> {
    #[cfg(target_arch = "wasm32")]
    {
        Ok(None)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        load_state_from_path(&history_path()?)
    }
}

fn load_state_from_path(path: &Path) -> io::Result<Option<ChatState>> {
    load_from_path(path).map(|history| history.map(ChatState::from_history))
}

pub(super) async fn save(history: ChatHistory) -> io::Result<()> {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = history;
        Ok(())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        tokio::task::spawn_blocking(move || save_to_path(&history_path()?, &history))
            .await
            .map_err(io::Error::other)?
    }
}

fn history_path() -> io::Result<PathBuf> {
    dirs::data_local_dir()
        .map(|directory| directory.join("BurnCloud").join("chat-history.json"))
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "无法定位当前用户的本地数据目录"))
}

fn load_from_path(path: &Path) -> io::Result<Option<ChatHistory>> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

fn save_to_path(path: &Path, history: &ChatHistory) -> io::Result<()> {
    let directory = path
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "对话记录文件路径缺少父目录"))?;
    fs::create_dir_all(directory)?;
    let contents = serde_json::to_vec_pretty(history)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    // 临时文件与目标文件同目录，避免写入中断留下半份有效记录。
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_nanos();
    let temporary = directory.join(format!(".chat-history-{}-{nonce}.tmp", std::process::id()));
    let write_result = (|| {
        let mut file = File::create(&temporary)?;
        file.write_all(&contents)?;
        file.sync_all()?;
        fs::rename(&temporary, path)
    })();
    if let Err(error) = write_result {
        if let Err(cleanup_error) = fs::remove_file(&temporary) {
            if cleanup_error.kind() != io::ErrorKind::NotFound {
                tracing::warn!(%cleanup_error, path = %temporary.display(), "清理对话记录临时文件失败");
            }
        }
        return Err(error);
    }
    Ok(())
}

#[cfg(test)]
#[path = "history_tests.rs"]
mod tests;
