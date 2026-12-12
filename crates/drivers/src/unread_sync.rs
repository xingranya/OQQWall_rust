use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};

use oqqwall_rust_core::{IngressId, derive_ingress_id};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

/// 离线未读消息最大回溯窗口（48 小时），避免把陈年旧聊天误收为新投稿。
pub const UNREAD_SYNC_MAX_LOOKBACK_MS: i64 = 48 * 60 * 60 * 1000;
/// 允许时钟或顺序轻微抖动的宽限（5 秒），具体重复由 message_id / ingress_id 精确过滤。
pub const UNREAD_SYNC_JITTER_MS: i64 = 5_000;
/// 每次上线拉取最近会话条数。
pub const UNREAD_SYNC_RECENT_CONTACT_COUNT: usize = 50;
/// 每个存在未读的私聊会话最多拉取的历史消息数。
pub const UNREAD_SYNC_HISTORY_COUNT: usize = 20;
/// 持久化记录的已处理私聊消息 ID 上限。
const MAX_PROCESSED_MSG_KEYS: usize = 4096;
/// 持久化记录的联系人水线上限。
const MAX_USER_WATERMARKS: usize = 4096;

/// NapCat NTQQ ChatType 常量：1 = 好友私聊，100 = 群临时私聊。
const CHAT_TYPE_C2C: i64 = 1;
const CHAT_TYPE_TEMP_C2C_FROM_GROUP: i64 = 100;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct UnreadSyncSnapshot {
    /// key = "{account_id}:{user_id}" -> 最近已同步/已处理私聊时间戳（ms）
    user_watermarks_ms: HashMap<String, i64>,
    /// 最近已处理过的私聊消息键 "{account_id}:{user_id}:{message_id}"（FIFO 有界）
    processed_msg_keys: Vec<String>,
}

/// 持久化未读同步水线与已处理消息去重账本（独立 JSON 文件，不改变核心 bincode schema）。
#[derive(Debug, Default)]
pub struct UnreadSyncStore {
    path: PathBuf,
    user_watermarks_ms: HashMap<String, i64>,
    processed_order: VecDeque<String>,
    processed_set: HashSet<String>,
    dirty: bool,
}

impl UnreadSyncStore {
    pub fn load_from_data_dir(data_dir: impl AsRef<Path>) -> Self {
        let path = data_dir.as_ref().join("unread_sync_state.json");
        Self::load(path)
    }

    pub fn load(path: PathBuf) -> Self {
        let mut store = Self {
            path,
            ..Self::default()
        };
        let Ok(bytes) = fs::read(&store.path) else {
            return store;
        };
        let Ok(snapshot) = serde_json::from_slice::<UnreadSyncSnapshot>(&bytes) else {
            return store;
        };
        store.user_watermarks_ms = snapshot.user_watermarks_ms;
        for key in snapshot.processed_msg_keys {
            if store.processed_set.insert(key.clone()) {
                store.processed_order.push_back(key);
            }
        }
        store.enforce_limits();
        store
    }

    pub fn user_watermark_ms(&self, account_id: &str, user_id: &str) -> i64 {
        let key = user_watermark_key(account_id, user_id);
        self.user_watermarks_ms.get(&key).copied().unwrap_or(0)
    }

    pub fn contains_message(&self, account_id: &str, user_id: &str, message_id: &str) -> bool {
        let key = private_message_key(account_id, user_id, message_id);
        self.processed_set.contains(&key)
    }

    pub fn record_message(
        &mut self,
        account_id: &str,
        user_id: &str,
        message_id: &str,
        timestamp_ms: i64,
    ) {
        let wm_key = user_watermark_key(account_id, user_id);
        let entry = self.user_watermarks_ms.entry(wm_key).or_insert(0);
        if timestamp_ms > *entry {
            *entry = timestamp_ms;
            self.dirty = true;
        }
        let msg_id = message_id.trim();
        if !msg_id.is_empty() && msg_id != "0" {
            let msg_key = private_message_key(account_id, user_id, msg_id);
            if self.processed_set.insert(msg_key.clone()) {
                self.processed_order.push_back(msg_key);
                self.dirty = true;
            }
        }
        self.enforce_limits();
    }

