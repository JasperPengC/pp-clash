use ppclash_core::{
    group_latency_target, AppCommand as Command, AppEvent, AppStatus, Group, LatencyScheduler,
    LatencyTask, LatencyTaskState, LatencyUpdate, Snapshot,
};
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

pub struct Report {
    pub failed: Vec<String>,
    pub ok: usize,
    pub median: Option<u64>,
}
#[derive(Default)]
pub struct Workspace {
    history: std::collections::VecDeque<[f64; 2]>,
    order: std::cell::RefCell<Option<NodeOrder>>,
    pub tools: crate::tools::Tools,
    pub state: Box<Snapshot>,
    pub ready: bool,
    pub up: f64,
    pub down: f64,
    pub group: String,
    pub job_group: String,
    pub job: Option<LatencyScheduler>,
    pub delays: HashMap<LatencyTask, Option<u64>>,
    pub error: Option<String>,
    generation: u64,
    pending: Vec<LatencyUpdate>,
    last_flush: Option<Instant>,
    outstanding: HashMap<(u64, LatencyTask), Instant>,
}
struct NodeOrder {
    group: String,
    query: String,
    sorted: bool,
    indices: std::rc::Rc<[usize]>,
}
impl Workspace {
    pub fn rates(&self, axis: usize) -> impl Iterator<Item = f64> + '_ {
        self.history.iter().map(move |pair| pair[axis])
    }
    pub fn node_indices(&self, group: &Group, query: &str, sorted: bool) -> std::rc::Rc<[usize]> {
        if let Some(cached) = self.order.borrow().as_ref() {
            if cached.group == group.name && cached.query == query && cached.sorted == sorted {
                return cached.indices.clone();
            }
        }
        let mut indices: Vec<_> = group
            .nodes
            .iter()
            .enumerate()
            .filter(|(_, n)| query.is_empty() || n.name.to_lowercase().contains(query))
            .map(|(i, _)| i)
            .collect();
        if sorted {
            let target = group_latency_target(&group.name);
            indices.sort_by_cached_key(|i| {
                let n = &group.nodes[*i];
                self.delays
                    .get(&LatencyTask {
                        node_id: n.name.clone(),
                        target: target.into(),
                    })
                    .copied()
                    .unwrap_or_else(|| n.delay.map(u64::from))
                    .unwrap_or(u64::MAX)
            });
        }
        let indices: std::rc::Rc<[usize]> = indices.into();
        self.order.replace(Some(NodeOrder {
            group: group.name.clone(),
            query: query.into(),
            sorted,
            indices: indices.clone(),
        }));
        indices
    }
    // Browsing another group must not change the displayed outbound route.
    pub fn route_group(&self) -> Option<&Group> {
        let s = &self.state;
        if s.mode == "direct" {
            return None;
        }
        if let Some(name) = &s.route_group {
            return s.groups.iter().find(|g| &g.name == name);
        }
        if s.mode == "global" {
            return s.groups.iter().find(|g| g.name == "GLOBAL");
        }
        s.groups.first()
    }
    pub fn active_group(&self) -> Option<&Group> {
        self.state
            .groups
            .iter()
            .find(|g| g.name == self.group)
            .or_else(|| self.route_group())
            .or_else(|| self.state.groups.first())
    }
    pub fn testing(&self) -> bool {
        self.job.as_ref().is_some_and(|j| !j.is_finished())
    }
    pub fn cancel(&mut self) {
        self.order.take();
        self.generation += 1;
        if let Some(job) = &mut self.job {
            job.cancel();
        }
    }
    pub fn start(&mut self, one: Option<String>) -> Vec<Command> {
        self.schedule(one, None)
    }
    pub fn summary(&self) -> Option<Report> {
        let g = self
            .state
            .groups
            .iter()
            .find(|g| g.name == self.job_group)?;
        let target = group_latency_target(&g.name);
        let mut failed = vec![];
        let mut ok = vec![];
        for n in &g.nodes {
            match self.delays.get(&LatencyTask {
                node_id: n.name.clone(),
                target: target.into(),
            }) {
                Some(Some(ms)) => ok.push(*ms),
                Some(None) => failed.push(n.name.clone()),
                None => {}
            }
        }
        ok.sort_unstable();
        let median = if ok.is_empty() {
            None
        } else {
            Some(ok[(ok.len() - 1) / 2].midpoint(ok[ok.len() / 2]))
        };
        Some(Report {
            ok: ok.len(),
            failed,
            median,
        })
    }
    pub fn retry(&mut self) -> Vec<Command> {
        let Some(report) = self.summary() else {
            return vec![];
        };
        if report.failed.is_empty() || self.testing() {
            return vec![];
        }
        self.group = self.job_group.clone();
        self.schedule(None, Some(report.failed.into_iter().collect()))
    }
    fn schedule(
        &mut self,
        one: Option<String>,
        retry: Option<std::collections::HashSet<String>>,
    ) -> Vec<Command> {
        if self.testing() || self.state.phase != AppStatus::Running || self.state.busy {
            return vec![];
        }
        let Some(g) = self.active_group() else {
            return vec![];
        };
        let target = group_latency_target(&g.name);
        let tasks = g
            .nodes
            .iter()
            .filter(|n| retry.as_ref().is_none_or(|v| v.contains(&n.name)))
            .filter(|n| one.as_ref().is_none_or(|v| *v == n.name))
            .map(|n| LatencyTask {
                node_id: n.name.clone(),
                target: target.into(),
            });
        let limit = if g.nodes.len() >= 20 { 6 } else { 3 };
        let job = LatencyScheduler::new(tasks, limit);
        self.job_group = g.name.clone();
        self.job = Some(job);
        self.generation += 1;
        self.pump()
    }
    fn pump(&mut self) -> Vec<Command> {
        let mut out = vec![];
        if let Some(job) = &mut self.job {
            while self.outstanding.len() < job.concurrency() {
                let Some(task) = job.take_available(|next| {
                    !self.outstanding.keys().any(|(_, running)| next == running)
                }) else {
                    break;
                };
                self.outstanding
                    .insert((self.generation, task.clone()), Instant::now());
                out.push(Command::Measure {
                    batch: self.generation,
                    session: self.state.session.clone(),
                    task,
                });
            }
        }
        out
    }
    fn complete(&mut self, batch: u64, task: LatencyTask, delay: Option<u64>) {
        if self.outstanding.remove(&(batch, task.clone())).is_none() || batch != self.generation {
            return;
        }
        if let Some(job) = &mut self.job {
            let result = job.complete(task.clone(), delay);
            if let LatencyTaskState::Completed { .. } = result.state {
                self.delays.insert(task, delay);
                self.pending.push(result);
            }
        }
    }
    pub fn handle(&mut self, event: AppEvent) -> Vec<Command> {
        match event {
            AppEvent::State { data } => {
                if data.session != self.state.session {
                    self.cancel();
                    self.job = None;
                    self.job_group.clear();
                    self.pending.clear();
                    self.delays.clear();
                    self.history.clear();
                    self.up = 0.;
                    self.down = 0.;
                    self.group.clear();
                }
                self.order.take();
                self.state = data;
                self.ready = true;
                self.error = None;
            }
            AppEvent::Measured { batch, task, delay } => self.complete(batch, task, delay),
            AppEvent::Rates { up, down } => {
                if self.history.len() == 40 {
                    self.history.pop_front();
                }
                self.history.push_back([down, up]);
                self.up = up;
                self.down = down;
                // A WebView reload or an interrupted response must not strand a slot.
                let expired: Vec<_> = self
                    .outstanding
                    .iter()
                    .filter(|(_, at)| at.elapsed() > Duration::from_secs(20))
                    .map(|(key, _)| key.clone())
                    .collect();
                for (batch, task) in expired {
                    self.complete(batch, task, None);
                }
            }
            AppEvent::Failure { message } => {
                self.error = Some(message);
            }
            AppEvent::Tool {
                page,
                request,
                rows,
                error,
            } => self.tools.accept(page, request, rows, error),
            AppEvent::ProfileResult { .. } | AppEvent::Focus { .. } | AppEvent::Shutdown => {
                return vec![]
            }
        }
        let mut out = self.pump();
        if !self.pending.is_empty()
            && (!self.testing()
                || self
                    .last_flush
                    .is_none_or(|t| t.elapsed() >= Duration::from_millis(200)))
        {
            // Keep hit targets stationary during a batch. Reorder once at completion.
            if !self.testing() && self.order.borrow().as_ref().is_some_and(|o| o.sorted) {
                self.order.take();
            }
            self.last_flush = Some(Instant::now());
            out.push(Command::Publish {
                session: self.state.session.clone(),
                results: std::mem::take(&mut self.pending),
            });
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ppclash_core::Node;
    fn data(session: &str) -> Box<Snapshot> {
        Box::new(Snapshot {
            phase: AppStatus::Running,
            session: session.into(),
            groups: vec![Group {
                name: "开发".into(),
                kind: "Selector".into(),
                manual: true,
                now: None,
                total: 2000,
                nodes: (0..2000)
                    .map(|i| Node {
                        kind: "ss".into(),
                        name: i.to_string(),
                        selected: false,
                        delay: None,
                    })
                    .collect(),
            }],
            ..Default::default()
        })
    }
    #[test]
    fn browsing_does_not_override_outbound_route() {
        let mut w = Workspace::default();
        w.state = data("session");
        let mut other = w.state.groups[0].clone();
        other.name = "other".into();
        w.state.groups.push(other);
        w.group = "开发".into();
        w.state.route_group = Some("other".into());
        assert_eq!(w.active_group().unwrap().name, "开发");
        assert_eq!(w.route_group().unwrap().name, "other");
        w.state.mode = "direct".into();
        assert!(w.route_group().is_none());
        w.state.mode = "global".into();
        w.state.route_group = None;
        assert!(w.route_group().is_none());
    }
    #[test]
    fn large_batch_survives_losses_and_publishes_every_result() {
        let mut w = Workspace::default();
        w.handle(AppEvent::State { data: data("a") });
        let mut commands = w.start(None);
        assert_eq!(commands.len(), 6);
        let mut published = 0;
        while let Some(c) = commands.pop() {
            match c {
                Command::Measure { task, batch, .. } => {
                    assert_eq!(task.target, "https://github.com/robots.txt");
                    commands.extend(w.handle(AppEvent::Measured {
                        batch,
                        task,
                        delay: None,
                    }));
                }
                Command::Publish { results, .. } => published += results.len(),
                _ => panic!(),
            };
            assert!(w.outstanding.len() <= 6);
        }
        assert_eq!(published, 2000);
        assert!(!w.testing());
    }
    #[test]
    fn stale_results_only_release_slots() {
        let mut w = Workspace::default();
        w.handle(AppEvent::State { data: data("a") });
        let old = w.start(None);
        w.handle(AppEvent::State { data: data("b") });
        assert!(w.start(None).is_empty());
        for c in old {
            if let Command::Measure { task, batch, .. } = c {
                assert_eq!(
                    w.handle(AppEvent::Measured {
                        batch,
                        task,
                        delay: Some(777)
                    })
                    .len(),
                    1
                );
            }
        }
        assert!(w.delays.is_empty());
        assert_eq!(w.outstanding.len(), 6);
    }
    #[test]
    fn report_retries_only_failures_and_rates_reuse_sorted_order() {
        let mut w = Workspace::default();
        let mut state = data("a");
        state.groups[0].nodes.truncate(3);
        w.handle(AppEvent::State { data: state });
        let commands = w.start(None);
        let order = w.node_indices(w.active_group().unwrap(), "", true);
        for _ in 0..45 {
            w.handle(AppEvent::Rates { up: 1., down: 2. });
        }
        assert_eq!(w.rates(0).count(), 40);
        assert!(std::rc::Rc::ptr_eq(
            &order,
            &w.node_indices(w.active_group().unwrap(), "", true)
        ));
        for (cmd, delay) in commands.into_iter().zip([None, Some(50), Some(10)]) {
            let Command::Measure { batch, task, .. } = cmd else {
                panic!()
            };
            w.handle(AppEvent::Measured { batch, task, delay });
        }
        assert_eq!(
            &*w.node_indices(w.active_group().unwrap(), "", true),
            &[2, 1, 0]
        );
        assert_eq!(w.summary().unwrap().median, Some(30));
        let again = w.retry();
        assert_eq!(again.len(), 1);
        assert!(matches!(&again[0],Command::Measure{task,..} if task.node_id=="0"));
    }
    #[test]
    fn immediate_retry_waits_for_same_node() {
        let mut w = Workspace::default();
        w.handle(AppEvent::State { data: data("a") });
        let Command::Measure { task, batch, .. } = w.start(Some("0".into())).pop().unwrap() else {
            panic!()
        };
        w.cancel();
        assert!(w.start(Some("0".into())).is_empty());
        assert_eq!(
            w.handle(AppEvent::Measured {
                batch,
                task,
                delay: Some(123)
            })
            .len(),
            1
        );
        assert!(w.delays.is_empty());
    }
}
