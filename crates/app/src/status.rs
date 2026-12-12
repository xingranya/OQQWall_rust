use oqqwall_rust_core::event::{
    DraftEvent, Event, IngressEvent, RenderEvent, ReviewDecision, ReviewEvent, SendEvent,
};
use tokio::sync::broadcast::error::RecvError;
use tokio::task::JoinHandle;

use crate::engine::EngineHandle;

pub fn spawn_status_logger(handle: &EngineHandle) -> JoinHandle<()> {
    let mut rx = handle.subscribe();
    tokio::spawn(async move {
        loop {
            let env = match rx.recv().await {
                Ok(env) => env,
                Err(RecvError::Closed) => break,
                Err(RecvError::Lagged(_)) => continue,
            };

            match env.event {
                Event::Ingress(IngressEvent::MessageAccepted {
                    group_id,
                    user_id,
                    message,
                    ..
                }) => {
                    let attachment_count = message.attachments.len();
                    let preview = preview_text(&message.text, 80);
                    let text = if preview.is_empty() {
                        "(无文本)".to_string()
                    } else {
                        preview
                    };
                    println!(
                        "收到新消息 group={} user={} attachments={} text={}",
                        group_id, user_id, attachment_count, text
                    );
                }
                Event::Ingress(IngressEvent::MessageSynced { .. }) => {}
                Event::Draft(DraftEvent::PostDraftCreated {
                    post_id,
                    group_id,
                    ingress_ids,
                    ..
                }) => {
                    println!(
                        "创建新投稿 post_id={} group={} 消息数={}",
                        post_id.0,
                        group_id,
                        ingress_ids.len()
                    );
                }
                Event::Render(RenderEvent::RenderFailed {
                    post_id,
                    attempt,
                    error,
                    ..
                }) => {
                    eprintln!(
                        "渲染失败 post_id={} attempt={} error={}",
                        post_id.0, attempt, error
                    );
                }
                Event::Review(ReviewEvent::ReviewDecisionRecorded {
                    review_id,
                    decision,
                    decided_by,
                    ..
                }) => {
                    let label = match decision {
                        ReviewDecision::Approved => "通过",
                        ReviewDecision::Rejected => "拒绝",
                        ReviewDecision::Deleted => "删除",
                        ReviewDecision::Deferred => "暂缓",
                        ReviewDecision::Skipped => "跳过",
                    };
                    println!(
                        "审核决定 review_id={} decision={} operator={}",
                        review_id.0, label, decided_by
                    );
                }
                Event::Send(SendEvent::SendSucceeded {
                    post_id,
                    account_id,
                    remote_id,
                    ..
                }) => {
                    println!(
                        "投稿发送成功 post_id={} account={} remote_id={}",
                        post_id.0,
                        account_id,
                        remote_id.as_deref().unwrap_or("-")
                    );
                }
                Event::Send(SendEvent::SendFailed {
                    post_id,
                    account_id,
                    attempt,
                    error,
                    ..
                }) => {
                    eprintln!(
                        "投稿发送失败 post_id={} account={} attempt={} error={}",
                        post_id.0, account_id, attempt, error
                    );
                }
                Event::Send(SendEvent::SendGaveUp { post_id, reason }) => {
                    eprintln!("投稿放弃重试 post_id={} reason={}", post_id.0, reason);
                }
                _ => {}
            }
        }
    })
}

fn preview_text(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let mut out = String::new();
    for (idx, ch) in text.chars().enumerate() {
        if idx >= max_chars {
            break;
        }
        out.push(ch);
    }
    out.push_str("...");
    out
}
