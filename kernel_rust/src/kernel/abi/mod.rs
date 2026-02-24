use serde::{Deserialize, Serialize};
use thiserror::Error;

#[repr(C)]
struct IfayTransitionInput {
    state: u8,
    op_code: u16,
    param: u8,
    shift_k: u8,
}

#[repr(C)]
struct IfayTransitionOutput {
    new_state: u8,
}

#[repr(C)]
struct IfayContainerInput {
    state: u8,
    prev_state: u8,
    op_code: u16,
    op_param: u8,
    op_active: u8,
    shift_k: u8,
    timestamp: u64,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct IfayContainerOutput {
    state: u8,
    prev_state: u8,
    shift_k: u8,
    timestamp: u64,
}

#[repr(C)]
struct IfayContainerPlanInput {
    state: u8,
    prev_state: u8,
    op_count: u16,
    shift_k: u8,
    timestamp: u64,
}

#[link(name = "ifay_ffi")]
unsafe extern "C" {
    fn ifay_abi_version() -> u32;
    fn ifay_transition_single(input: *const IfayTransitionInput, output: *mut IfayTransitionOutput) -> bool;
    fn ifay_transition_batch(
        inputs: *const IfayTransitionInput,
        count: usize,
        outputs: *mut IfayTransitionOutput,
    ) -> usize;
    fn ifay_operation_contract_ok(op_code: u16, state: u8, param: u8) -> bool;
    fn ifay_global_operation_contract_ok(global_op: u8, global_param: u8) -> bool;
    fn ifay_execute_container_timestep(
        inputs: *const IfayContainerInput,
        count: usize,
        global_op: u8,
        global_param: u8,
        outputs: *mut IfayContainerOutput,
    ) -> bool;
    fn ifay_execute_container_timestep_with_kernel(
        inputs: *const IfayContainerInput,
        count: usize,
        global_op: u8,
        global_param: u8,
        enable_local_ops: u8,
        shift_mode: u8,
        shift_seed: u8,
        outputs: *mut IfayContainerOutput,
    ) -> bool;
    fn ifay_execute_container_plan_timestep(
        containers: *const IfayContainerPlanInput,
        op_codes: *const u16,
        op_params: *const u8,
        op_actives: *const u8,
        op_stride: usize,
        count: usize,
        global_op: u8,
        global_param: u8,
        outputs: *mut IfayContainerOutput,
    ) -> bool;
    fn ifay_execute_container_plan_timestep_with_kernel(
        containers: *const IfayContainerPlanInput,
        op_codes: *const u16,
        op_params: *const u8,
        op_actives: *const u8,
        op_stride: usize,
        count: usize,
        global_op: u8,
        global_param: u8,
        enable_local_ops: u8,
        shift_mode: u8,
        shift_seed: u8,
        outputs: *mut IfayContainerOutput,
    ) -> bool;
    fn ifay_execute_container_plan_timestep_buffer(
        states: *const u8,
        prev_states: *const u8,
        op_counts: *const u16,
        op_codes: *const u16,
        op_params: *const u8,
        op_actives: *const u8,
        op_stride: usize,
        count: usize,
        global_op: u8,
        global_param: u8,
        use_kernel_shift: u8,
        enable_local_ops: u8,
        shift_mode: u8,
        shift_seed: u8,
        out_states: *mut u8,
        out_prev_states: *mut u8,
        out_shift: *mut u8,
        out_timestamps: *mut u64,
    ) -> usize;
    fn ifay_session_create(
        containers: *const IfayContainerPlanInput,
        op_codes: *const u16,
        op_params: *const u8,
        op_actives: *const u8,
        op_stride: usize,
        count: usize,
        out_handle: *mut u64,
    ) -> bool;
    fn ifay_session_step(
        handle: u64,
        global_op: u8,
        global_param: u8,
        use_kernel_shift: u8,
        enable_local_ops: u8,
        shift_mode: u8,
        shift_seed: u8,
    ) -> bool;
    fn ifay_session_size(handle: u64) -> usize;
    fn ifay_session_snapshot(handle: u64, outputs: *mut IfayContainerOutput, count: usize) -> usize;
    fn ifay_session_destroy(handle: u64) -> bool;
    fn ifay_runtime_profile_contract_ok(profile: u8) -> bool;
    fn ifay_generate_profile_operation_plan(
        profile: u8,
        base_param: u8,
        out_codes: *mut u16,
        out_params: *mut u8,
        out_actives: *mut u8,
        max_ops: usize,
    ) -> usize;
    fn ifay_initialize_extended_container_plan(
        profile: u8,
        shift_k: u8,
        depth: i32,
        base_param: u8,
        timestamp: u64,
        count: usize,
        op_stride: usize,
        out_states: *mut u8,
        out_prev_states: *mut u8,
        out_shift: *mut u8,
        out_timestamps: *mut u64,
        out_op_counts: *mut u16,
        out_op_codes: *mut u16,
        out_op_params: *mut u8,
        out_op_actives: *mut u8,
    ) -> usize;
    fn ifay_session_query_state_at_or_before(
        handle: u64,
        query_t: u64,
        out_states: *mut u8,
        out_shift: *mut u8,
        count: usize,
    ) -> usize;
    fn ifay_generate_cayley_table_buffer(
        mode: u8,
        depth: i32,
        shift_k: u8,
        out_values: *mut i32,
        max_values: usize,
        out_rows: *mut usize,
        out_cols: *mut usize,
    ) -> usize;
    fn ifay_pack_bits4x2_to_u8(bits: *const u8, out_packed: *mut u8) -> bool;
    fn ifay_unpack_u8_to_bits4x2(packed: u8, out_bits: *mut u8) -> bool;
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AbiVersion {
    pub major: u16,
    pub minor: u16,
}

impl Default for AbiVersion {
    fn default() -> Self {
        Self { major: 1, minor: 0 }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransitionRequest {
    pub state: u8,
    pub op_code: u16,
    pub param: u8,
    pub shift_k: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransitionResult {
    pub new_state: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchTransitionRequest {
    pub entries: Vec<TransitionRequest>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchTransitionResult {
    pub entries: Vec<TransitionResult>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContainerStepRequest {
    pub state: u8,
    pub prev_state: u8,
    pub op_code: u16,
    pub op_param: u8,
    pub op_active: bool,
    pub shift_k: u8,
    pub timestamp: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContainerStepResult {
    pub state: u8,
    pub prev_state: u8,
    pub shift_k: u8,
    pub timestamp: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanOperation {
    pub op_code: u16,
    pub op_param: u8,
    pub op_active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContainerPlanRequest {
    pub container_id: u16,
    pub state: u8,
    pub prev_state: u8,
    pub shift_k: u8,
    pub timestamp: u64,
    pub operations: Vec<PlanOperation>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct SessionHandle(pub u64);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KernelShiftConfig {
    pub enable_local_ops: bool,
    pub shift_mode: u8,
    pub shift_seed: u8,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[repr(u8)]
pub enum RuntimeProblemProfile {
    General = 0,
    LinearAlgebra = 1,
    SignalDynamics = 2,
    Trigonometric = 3,
    ShiftHeavy = 4,
}

impl RuntimeProblemProfile {
    pub fn from_code(code: u8) -> Option<Self> {
        match code {
            0 => Some(Self::General),
            1 => Some(Self::LinearAlgebra),
            2 => Some(Self::SignalDynamics),
            3 => Some(Self::Trigonometric),
            4 => Some(Self::ShiftHeavy),
            _ => None,
        }
    }

    pub fn code(self) -> u8 {
        self as u8
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[repr(u8)]
pub enum CayleyTableMode {
    Extended256 = 0,
    FullShift2048 = 1,
}

impl CayleyTableMode {
    pub fn code(self) -> u8 {
        self as u8
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfilePlanEntry {
    pub op_code: u16,
    pub op_param: u8,
    pub op_active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtendedInitRequest {
    pub profile: RuntimeProblemProfile,
    pub shift_k: u8,
    pub depth: i32,
    pub base_param: u8,
    pub timestamp: u64,
    pub count: usize,
    pub op_stride: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionTemporalState {
    pub state: u8,
    pub shift_k: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CayleyTableBuffer {
    pub rows: usize,
    pub cols: usize,
    pub values: Vec<i32>,
}

#[derive(Debug, Error)]
pub enum AbiError {
    #[error("unsupported abi version {0}.{1}")]
    UnsupportedVersion(u16, u16),
    #[error("invalid transition: {0}")]
    InvalidTransition(String),
}

pub trait TransitionApi: Send + Sync {
    fn abi_version(&self) -> AbiVersion;
    fn transition_single(&self, req: &TransitionRequest) -> Result<TransitionResult, AbiError>;
    fn transition_batch(&self, req: &BatchTransitionRequest) -> Result<BatchTransitionResult, AbiError>;
    fn operation_contract_ok(&self, op_code: u16, state: u8, param: u8) -> Result<bool, AbiError>;
    fn global_operation_contract_ok(&self, global_op: u8, global_param: u8) -> Result<bool, AbiError>;
    fn container_timestep(
        &self,
        containers: &[ContainerStepRequest],
        global_op: u8,
        global_param: u8,
    ) -> Result<Vec<ContainerStepResult>, AbiError>;
    fn container_timestep_with_kernel(
        &self,
        containers: &[ContainerStepRequest],
        global_op: u8,
        global_param: u8,
        shift: &KernelShiftConfig,
    ) -> Result<Vec<ContainerStepResult>, AbiError>;
    fn container_plan_timestep(
        &self,
        plans: &[ContainerPlanRequest],
        global_op: u8,
        global_param: u8,
    ) -> Result<Vec<ContainerStepResult>, AbiError>;
    fn container_plan_timestep_with_kernel(
        &self,
        plans: &[ContainerPlanRequest],
        global_op: u8,
        global_param: u8,
        shift: &KernelShiftConfig,
    ) -> Result<Vec<ContainerStepResult>, AbiError>;
    fn container_plan_timestep_buffer(
        &self,
        plans: &[ContainerPlanRequest],
        global_op: u8,
        global_param: u8,
        use_kernel_shift: bool,
        shift: &KernelShiftConfig,
    ) -> Result<Vec<ContainerStepResult>, AbiError>;
    fn session_create(&self, plans: &[ContainerPlanRequest]) -> Result<SessionHandle, AbiError>;
    fn session_step(
        &self,
        handle: SessionHandle,
        global_op: u8,
        global_param: u8,
        use_kernel_shift: bool,
        shift: &KernelShiftConfig,
    ) -> Result<(), AbiError>;
    fn session_snapshot(&self, handle: SessionHandle) -> Result<Vec<ContainerStepResult>, AbiError>;
    fn session_destroy(&self, handle: SessionHandle) -> Result<(), AbiError>;
    fn runtime_profile_contract_ok(&self, profile: RuntimeProblemProfile) -> Result<bool, AbiError>;
    fn generate_profile_operation_plan(
        &self,
        profile: RuntimeProblemProfile,
        base_param: u8,
    ) -> Result<Vec<ProfilePlanEntry>, AbiError>;
    fn initialize_extended_container_plan(
        &self,
        req: &ExtendedInitRequest,
    ) -> Result<Vec<ContainerPlanRequest>, AbiError>;
    fn session_query_state_at_or_before(
        &self,
        handle: SessionHandle,
        query_t: u64,
    ) -> Result<Vec<SessionTemporalState>, AbiError>;
    fn generate_cayley_table_buffer(
        &self,
        mode: CayleyTableMode,
        depth: i32,
        shift_k: u8,
        max_cells: usize,
    ) -> Result<CayleyTableBuffer, AbiError>;
    fn pack_bits4x2_to_u8(&self, bits: [u8; 8]) -> Result<u8, AbiError>;
    fn unpack_u8_to_bits4x2(&self, packed: u8) -> Result<[u8; 8], AbiError>;
}

#[derive(Default)]
pub struct IfayCppBridge {
    version: AbiVersion,
}

impl IfayCppBridge {
    pub fn new() -> Self {
        Self {
            version: AbiVersion::default(),
        }
    }

    fn flatten_plan_buffers(
        plans: &[ContainerPlanRequest],
    ) -> (
        Vec<IfayContainerPlanInput>,
        Vec<u16>,
        Vec<u8>,
        Vec<u8>,
        usize,
    ) {
        let op_stride = plans
            .iter()
            .map(|p| p.operations.len())
            .max()
            .unwrap_or(1)
            .max(1);

        let mut container_inputs = Vec::with_capacity(plans.len());
        let mut op_codes = vec![0u16; plans.len() * op_stride];
        let mut op_params = vec![0u8; plans.len() * op_stride];
        let mut op_actives = vec![0u8; plans.len() * op_stride];

        for (i, plan) in plans.iter().enumerate() {
            container_inputs.push(IfayContainerPlanInput {
                state: plan.state,
                prev_state: plan.prev_state,
                op_count: plan.operations.len().min(op_stride) as u16,
                shift_k: plan.shift_k,
                timestamp: plan.timestamp,
            });

            for (j, op) in plan.operations.iter().take(op_stride).enumerate() {
                let idx = i * op_stride + j;
                op_codes[idx] = op.op_code;
                op_params[idx] = op.op_param;
                op_actives[idx] = u8::from(op.op_active);
            }
        }

        (container_inputs, op_codes, op_params, op_actives, op_stride)
    }
}

impl TransitionApi for IfayCppBridge {
    fn abi_version(&self) -> AbiVersion {
        let packed = unsafe { ifay_abi_version() };
        AbiVersion {
            major: (packed >> 16) as u16,
            minor: (packed & 0xFFFF) as u16,
        }
    }

    fn transition_single(&self, req: &TransitionRequest) -> Result<TransitionResult, AbiError> {
        let version = self.abi_version();
        if version.major != self.version.major {
            return Err(AbiError::UnsupportedVersion(version.major, version.minor));
        }

        let input = IfayTransitionInput {
            state: req.state,
            op_code: req.op_code,
            param: req.param,
            shift_k: req.shift_k,
        };
        let mut output = IfayTransitionOutput { new_state: 0 };

        let ok = unsafe { ifay_transition_single(&input as *const _, &mut output as *mut _) };
        if !ok {
            return Err(AbiError::InvalidTransition(format!(
                "single transition failed for op_code={} state={}",
                req.op_code, req.state
            )));
        }

        Ok(TransitionResult {
            new_state: output.new_state,
        })
    }

    fn transition_batch(&self, req: &BatchTransitionRequest) -> Result<BatchTransitionResult, AbiError> {
        let version = self.abi_version();
        if version.major != self.version.major {
            return Err(AbiError::UnsupportedVersion(version.major, version.minor));
        }

        let mut inputs = Vec::with_capacity(req.entries.len());
        for entry in &req.entries {
            inputs.push(IfayTransitionInput {
                state: entry.state,
                op_code: entry.op_code,
                param: entry.param,
                shift_k: entry.shift_k,
            });
        }

        let mut outputs = Vec::with_capacity(inputs.len());
        outputs.resize_with(inputs.len(), || IfayTransitionOutput { new_state: 0 });

        let written = unsafe {
            ifay_transition_batch(
                inputs.as_ptr(),
                inputs.len(),
                outputs.as_mut_ptr(),
            )
        };

        if written != inputs.len() {
            return Err(AbiError::InvalidTransition(format!(
                "batch transition failed: wrote {} of {}",
                written,
                inputs.len()
            )));
        }

        let entries = outputs
            .into_iter()
            .map(|o| TransitionResult { new_state: o.new_state })
            .collect();

        Ok(BatchTransitionResult { entries })
    }

    fn operation_contract_ok(&self, op_code: u16, state: u8, param: u8) -> Result<bool, AbiError> {
        let version = self.abi_version();
        if version.major != self.version.major {
            return Err(AbiError::UnsupportedVersion(version.major, version.minor));
        }

        let ok = unsafe { ifay_operation_contract_ok(op_code, state, param) };
        Ok(ok)
    }

    fn global_operation_contract_ok(&self, global_op: u8, global_param: u8) -> Result<bool, AbiError> {
        let version = self.abi_version();
        if version.major != self.version.major {
            return Err(AbiError::UnsupportedVersion(version.major, version.minor));
        }

        let ok = unsafe { ifay_global_operation_contract_ok(global_op, global_param) };
        Ok(ok)
    }

    fn container_timestep(
        &self,
        containers: &[ContainerStepRequest],
        global_op: u8,
        global_param: u8,
    ) -> Result<Vec<ContainerStepResult>, AbiError> {
        let version = self.abi_version();
        if version.major != self.version.major {
            return Err(AbiError::UnsupportedVersion(version.major, version.minor));
        }

        let mut inputs = Vec::with_capacity(containers.len());
        for container in containers {
            inputs.push(IfayContainerInput {
                state: container.state,
                prev_state: container.prev_state,
                op_code: container.op_code,
                op_param: container.op_param,
                op_active: u8::from(container.op_active),
                shift_k: container.shift_k,
                timestamp: container.timestamp,
            });
        }

        let mut outputs = Vec::with_capacity(inputs.len());
        outputs.resize_with(inputs.len(), || IfayContainerOutput {
            state: 0,
            prev_state: 0,
            shift_k: 0,
            timestamp: 0,
        });

        let ok = unsafe {
            ifay_execute_container_timestep(
                inputs.as_ptr(),
                inputs.len(),
                global_op,
                global_param,
                outputs.as_mut_ptr(),
            )
        };

        if !ok {
            return Err(AbiError::InvalidTransition(
                "container timestep execution failed".to_string(),
            ));
        }

        let results = outputs
            .into_iter()
            .map(|out| ContainerStepResult {
                state: out.state,
                prev_state: out.prev_state,
                shift_k: out.shift_k,
                timestamp: out.timestamp,
            })
            .collect();

        Ok(results)
    }

    fn container_timestep_with_kernel(
        &self,
        containers: &[ContainerStepRequest],
        global_op: u8,
        global_param: u8,
        shift: &KernelShiftConfig,
    ) -> Result<Vec<ContainerStepResult>, AbiError> {
        let version = self.abi_version();
        if version.major != self.version.major {
            return Err(AbiError::UnsupportedVersion(version.major, version.minor));
        }

        let mut inputs = Vec::with_capacity(containers.len());
        for container in containers {
            inputs.push(IfayContainerInput {
                state: container.state,
                prev_state: container.prev_state,
                op_code: container.op_code,
                op_param: container.op_param,
                op_active: u8::from(container.op_active),
                shift_k: container.shift_k,
                timestamp: container.timestamp,
            });
        }

        let mut outputs = Vec::with_capacity(inputs.len());
        outputs.resize_with(inputs.len(), || IfayContainerOutput {
            state: 0,
            prev_state: 0,
            shift_k: 0,
            timestamp: 0,
        });

        let ok = unsafe {
            ifay_execute_container_timestep_with_kernel(
                inputs.as_ptr(),
                inputs.len(),
                global_op,
                global_param,
                u8::from(shift.enable_local_ops),
                shift.shift_mode,
                shift.shift_seed,
                outputs.as_mut_ptr(),
            )
        };

        if !ok {
            return Err(AbiError::InvalidTransition(
                "container timestep with kernel execution failed".to_string(),
            ));
        }

        let results = outputs
            .into_iter()
            .map(|out| ContainerStepResult {
                state: out.state,
                prev_state: out.prev_state,
                shift_k: out.shift_k,
                timestamp: out.timestamp,
            })
            .collect();

        Ok(results)
    }

    fn container_plan_timestep(
        &self,
        plans: &[ContainerPlanRequest],
        global_op: u8,
        global_param: u8,
    ) -> Result<Vec<ContainerStepResult>, AbiError> {
        let version = self.abi_version();
        if version.major != self.version.major {
            return Err(AbiError::UnsupportedVersion(version.major, version.minor));
        }

        let (containers, op_codes, op_params, op_actives, op_stride) = Self::flatten_plan_buffers(plans);
        let mut outputs = vec![IfayContainerOutput { state: 0, prev_state: 0, shift_k: 0, timestamp: 0 }; plans.len()];

        let ok = unsafe {
            ifay_execute_container_plan_timestep(
                containers.as_ptr(),
                op_codes.as_ptr(),
                op_params.as_ptr(),
                op_actives.as_ptr(),
                op_stride,
                plans.len(),
                global_op,
                global_param,
                outputs.as_mut_ptr(),
            )
        };

        if !ok {
            return Err(AbiError::InvalidTransition("container plan timestep execution failed".to_string()));
        }

        Ok(outputs
            .into_iter()
            .map(|out| ContainerStepResult {
                state: out.state,
                prev_state: out.prev_state,
                shift_k: out.shift_k,
                timestamp: out.timestamp,
            })
            .collect())
    }

    fn container_plan_timestep_with_kernel(
        &self,
        plans: &[ContainerPlanRequest],
        global_op: u8,
        global_param: u8,
        shift: &KernelShiftConfig,
    ) -> Result<Vec<ContainerStepResult>, AbiError> {
        let version = self.abi_version();
        if version.major != self.version.major {
            return Err(AbiError::UnsupportedVersion(version.major, version.minor));
        }

        let (containers, op_codes, op_params, op_actives, op_stride) = Self::flatten_plan_buffers(plans);
        let mut outputs = vec![IfayContainerOutput { state: 0, prev_state: 0, shift_k: 0, timestamp: 0 }; plans.len()];

        let ok = unsafe {
            ifay_execute_container_plan_timestep_with_kernel(
                containers.as_ptr(),
                op_codes.as_ptr(),
                op_params.as_ptr(),
                op_actives.as_ptr(),
                op_stride,
                plans.len(),
                global_op,
                global_param,
                u8::from(shift.enable_local_ops),
                shift.shift_mode,
                shift.shift_seed,
                outputs.as_mut_ptr(),
            )
        };

        if !ok {
            return Err(AbiError::InvalidTransition("container plan timestep with kernel execution failed".to_string()));
        }

        Ok(outputs
            .into_iter()
            .map(|out| ContainerStepResult {
                state: out.state,
                prev_state: out.prev_state,
                shift_k: out.shift_k,
                timestamp: out.timestamp,
            })
            .collect())
    }

    fn container_plan_timestep_buffer(
        &self,
        plans: &[ContainerPlanRequest],
        global_op: u8,
        global_param: u8,
        use_kernel_shift: bool,
        shift: &KernelShiftConfig,
    ) -> Result<Vec<ContainerStepResult>, AbiError> {
        let version = self.abi_version();
        if version.major != self.version.major {
            return Err(AbiError::UnsupportedVersion(version.major, version.minor));
        }

        let op_stride = plans.iter().map(|p| p.operations.len()).max().unwrap_or(1).max(1);
        let mut states = Vec::with_capacity(plans.len());
        let mut prev_states = Vec::with_capacity(plans.len());
        let mut op_counts = Vec::with_capacity(plans.len());
        let mut op_codes = vec![0u16; plans.len() * op_stride];
        let mut op_params = vec![0u8; plans.len() * op_stride];
        let mut op_actives = vec![0u8; plans.len() * op_stride];

        for (i, plan) in plans.iter().enumerate() {
            states.push(plan.state);
            prev_states.push(plan.prev_state);
            op_counts.push(plan.operations.len().min(op_stride) as u16);
            for (j, op) in plan.operations.iter().take(op_stride).enumerate() {
                let idx = i * op_stride + j;
                op_codes[idx] = op.op_code;
                op_params[idx] = op.op_param;
                op_actives[idx] = u8::from(op.op_active);
            }
        }

        let mut out_states = vec![0u8; plans.len()];
        let mut out_prev_states = vec![0u8; plans.len()];
        let mut out_shift = vec![0u8; plans.len()];
        let mut out_timestamps = vec![0u64; plans.len()];

        let written = unsafe {
            ifay_execute_container_plan_timestep_buffer(
                states.as_ptr(),
                prev_states.as_ptr(),
                op_counts.as_ptr(),
                op_codes.as_ptr(),
                op_params.as_ptr(),
                op_actives.as_ptr(),
                op_stride,
                plans.len(),
                global_op,
                global_param,
                u8::from(use_kernel_shift),
                u8::from(shift.enable_local_ops),
                shift.shift_mode,
                shift.shift_seed,
                out_states.as_mut_ptr(),
                out_prev_states.as_mut_ptr(),
                out_shift.as_mut_ptr(),
                out_timestamps.as_mut_ptr(),
            )
        };

        if written != plans.len() {
            return Err(AbiError::InvalidTransition(format!(
                "buffer timestep wrote {} of {}",
                written,
                plans.len()
            )));
        }

        Ok((0..plans.len())
            .map(|i| ContainerStepResult {
                state: out_states[i],
                prev_state: out_prev_states[i],
                shift_k: out_shift[i],
                timestamp: out_timestamps[i],
            })
            .collect())
    }

    fn session_create(&self, plans: &[ContainerPlanRequest]) -> Result<SessionHandle, AbiError> {
        let version = self.abi_version();
        if version.major != self.version.major {
            return Err(AbiError::UnsupportedVersion(version.major, version.minor));
        }

        let (containers, op_codes, op_params, op_actives, op_stride) = Self::flatten_plan_buffers(plans);
        let mut handle = 0u64;
        let ok = unsafe {
            ifay_session_create(
                containers.as_ptr(),
                op_codes.as_ptr(),
                op_params.as_ptr(),
                op_actives.as_ptr(),
                op_stride,
                plans.len(),
                &mut handle as *mut _,
            )
        };

        if !ok || handle == 0 {
            return Err(AbiError::InvalidTransition("session create failed".to_string()));
        }

        Ok(SessionHandle(handle))
    }

    fn session_step(
        &self,
        handle: SessionHandle,
        global_op: u8,
        global_param: u8,
        use_kernel_shift: bool,
        shift: &KernelShiftConfig,
    ) -> Result<(), AbiError> {
        let version = self.abi_version();
        if version.major != self.version.major {
            return Err(AbiError::UnsupportedVersion(version.major, version.minor));
        }

        let ok = unsafe {
            ifay_session_step(
                handle.0,
                global_op,
                global_param,
                u8::from(use_kernel_shift),
                u8::from(shift.enable_local_ops),
                shift.shift_mode,
                shift.shift_seed,
            )
        };

        if !ok {
            return Err(AbiError::InvalidTransition("session step failed".to_string()));
        }

        Ok(())
    }

    fn session_snapshot(&self, handle: SessionHandle) -> Result<Vec<ContainerStepResult>, AbiError> {
        let version = self.abi_version();
        if version.major != self.version.major {
            return Err(AbiError::UnsupportedVersion(version.major, version.minor));
        }

        let size = unsafe { ifay_session_size(handle.0) };
        if size == 0 {
            return Ok(Vec::new());
        }

        let mut outputs = vec![IfayContainerOutput { state: 0, prev_state: 0, shift_k: 0, timestamp: 0 }; size];
        let written = unsafe { ifay_session_snapshot(handle.0, outputs.as_mut_ptr(), size) };
        if written != size {
            return Err(AbiError::InvalidTransition(format!(
                "session snapshot wrote {} of {}",
                written,
                size
            )));
        }

        Ok(outputs
            .into_iter()
            .map(|out| ContainerStepResult {
                state: out.state,
                prev_state: out.prev_state,
                shift_k: out.shift_k,
                timestamp: out.timestamp,
            })
            .collect())
    }

    fn session_destroy(&self, handle: SessionHandle) -> Result<(), AbiError> {
        let version = self.abi_version();
        if version.major != self.version.major {
            return Err(AbiError::UnsupportedVersion(version.major, version.minor));
        }

        let ok = unsafe { ifay_session_destroy(handle.0) };
        if !ok {
            return Err(AbiError::InvalidTransition("session destroy failed".to_string()));
        }
        Ok(())
    }

    fn runtime_profile_contract_ok(&self, profile: RuntimeProblemProfile) -> Result<bool, AbiError> {
        let version = self.abi_version();
        if version.major != self.version.major {
            return Err(AbiError::UnsupportedVersion(version.major, version.minor));
        }
        let ok = unsafe { ifay_runtime_profile_contract_ok(profile.code()) };
        Ok(ok)
    }

    fn generate_profile_operation_plan(
        &self,
        profile: RuntimeProblemProfile,
        base_param: u8,
    ) -> Result<Vec<ProfilePlanEntry>, AbiError> {
        let version = self.abi_version();
        if version.major != self.version.major {
            return Err(AbiError::UnsupportedVersion(version.major, version.minor));
        }

        let max_ops = 512usize;
        let mut op_codes = vec![0u16; max_ops];
        let mut op_params = vec![0u8; max_ops];
        let mut op_actives = vec![0u8; max_ops];

        let written = unsafe {
            ifay_generate_profile_operation_plan(
                profile.code(),
                base_param,
                op_codes.as_mut_ptr(),
                op_params.as_mut_ptr(),
                op_actives.as_mut_ptr(),
                max_ops,
            )
        };

        if written == 0 {
            return Err(AbiError::InvalidTransition(
                "profile operation plan generation returned no operations".to_string(),
            ));
        }

        Ok((0..written)
            .map(|i| ProfilePlanEntry {
                op_code: op_codes[i],
                op_param: op_params[i],
                op_active: op_actives[i] != 0,
            })
            .collect())
    }

    fn initialize_extended_container_plan(
        &self,
        req: &ExtendedInitRequest,
    ) -> Result<Vec<ContainerPlanRequest>, AbiError> {
        let version = self.abi_version();
        if version.major != self.version.major {
            return Err(AbiError::UnsupportedVersion(version.major, version.minor));
        }

        if req.shift_k > 7 {
            return Err(AbiError::InvalidTransition("shift_k must be <= 7".to_string()));
        }
        if req.depth < 0 || req.depth > 8192 {
            return Err(AbiError::InvalidTransition("depth must be in [0, 8192]".to_string()));
        }
        if req.count == 0 || req.count > 256 {
            return Err(AbiError::InvalidTransition("count must be in [1, 256]".to_string()));
        }
        if req.op_stride == 0 || req.op_stride > 512 {
            return Err(AbiError::InvalidTransition("op_stride must be in [1, 512]".to_string()));
        }

        let total_ops = req
            .count
            .checked_mul(req.op_stride)
            .ok_or_else(|| AbiError::InvalidTransition("op buffer size overflow".to_string()))?;

        let mut states = vec![0u8; req.count];
        let mut prev_states = vec![0u8; req.count];
        let mut shifts = vec![0u8; req.count];
        let mut timestamps = vec![0u64; req.count];
        let mut op_counts = vec![0u16; req.count];
        let mut op_codes = vec![0u16; total_ops];
        let mut op_params = vec![0u8; total_ops];
        let mut op_actives = vec![0u8; total_ops];

        let written = unsafe {
            ifay_initialize_extended_container_plan(
                req.profile.code(),
                req.shift_k,
                req.depth,
                req.base_param,
                req.timestamp,
                req.count,
                req.op_stride,
                states.as_mut_ptr(),
                prev_states.as_mut_ptr(),
                shifts.as_mut_ptr(),
                timestamps.as_mut_ptr(),
                op_counts.as_mut_ptr(),
                op_codes.as_mut_ptr(),
                op_params.as_mut_ptr(),
                op_actives.as_mut_ptr(),
            )
        };

        if written == 0 {
            return Err(AbiError::InvalidTransition(
                "extended container initialization failed".to_string(),
            ));
        }

        let mut out = Vec::with_capacity(written);
        for i in 0..written {
            let count = (op_counts[i] as usize).min(req.op_stride);
            let mut operations = Vec::with_capacity(count);
            for j in 0..count {
                let idx = i * req.op_stride + j;
                operations.push(PlanOperation {
                    op_code: op_codes[idx],
                    op_param: op_params[idx],
                    op_active: op_actives[idx] != 0,
                });
            }

            out.push(ContainerPlanRequest {
                container_id: i as u16,
                state: states[i],
                prev_state: prev_states[i],
                shift_k: shifts[i],
                timestamp: timestamps[i],
                operations,
            });
        }

        Ok(out)
    }

    fn session_query_state_at_or_before(
        &self,
        handle: SessionHandle,
        query_t: u64,
    ) -> Result<Vec<SessionTemporalState>, AbiError> {
        let version = self.abi_version();
        if version.major != self.version.major {
            return Err(AbiError::UnsupportedVersion(version.major, version.minor));
        }

        let size = unsafe { ifay_session_size(handle.0) };
        if size == 0 {
            return Ok(Vec::new());
        }

        let mut out_states = vec![0u8; size];
        let mut out_shift = vec![0u8; size];
        let written = unsafe {
            ifay_session_query_state_at_or_before(
                handle.0,
                query_t,
                out_states.as_mut_ptr(),
                out_shift.as_mut_ptr(),
                size,
            )
        };

        if written != size {
            return Err(AbiError::InvalidTransition(format!(
                "session temporal query wrote {} of {}",
                written, size
            )));
        }

        Ok((0..size)
            .map(|i| SessionTemporalState {
                state: out_states[i],
                shift_k: out_shift[i],
            })
            .collect())
    }

    fn generate_cayley_table_buffer(
        &self,
        mode: CayleyTableMode,
        depth: i32,
        shift_k: u8,
        max_cells: usize,
    ) -> Result<CayleyTableBuffer, AbiError> {
        let version = self.abi_version();
        if version.major != self.version.major {
            return Err(AbiError::UnsupportedVersion(version.major, version.minor));
        }

        if shift_k > 7 {
            return Err(AbiError::InvalidTransition("shift_k must be <= 7".to_string()));
        }
        if depth < 0 || depth > 8192 {
            return Err(AbiError::InvalidTransition("depth must be in [0, 8192]".to_string()));
        }

        let required = match mode {
            CayleyTableMode::Extended256 => 256usize * 256usize,
            CayleyTableMode::FullShift2048 => 2048usize * 2048usize,
        };
        if max_cells < required {
            return Err(AbiError::InvalidTransition(format!(
                "max_cells {} is below required {}",
                max_cells, required
            )));
        }

        let mut values = vec![0i32; required];
        let mut rows = 0usize;
        let mut cols = 0usize;
        let written = unsafe {
            ifay_generate_cayley_table_buffer(
                mode.code(),
                depth,
                shift_k,
                values.as_mut_ptr(),
                values.len(),
                &mut rows as *mut _,
                &mut cols as *mut _,
            )
        };

        if written == 0 || rows == 0 || cols == 0 || written != rows.saturating_mul(cols) {
            return Err(AbiError::InvalidTransition(
                "cayley table generation failed".to_string(),
            ));
        }
        values.truncate(written);

        Ok(CayleyTableBuffer { rows, cols, values })
    }

    fn pack_bits4x2_to_u8(&self, bits: [u8; 8]) -> Result<u8, AbiError> {
        let version = self.abi_version();
        if version.major != self.version.major {
            return Err(AbiError::UnsupportedVersion(version.major, version.minor));
        }

        let mut packed = 0u8;
        let ok = unsafe { ifay_pack_bits4x2_to_u8(bits.as_ptr(), &mut packed as *mut _) };
        if !ok {
            return Err(AbiError::InvalidTransition("pack bits failed".to_string()));
        }
        Ok(packed)
    }

    fn unpack_u8_to_bits4x2(&self, packed: u8) -> Result<[u8; 8], AbiError> {
        let version = self.abi_version();
        if version.major != self.version.major {
            return Err(AbiError::UnsupportedVersion(version.major, version.minor));
        }

        let mut bits = [0u8; 8];
        let ok = unsafe { ifay_unpack_u8_to_bits4x2(packed, bits.as_mut_ptr()) };
        if !ok {
            return Err(AbiError::InvalidTransition("unpack bits failed".to_string()));
        }
        Ok(bits)
    }
}