    pub fn save_if_dirty(&mut self) -> Result<(), String> {
        if !self.dirty {
            return Ok(());
        }
        if let Some(parent) = self.path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)
                    .map_err(|err| format!("create unread sync dir failed: {}", err))?;
            }
        }
        let snapshot = UnreadSyncSnapshot {
            user_watermarks_ms: self.user_watermarks_ms.clone(),
            processed_msg_keys: self.processed_order.iter().cloned().collect(),
        };
        let encoded = serde_json::to_vec_pretty(&snapshot)
            .map_err(|err| format!("serialize unread sync state failed: {}", err))?;
        let tmp_path = self.path.with_extension("json.tmp");
        fs::write(&tmp_path, encoded)
            .map_err(|err| format!("write unread sync tmp failed: {}", err))?;
        fs::rename(&tmp_path, &self.path)
            .map_err(|err| format!("rename unread sync state failed: {}", err))?;
        self.dirty = false;
        Ok(())
    }

    fn enforce_limits(&mut self) {
        while self.processed_order.len() > MAX_PROCESSED_MSG_KEYS {
            if let Some(oldest) = self.processed_order.pop_front() {
                self.processed_set.remove(&oldest);
            }
        }
        if self.user_watermarks_ms.len() > MAX_USER_WATERMARKS {
            let mut entries: Vec<(String, i64)> = self
                .user_watermarks_ms
                .iter()
                .map(|(k, v)| (k.clone(), *v))
                .collect();
            entries.sort_by_key(|(_, ts)| *ts);
            let remove_count = entries.len().saturating_sub(MAX_USER_WATERMARKS);
            for (key, _) in entries.into_iter().take(remove_count) {
                self.user_watermarks_ms.remove(&key);
            }
        }
    }
}

pub fn user_watermark_key(account_id: &str, user_id: &str) -> String {
    format!("{}:{}", account_id.trim(), user_id.trim())
}

pub fn private_message_key(account_id: &str, user_id: &str, message_id: &str) -> String {
    format!(
        "{}:{}:{}",
        account_id.trim(),
        user_id.trim(),
        message_id.trim()
    )
}

#[derive(Debug, Clone)]
pub struct RecentPrivateContact {
    pub peer_uin: String,
    pub peer_name: String,
    pub msg_time_ms: i64,
    pub latest_msg: Option<Value>,
}

/// 解析 NapCat `get_recent_contact` 返回的最近会话列表，筛选出可能存在未读的私聊对象。
pub fn extract_recent_private_contacts(
    data: &Value,
    self_id: &str,
    now_ms: i64,
) -> Vec<RecentPrivateContact> {
    let Some(items) = data.as_array() else {
        return Vec::new();
    };
    let cutoff_ms = now_ms.saturating_sub(UNREAD_SYNC_MAX_LOOKBACK_MS);
    let mut seen_peers = HashSet::new();
    let mut out = Vec::new();

    for item in items {
        let chat_type = value_i64(item.get("chatType")).unwrap_or_default();
        if chat_type != CHAT_TYPE_C2C && chat_type != CHAT_TYPE_TEMP_C2C_FROM_GROUP {
            continue;
        }
        let Some(peer_uin) = value_string(item.get("peerUin")) else {
            continue;
        };
        if peer_uin.is_empty() || peer_uin == self_id || !seen_peers.insert(peer_uin.clone()) {
            continue;
        }
        let latest_msg = item.get("lastestMsg").filter(|v| v.is_object()).cloned();
        let msg_time_ms = value_timestamp_ms(item.get("msgTime"))
            .or_else(|| {
                latest_msg
                    .as_ref()
                    .and_then(|msg| value_timestamp_ms(msg.get("time")))
            })
            .unwrap_or(0);
        if msg_time_ms > 0 && msg_time_ms < cutoff_ms {
            continue;
        }
        // 如果该私聊会话最新一条就是机器人自己发出的回复，说明对方尚无更新的未读消息。
        if let Some(latest) = latest_msg.as_ref() {
            if is_self_authored_message(latest, self_id) {
                continue;
            }
        }
        let peer_name = value_string(item.get("peerName"))
            .or_else(|| value_string(item.get("sendNickName")))
            .unwrap_or_default();
        out.push(RecentPrivateContact {
            peer_uin,
            peer_name,
            msg_time_ms,
            latest_msg,
        });
    }

    out.sort_by_key(|c| c.msg_time_ms);
    out
}

