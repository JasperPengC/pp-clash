use serde::{Deserialize, Serialize};
use std::collections::{HashSet, VecDeque};

#[derive(Clone, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
pub struct LatencyTask {
    pub node_id: String,
    pub target: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum LatencyTaskState {
    Queued,
    Running,
    Completed { latency_ms: Option<u64> },
    Cancelled,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LatencyUpdate {
    pub task: LatencyTask,
    pub state: LatencyTaskState,
}

/// 有界测速调度器。它只管理任务生命周期与并发预算，实际网络请求由调用方执行。
///
/// 一个调度器对应一次测速会话。调用 `take_next` 获取可运行任务，网络请求结束后
/// 调用 `complete`。取消会话后不会再产生新任务，已在途请求的结果也会被忽略。
#[derive(Debug)]
pub struct LatencyScheduler {
    queue: VecDeque<LatencyTask>,
    running: HashSet<LatencyTask>,
    concurrency: usize,
    cancelled: bool,
    completed: usize,
    total: usize,
}

impl LatencyScheduler {
    pub fn new(tasks: impl IntoIterator<Item = LatencyTask>, concurrency: usize) -> Self {
        let mut seen = HashSet::new();
        let queue = tasks
            .into_iter()
            .filter(|task| seen.insert(task.clone()))
            .collect::<VecDeque<_>>();
        let total = queue.len();
        Self {
            queue,
            running: HashSet::new(),
            concurrency: concurrency.clamp(1, 12),
            cancelled: false,
            completed: 0,
            total,
        }
    }

    pub fn concurrency(&self) -> usize {
        self.concurrency
    }
    pub fn completed(&self) -> usize {
        self.completed
    }
    pub fn total(&self) -> usize {
        self.total
    }
    pub fn running(&self) -> usize {
        self.running.len()
    }
    pub fn is_cancelled(&self) -> bool {
        self.cancelled
    }
    pub fn is_finished(&self) -> bool {
        self.cancelled || self.completed == self.total
    }

    pub fn take_next(&mut self) -> Option<LatencyTask> {
        self.take_available(|_| true)
    }
    pub fn take_available(
        &mut self,
        available: impl Fn(&LatencyTask) -> bool,
    ) -> Option<LatencyTask> {
        if self.cancelled || self.running.len() >= self.concurrency {
            return None;
        }
        let index = self.queue.iter().position(available)?;
        let task = self.queue.remove(index)?;
        self.running.insert(task.clone());
        Some(task)
    }

    pub fn complete(&mut self, task: LatencyTask, latency_ms: Option<u64>) -> LatencyUpdate {
        if !self.running.remove(&task) || self.cancelled {
            return LatencyUpdate {
                task,
                state: LatencyTaskState::Cancelled,
            };
        }
        self.completed += 1;
        LatencyUpdate {
            task,
            state: LatencyTaskState::Completed { latency_ms },
        }
    }

    pub fn cancel(&mut self) {
        self.cancelled = true;
        self.queue.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(id: usize) -> LatencyTask {
        LatencyTask {
            node_id: format!("node-{id}"),
            target: "https://example.com".into(),
        }
    }

    #[test]
    fn duplicate_and_unknown_responses_never_release_a_slot() {
        let mut s = LatencyScheduler::new([task(1), task(1), task(2)], 1);
        assert_eq!(s.total(), 2);
        s.take_next().unwrap();
        s.complete(task(2), None);
        assert!(s.take_next().is_none());
        s.complete(task(1), Some(20));
        s.take_next().unwrap();
        s.complete(task(1), Some(1));
        assert_eq!(s.running(), 1);
        assert!(!s.is_finished());
        s.complete(task(2), None);
        assert!(s.is_finished());
    }
    #[test]
    fn clamps_concurrency_and_never_exceeds_it() {
        let mut scheduler = LatencyScheduler::new((0..20).map(task), 99);
        assert_eq!(scheduler.concurrency(), 12);
        assert_eq!((0..20).filter_map(|_| scheduler.take_next()).count(), 12);
        assert_eq!(scheduler.running(), 12);
    }

    #[test]
    fn completion_opens_a_slot_and_tracks_progress() {
        let mut scheduler = LatencyScheduler::new((0..2).map(task), 1);
        let first = scheduler.take_next().unwrap();
        assert!(scheduler.take_next().is_none());
        let update = scheduler.complete(first, Some(83));
        assert_eq!(
            update.state,
            LatencyTaskState::Completed {
                latency_ms: Some(83)
            }
        );
        assert_eq!(scheduler.completed(), 1);
        assert!(scheduler.take_next().is_some());
    }

    #[test]
    fn cancellation_discards_queued_work_and_ignores_in_flight_results() {
        let mut scheduler = LatencyScheduler::new((0..2).map(task), 1);
        let first = scheduler.take_next().unwrap();
        scheduler.cancel();
        assert!(scheduler.take_next().is_none());
        assert_eq!(
            scheduler.complete(first, Some(10)).state,
            LatencyTaskState::Cancelled
        );
        assert!(scheduler.is_finished());
    }
}
