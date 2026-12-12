use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, OnceLock};

use tokio::sync::Notify;

const MAX_AVATAR_CACHE_ENTRIES: usize = 2048;
const MAX_AVATAR_CACHE_BYTES: usize = 32 * 1024 * 1024;

#[derive(Default)]
struct AvatarCacheState {
    entries: HashMap<String, Arc<[u8]>>,
    order: VecDeque<String>,
    current_bytes: usize,
    in_flight: HashMap<String, InFlightState>,
}

struct InFlightState {
    notify: Arc<Notify>,
    fetching: bool,
}

static AVATAR_CACHE: OnceLock<Mutex<AvatarCacheState>> = OnceLock::new();

fn cache() -> &'static Mutex<AvatarCacheState> {
    AVATAR_CACHE.get_or_init(|| Mutex::new(AvatarCacheState::default()))
}

fn lock_cache() -> std::sync::MutexGuard<'static, AvatarCacheState> {
    cache().lock().unwrap_or_else(|err| err.into_inner())
}

fn normalize_user_id(user_id: &str) -> Option<String> {
    let trimmed = user_id.trim();
    if trimmed.is_empty() || trimmed == "unknown" {
        return None;
    }
    Some(trimmed.to_string())
}

fn evict_if_needed(guard: &mut AvatarCacheState, max_entries: usize, max_bytes: usize) {
    while guard.entries.len() > max_entries || guard.current_bytes > max_bytes {
        let Some(oldest) = guard.order.pop_front() else {
            guard.entries.clear();
            guard.current_bytes = 0;
            break;
        };
        if let Some(removed) = guard.entries.remove(&oldest) {
            guard.current_bytes = guard.current_bytes.saturating_sub(removed.len());
        }
    }
}

fn insert_entry_bounded(
    guard: &mut AvatarCacheState,
    key: String,
    bytes: Arc<[u8]>,
    max_entries: usize,
    max_bytes: usize,
) {
    let size = bytes.len();
    if size == 0 || size > max_bytes {
        return;
    }
    if let Some(prev) = guard.entries.insert(key.clone(), bytes) {
        guard.current_bytes = guard
            .current_bytes
            .saturating_sub(prev.len())
            .saturating_add(size);
        guard.order.retain(|existing| existing != &key);
    } else {
        guard.current_bytes = guard.current_bytes.saturating_add(size);
    }
    guard.order.push_back(key);
    evict_if_needed(guard, max_entries, max_bytes);
}

pub fn has_avatar(user_id: &str) -> bool {
    let Some(key) = normalize_user_id(user_id) else {
        return false;
    };
    let guard = lock_cache();
    guard.entries.contains_key(&key)
}

pub fn get_avatar_bytes(user_id: &str) -> Option<Arc<[u8]>> {
    let Some(key) = normalize_user_id(user_id) else {
        return None;
    };
    let guard = lock_cache();
    guard.entries.get(&key).cloned()
}

pub fn insert_avatar_bytes(user_id: &str, bytes: Arc<[u8]>) {
    if bytes.is_empty() {
        return;
    }
    let Some(key) = normalize_user_id(user_id) else {
        return;
    };
    let mut guard = lock_cache();
    insert_entry_bounded(
        &mut guard,
        key.clone(),
        bytes,
        MAX_AVATAR_CACHE_ENTRIES,
        MAX_AVATAR_CACHE_BYTES,
    );
    if let Some(state) = guard.in_flight.remove(&key) {
        state.notify.notify_waiters();
    }
}

pub fn start_fetch(user_id: &str) -> Option<Arc<Notify>> {
    let Some(key) = normalize_user_id(user_id) else {
        return None;
    };
    let mut guard = lock_cache();
    if guard.entries.contains_key(&key) {
        return None;
    }
    if let Some(state) = guard.in_flight.get_mut(&key) {
        if state.fetching {
            return None;
        }
        state.fetching = true;
        return Some(state.notify.clone());
    }
    let notify = Arc::new(Notify::new());
    guard.in_flight.insert(
        key,
        InFlightState {
            notify: notify.clone(),
            fetching: true,
        },
    );
    Some(notify)
}

pub fn ensure_in_flight(user_id: &str) -> Option<(Arc<Notify>, bool)> {
    let Some(key) = normalize_user_id(user_id) else {
        return None;
    };
    let mut guard = lock_cache();
    if guard.entries.contains_key(&key) {
        return None;
    }
    if let Some(state) = guard.in_flight.get(&key) {
        return Some((state.notify.clone(), false));
    }
    let notify = Arc::new(Notify::new());
    guard.in_flight.insert(
        key,
        InFlightState {
            notify: notify.clone(),
            fetching: false,
        },
    );
    Some((notify, true))
}

pub fn wait_for_avatar(
    user_id: &str,
    notify: Arc<Notify>,
    timeout: std::time::Duration,
) -> impl std::future::Future<Output = Option<Arc<[u8]>>> {
    let user_id = user_id.to_string();
    async move {
        // 先注册唤醒监听再检查缓存，避免在检查与等待之间丢失 notify_waiters 信号。
        let notified = notify.notified();
        tokio::pin!(notified);
        notified.as_mut().enable();
        if let Some(bytes) = get_avatar_bytes(&user_id) {
            return Some(bytes);
        }
        let _ = tokio::time::timeout(timeout, notified).await;
        get_avatar_bytes(&user_id)
    }
}

pub fn finish_fetch(user_id: &str) {
    let Some(key) = normalize_user_id(user_id) else {
        return;
    };
    let mut guard = lock_cache();
    if let Some(state) = guard.in_flight.remove(&key) {
        state.notify.notify_waiters();
    }
}

pub fn remove_avatar(user_id: &str) {
    let Some(key) = normalize_user_id(user_id) else {
        return;
    };
    let mut guard = lock_cache();
    if let Some(removed) = guard.entries.remove(&key) {
        guard.current_bytes = guard.current_bytes.saturating_sub(removed.len());
    }
    guard.order.retain(|existing| existing != &key);
    if let Some(state) = guard.in_flight.remove(&key) {
        state.notify.notify_waiters();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_cache_evicts_oldest_entries() {
        let mut state = AvatarCacheState::default();
        insert_entry_bounded(&mut state, "u1".to_string(), Arc::from(vec![1u8; 4]), 2, 10);
        insert_entry_bounded(&mut state, "u2".to_string(), Arc::from(vec![2u8; 4]), 2, 10);
        insert_entry_bounded(&mut state, "u3".to_string(), Arc::from(vec![3u8; 4]), 2, 10);

        assert!(!state.entries.contains_key("u1"));
        assert!(state.entries.contains_key("u2"));
        assert!(state.entries.contains_key("u3"));
        assert_eq!(state.current_bytes, 8);
    }

    #[test]
    fn bounded_cache_enforces_byte_limit() {
        let mut state = AvatarCacheState::default();
        insert_entry_bounded(
            &mut state,
            "u1".to_string(),
            Arc::from(vec![1u8; 6]),
            10,
            10,
        );
        insert_entry_bounded(
            &mut state,
            "u2".to_string(),
            Arc::from(vec![2u8; 6]),
            10,
            10,
        );

        assert!(!state.entries.contains_key("u1"));
        assert!(state.entries.contains_key("u2"));
        assert_eq!(state.current_bytes, 6);
    }
}