#[derive(Debug, Clone)]
pub struct NormalizedHistoryMessage {
    pub is_self: bool,
    pub message_id: String,
    pub timestamp_ms: i64,
    pub event: Value,
}

/// 将 `get_friend_msg_history` 或 `lastestMsg` 返回的原始消息规范化为标准 OneBot v11 私聊事件。
pub fn normalize_history_private_event(
    raw: &Value,
    self_id: &str,
    peer_uin: &str,
    fallback_name: &str,
) -> Option<NormalizedHistoryMessage> {
    let obj = raw.as_object()?;
    let is_self = is_self_authored_message(raw, self_id);
    let message_id = value_string(obj.get("message_id"))
        .or_else(|| value_string(obj.get("msg_id")))
        .or_else(|| value_string(obj.get("real_id")))
        .unwrap_or_default();
    let timestamp_ms = value_timestamp_ms(obj.get("time")).unwrap_or(0);

    let mut normalized: Map<String, Value> = obj.clone();
    normalized.insert(
        "post_type".to_string(),
        Value::String(if is_self {
            "message_sent".to_string()
        } else {
            "message".to_string()
        }),
    );
    normalized.insert(
        "message_type".to_string(),
        Value::String("private".to_string()),
    );
    normalized.insert("self_id".to_string(), Value::String(self_id.to_string()));
    if !is_self {
        normalized.insert("user_id".to_string(), Value::String(peer_uin.to_string()));
    }
    if !message_id.is_empty() {
        normalized.insert("message_id".to_string(), Value::String(message_id.clone()));
    }
    if !normalized.contains_key("sender") || !normalized["sender"].is_object() {
        let sender_uid = if is_self { self_id } else { peer_uin };
        normalized.insert(
            "sender".to_string(),
            json!({
                "user_id": sender_uid,
                "nickname": fallback_name,
            }),
        );
    } else if !fallback_name.is_empty() {
        if let Some(sender_obj) = normalized
            .get_mut("sender")
            .and_then(|value| value.as_object_mut())
        {
            let nick_missing = sender_obj
                .get("nickname")
                .and_then(|v| v.as_str())
                .map(|s| s.trim().is_empty())
                .unwrap_or(true);
            if nick_missing && !is_self {
                sender_obj.insert(
                    "nickname".to_string(),
                    Value::String(fallback_name.to_string()),
                );
            }
        }
    }

    Some(NormalizedHistoryMessage {
        is_self,
        message_id,
        timestamp_ms,
        event: Value::Object(normalized),
    })
}

