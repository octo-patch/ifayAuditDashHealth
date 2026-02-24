use crate::kernel::abi::TransitionRequest;
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use thiserror::Error;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Condition {
    Equals { key: String, value: i64 },
    GreaterThan { key: String, value: i64 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Instruction {
    ContainerOp {
        container_id: u16,
        state: u8,
        op_code: u16,
        param: u8,
        shift_k: u8,
    },
    GlobalOp {
        op_code: u8,
        param: u8,
    },
    Branch {
        condition: Condition,
        then_block: usize,
        else_block: usize,
    },
    Return,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BasicBlock {
    pub id: usize,
    pub instructions: Vec<Instruction>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Program {
    pub entry_block: usize,
    pub blocks: Vec<BasicBlock>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContainerOpPlan {
    pub container_id: u16,
    pub transition: TransitionRequest,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlobalOpPlan {
    pub op_code: u8,
    pub param: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompiledTrace {
    pub trace_id: u64,
    pub plans: Vec<ContainerOpPlan>,
    pub global_ops: Vec<GlobalOpPlan>,
}

#[derive(Debug, Error)]
pub enum CompilerError {
    #[error("entry block {0} not found")]
    MissingEntry(usize),
    #[error("block {0} not found")]
    MissingBlock(usize),
    #[error("branch context missing key {0}")]
    MissingContext(String),
}

#[derive(Clone)]
pub struct TraceCache {
    capacity: usize,
    entries: Arc<RwLock<HashMap<u64, CompiledTrace>>>,
    order: Arc<RwLock<VecDeque<u64>>>,
    hits: Arc<AtomicU64>,
    misses: Arc<AtomicU64>,
    insertions: Arc<AtomicU64>,
    evictions: Arc<AtomicU64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TraceCacheStats {
    pub capacity: usize,
    pub size: usize,
    pub hits: u64,
    pub misses: u64,
    pub insertions: u64,
    pub evictions: u64,
}

impl TraceCache {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            entries: Arc::new(RwLock::new(HashMap::new())),
            order: Arc::new(RwLock::new(VecDeque::new())),
            hits: Arc::new(AtomicU64::new(0)),
            misses: Arc::new(AtomicU64::new(0)),
            insertions: Arc::new(AtomicU64::new(0)),
            evictions: Arc::new(AtomicU64::new(0)),
        }
    }

    pub fn insert(&self, trace: CompiledTrace) {
        let trace_id = trace.trace_id;
        {
            let mut entries = self.entries.write();
            entries.insert(trace_id, trace);
        }
        self.insertions.fetch_add(1, Ordering::Relaxed);

        let mut order = self.order.write();
        order.push_back(trace_id);
        while order.len() > self.capacity {
            if let Some(evicted) = order.pop_front() {
                self.entries.write().remove(&evicted);
                self.evictions.fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    pub fn get(&self, trace_id: u64) -> Option<CompiledTrace> {
        let value = self.entries.read().get(&trace_id).cloned();
        if value.is_some() {
            self.hits.fetch_add(1, Ordering::Relaxed);
        } else {
            self.misses.fetch_add(1, Ordering::Relaxed);
        }
        value
    }

    pub fn stats(&self) -> TraceCacheStats {
        TraceCacheStats {
            capacity: self.capacity,
            size: self.entries.read().len(),
            hits: self.hits.load(Ordering::Relaxed),
            misses: self.misses.load(Ordering::Relaxed),
            insertions: self.insertions.load(Ordering::Relaxed),
            evictions: self.evictions.load(Ordering::Relaxed),
        }
    }
}

#[derive(Clone)]
pub struct KernelCompiler {
    trace_cache: TraceCache,
}

impl KernelCompiler {
    pub fn new(trace_capacity: usize) -> Self {
        Self {
            trace_cache: TraceCache::new(trace_capacity),
        }
    }

    pub fn trace_cache(&self) -> TraceCache {
        self.trace_cache.clone()
    }

    pub fn stats(&self) -> TraceCacheStats {
        self.trace_cache.stats()
    }

    pub fn lower(
        &self,
        trace_id: u64,
        program: &Program,
        dynamic_context: &HashMap<String, i64>,
    ) -> Result<CompiledTrace, CompilerError> {
        if let Some(cached) = self.trace_cache.get(trace_id) {
            return Ok(cached);
        }

        let mut plans = Vec::new();
        let mut global_ops = Vec::new();
        let mut current = program.entry_block;

        loop {
            let block = program
                .blocks
                .iter()
                .find(|b| b.id == current)
                .ok_or(CompilerError::MissingBlock(current))?;

            let mut jumped = false;

            for instr in &block.instructions {
                match instr {
                    Instruction::ContainerOp {
                        container_id,
                        state,
                        op_code,
                        param,
                        shift_k,
                    } => {
                        plans.push(ContainerOpPlan {
                            container_id: *container_id,
                            transition: TransitionRequest {
                                state: *state,
                                op_code: *op_code,
                                param: *param,
                                shift_k: *shift_k,
                            },
                        });
                    }
                    Instruction::GlobalOp { op_code, param } => {
                        global_ops.push(GlobalOpPlan {
                            op_code: *op_code,
                            param: *param,
                        });
                    }
                    Instruction::Branch {
                        condition,
                        then_block,
                        else_block,
                    } => {
                        current = if evaluate_condition(condition, dynamic_context)? {
                            *then_block
                        } else {
                            *else_block
                        };
                        jumped = true;
                        break;
                    }
                    Instruction::Return => {
                        let compiled = CompiledTrace {
                            trace_id,
                            plans,
                            global_ops,
                        };
                        self.trace_cache.insert(compiled.clone());
                        return Ok(compiled);
                    }
                }
            }

            if !jumped {
                let compiled = CompiledTrace {
                    trace_id,
                    plans,
                    global_ops,
                };
                self.trace_cache.insert(compiled.clone());
                return Ok(compiled);
            }
        }
    }
}

fn evaluate_condition(condition: &Condition, ctx: &HashMap<String, i64>) -> Result<bool, CompilerError> {
    match condition {
        Condition::Equals { key, value } => {
            let got = ctx
                .get(key)
                .ok_or_else(|| CompilerError::MissingContext(key.clone()))?;
            Ok(got == value)
        }
        Condition::GreaterThan { key, value } => {
            let got = ctx
                .get(key)
                .ok_or_else(|| CompilerError::MissingContext(key.clone()))?;
            Ok(got > value)
        }
    }
}
