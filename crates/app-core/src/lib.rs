//! PP Clash 的跨界面领域核心。
//!
//! 这里不依赖 Tauri、GPUI 或平台 API。桌面壳、Android 壳和现有 Tauri
//! 层都可以复用这些模型与调度规则，避免业务状态继续散落在 UI 组件中。

mod latency;
mod model;

pub use latency::{LatencyScheduler, LatencyTask, LatencyTaskState, LatencyUpdate};
pub use model::*;