/// 从单个私聊会话的历史记录中，严格筛选出“机器人最后回复之后、尚未处理过、在回溯窗口内”的对方私聊消息（按从旧到新顺序）。
#[allow(clippy::too_many_arguments)]
pub fn select_missed_private_messages(
    raw_messages: &[Value],
    self_id: &str,
    peer_uin: &str,
    fallback_name: &str,
    now_ms: i64,
    last_ingested_or_synced_ms: i64,
    known_ingress_ids: &HashSet<IngressId>,
    submitted_message_keys: &HashSet<String>,
    store: &UnreadSyncStore,
) -> Vec<NormalizedHistoryMessage> {
    let mut normalized: Vec<(usize, NormalizedHistoryMessage)> = raw_messages
        .iter()
        .enumerate()
        .filter_map(|(idx, raw)| {
            normalize_history_private_event(raw, self_id, peer_uin, fallback_name)
                .map(|msg| (idx, msg))
        })
        .collect();

    // 按时间戳升序，同秒保持接口返回的原顺序，确保先旧后新。
    normalized.sort_by_key(|(idx, msg)| (msg.timestamp_ms, *idx));

    // 找到最后一条机器人自己发出的消息位置；其之前的对方消息均视为已回复/已历史。
    let start_idx = normalized
        .iter()
        .rposition(|(_, msg)| msg.is_self)
        .map(|pos| pos + 1)
        .unwrap_or(0);

    let lookback_cutoff_ms = now_ms.saturating_sub(UNREAD_SYNC_MAX_LOOKBACK_MS);
    let min_ts_ms = if last_ingested_or_synced_ms > 0 {
        last_ingested_or_synced_ms
            .saturating_sub(UNREAD_SYNC_JITTER_MS)
            .max(lookback_cutoff_ms)
    } else {
        lookback_cutoff_ms
    };

    let mut dedup_batch = HashSet::new();
    let mut missed = Vec::new();
    for (_, msg) in normalized.into_iter().skip(start_idx) {
        if msg.is_self {
            continue;
        }
        let msg_id = msg.message_id.trim();
        if msg_id.is_empty() || msg_id == "0" {
            continue;
        }
        if msg.timestamp_ms > 0 && msg.timestamp_ms < min_ts_ms {
            continue;
        }
        if !dedup_batch.insert(msg_id.to_string()) {
            continue;
        }
        let ingress_id = derive_ingress_id(&[
            self_id.as_bytes(),
            peer_uin.as_bytes(),
            peer_uin.as_bytes(),
            msg_id.as_bytes(),
        ]);
        if known_ingress_ids.contains(&ingress_id) {
            continue;
        }
        let submitted_key = format!("{}\x1f{}\x1f{}", self_id, peer_uin, msg_id);
        if submitted_message_keys.contains(&submitted_key) {
            continue;
        }
        if store.contains_message(self_id, peer_uin, msg_id) {
            continue;
        }
        missed.push(msg);
    }

    missed
}

fn is_self_authored_message(raw: &Value, self_id: &str) -> bool {
    if raw.get("post_type").and_then(|v| v.as_str()) == Some("message_sent") {
        return true;
    }
    if let Some(sender_uid) = raw
        .get("sender")
        .and_then(|s| s.get("user_id"))
        .and_then(|v| value_string(Some(v)))
    {
        if sender_uid == self_id {
            return true;
        }
    }
    if let Some(uid) = value_string(raw.get("user_id")) {
        if uid == self_id {
            return true;
        }
    }
    false
}

fn value_string(value: Option<&Value>) -> Option<String> {
    let value = value?;
    match value {
        Value::String(text) => {
            let trimmed = text.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            }
        }
        Value::Number(num) => Some(num.to_string()),
        _ => None,
    }
}

fn value_i64(value: Option<&Value>) -> Option<i64> {
    let value = value?;
    match value {
        Value::Number(num) => num.as_i64(),
        Value::String(text) => text.trim().parse::<i64>().ok(),
        _ => None,
    }
}

