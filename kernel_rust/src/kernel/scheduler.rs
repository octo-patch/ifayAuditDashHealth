use crate::kernel::process::{ProcessManager, ProcessState};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::BinaryHeap;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Eq, PartialEq)]
pub enum SchedulingPolicy {
    Priority,
    RoundRobin,
}

#[derive(Debug, Clone, Serialize, Deserialize, Eq, PartialEq)]
pub struct Job {
    pub pid: u64,
    pub priority: u8,
    pub quantum_ticks: u32,
}

impl Ord for Job {
    fn cmp(&self, other: &Self) -> Ordering {
        self.priority
            .cmp(&other.priority)
            .then_with(|| other.pid.cmp(&self.pid))
    }
}

impl PartialOrd for Job {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Clone)]
pub struct Scheduler {
    queue: Arc<Mutex<BinaryHeap<Job>>>,
    policy: Arc<Mutex<SchedulingPolicy>>,
    process_manager: ProcessManager,
}

impl Scheduler {
    pub fn new(process_manager: ProcessManager) -> Self {
        Self {
            queue: Arc::new(Mutex::new(BinaryHeap::new())),
            policy: Arc::new(Mutex::new(SchedulingPolicy::Priority)),
            process_manager,
        }
    }

    pub fn set_policy(&self, policy: SchedulingPolicy) {
        *self.policy.lock() = policy;
    }

    pub fn enqueue(&self, job: Job) {
        self.queue.lock().push(job);
    }

    pub fn dispatch_next(&self) -> Option<Job> {
        let policy = *self.policy.lock();
        let mut queue = self.queue.lock();
        let next = queue.pop();

        if let Some(job) = &next {
            let _ = self.process_manager.set_state(job.pid, ProcessState::Running);

            if matches!(policy, SchedulingPolicy::RoundRobin) {
                let mut requeued = job.clone();
                requeued.priority = 1;
                queue.push(requeued);
            }
        }

        next
    }

    pub fn complete(&self, pid: u64) {
        let _ = self.process_manager.set_state(pid, ProcessState::Ready);
    }

    pub fn pending_jobs(&self) -> usize {
        self.queue.lock().len()
    }

    pub fn current_policy(&self) -> SchedulingPolicy {
        *self.policy.lock()
    }

    pub fn queued_jobs(&self, limit: usize) -> Vec<Job> {
        let queue = self.queue.lock();
        let mut jobs: Vec<Job> = queue.iter().cloned().collect();
        jobs.sort_by(|a, b| b.priority.cmp(&a.priority).then_with(|| a.pid.cmp(&b.pid)));
        jobs.into_iter().take(limit).collect()
    }
}
