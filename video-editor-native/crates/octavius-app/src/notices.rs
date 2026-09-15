//! Editor notices — port of `editor-notice.tsx` (EditorNoticeHost + queue).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Notice {
    pub id: String,
    pub message: String,
    #[serde(default)]
    pub kind: String,
}

/// FIFO notice queue; Slint `EditorNoticeHost` binds to [`NoticeQueue::current`].
#[derive(Debug, Default)]
pub struct NoticeQueue {
    queue: Vec<Notice>,
}

impl NoticeQueue {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn push(&mut self, message: &str, kind: &str) {
        self.queue.push(Notice {
            id: uuid::Uuid::new_v4().to_string(),
            message: message.to_string(),
            kind: kind.to_string(),
        });
    }
    pub fn current(&self) -> Option<&Notice> {
        self.queue.first()
    }
    pub fn dismiss(&mut self) {
        if !self.queue.is_empty() {
            self.queue.remove(0);
        }
    }
}