fn value_timestamp_ms(value: Option<&Value>) -> Option<i64> {
    let raw = value_i64(value)?;
    if raw <= 0 {
        return None;
    }
    if raw < 10_000_000_000 {
        Some(raw.saturating_mul(1000))
    } else {
        Some(raw)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_only_recent_private_contacts_not_replied_by_self() {
        let now_ms = 1_750_000_000_000i64;
        let recent_sec = (now_ms / 1000) - 600;
        let old_sec = (now_ms / 1000) - 72 * 3600;
        let data = json!([
            {
                "chatType": 2,
                "peerUin": "1030826806",
                "msgTime": recent_sec.to_string(),
                "peerName": "审核群",
                "lastestMsg": { "user_id": 111, "sender": { "user_id": 111 } }
            },
            {
                "chatType": 1,
                "peerUin": "20001",
                "msgTime": recent_sec.to_string(),
                "peerName": "同学甲",
                "lastestMsg": {
                    "message_id": 1001,
                    "user_id": 20001,
                    "sender": { "user_id": 20001, "nickname": "同学甲" },
                    "time": recent_sec
                }
            },
            {
                "chatType": 1,
                "peerUin": "20002",
                "msgTime": recent_sec.to_string(),
                "peerName": "已回复同学",
                "lastestMsg": {
                    "message_id": 1002,
                    "post_type": "message_sent",
                    "user_id": 3551827003i64,
                    "sender": { "user_id": 3551827003i64 },
                    "time": recent_sec
                }
            },
            {
                "chatType": 1,
                "peerUin": "20003",
                "msgTime": old_sec.to_string(),
                "peerName": "三天前老同学",
                "lastestMsg": {
                    "message_id": 1003,
                    "user_id": 20003,
                    "sender": { "user_id": 20003 },
                    "time": old_sec
                }
            }
        ]);

        let contacts = extract_recent_private_contacts(&data, "3551827003", now_ms);
        assert_eq!(contacts.len(), 1);
        assert_eq!(contacts[0].peer_uin, "20001");
        assert_eq!(contacts[0].peer_name, "同学甲");
    }

    #[test]
    fn selects_only_missed_messages_after_last_bot_reply_and_dedups() {
        let now_ms = 1_750_000_000_000i64;
        let base_sec = (now_ms / 1000) - 300;
        let raw_messages = vec![
            json!({
                "message_id": 500,
                "time": base_sec - 100,
                "user_id": 20001,
                "sender": { "user_id": 20001, "nickname": "同学甲" },
                "raw_message": "上次已回复过的投稿"
            }),
            json!({
                "message_id": 501,
                "time": base_sec - 50,
                "user_id": 3551827003i64,
                "sender": { "user_id": 3551827003i64 },
                "raw_message": "已收到"
            }),
            json!({
                "message_id": 502,
                "time": base_sec,
                "user_id": 20001,
                "sender": { "user_id": 20001, "nickname": "同学甲" },
                "raw_message": "已经被 core 收过的消息"
            }),
            json!({
                "message_id": 504,
                "time": base_sec + 20,
                "user_id": 20001,
                "sender": { "user_id": 20001, "nickname": "同学甲" },
                "raw_message": "离线第二条"
            }),
            json!({
                "message_id": 503,
                "time": base_sec + 10,
                "user_id": 20001,
                "sender": { "user_id": 20001, "nickname": "同学甲" },
                "raw_message": "离线第一条"
            }),
        ];

        let mut known_ingress = HashSet::new();
        known_ingress.insert(derive_ingress_id(&[
            b"3551827003",
            b"20001",
            b"20001",
            b"502",
        ]));
        let submitted_keys = HashSet::new();
        let store = UnreadSyncStore::default();

        let missed = select_missed_private_messages(
            &raw_messages,
            "3551827003",
            "20001",
            "同学甲",
            now_ms,
            0,
            &known_ingress,
            &submitted_keys,
            &store,
        );

        assert_eq!(missed.len(), 2);
        assert_eq!(missed[0].message_id, "503");
        assert_eq!(missed[1].message_id, "504");
        assert_eq!(
            missed[0].event.get("post_type").and_then(|v| v.as_str()),
            Some("message")
        );
        assert_eq!(
            missed[0].event.get("message_type").and_then(|v| v.as_str()),
            Some("private")
        );
    }

    #[test]
    fn unread_store_persists_and_prevents_reprocessing() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../tmp")
            .join(format!("unread_sync_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut store = UnreadSyncStore::load_from_data_dir(&dir);
        store.record_message("3551827003", "20001", "9001", 1_750_000_000_000);
        store.save_if_dirty().expect("save unread sync state");

        let reloaded = UnreadSyncStore::load_from_data_dir(&dir);
        assert!(reloaded.contains_message("3551827003", "20001", "9001"));
        assert_eq!(
            reloaded.user_watermark_ms("3551827003", "20001"),
            1_750_000_000_000
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
