#include <torch/torch.h>
#include <iostream>
#include <vector>
#include <list>
#include <map>
#include <numeric>  
#include <algorithm> 
#include <iomanip>
#include <fstream>
#include <bitset>
#include <set>
#include <array>
#include <string>
#include <cctype>
#include <functional>
#include <cstdint>
#include <cstddef>
#include <mutex>
#include <unordered_map>
#include "local_operations.hpp"

#if defined(_WIN32)
#define IFAY_EXPORT extern "C" __declspec(dllexport)
#else
#define IFAY_EXPORT extern "C" __attribute__((visibility("default")))
#endif

// Cross-platform popcount
inline int popcount(uint8_t x) {
#ifdef _MSC_VER
    return __popcnt(x);
#else
    return __builtin_popcount(x);
#endif
}

// ============================================================================
// Section 3.2: Shift Expansion
// ============================================================================
// Circular shift operator: Sₖ : F₂⁸ → F₂⁸ where k ∈ {0,...,7}
// Base state space: |F₂⁸| = 2⁸ = 256 distinct states
// State-Operator Pairs: F₂⁸ × {0,...,7} = 256 × 8 = 2048 pairs
// Note: Sₖ(x) ∈ F₂⁸ - shifting does not create new elements, only reorders bits
// ============================================================================

// Circular left shift operator for 8-bit values
// Sₖ rotates bits left by k positions (k ∈ {0,...,7})
inline uint8_t circular_shift_left(uint8_t x, uint8_t k) {
    k &= 7;  // Ensure k is in range [0,7]
    return (x << k) | (x >> (8 - k));
}

// Circular right shift operator (inverse of left shift)
inline uint8_t circular_shift_right(uint8_t x, uint8_t k) {
    k &= 7;  // Ensure k is in range [0,7]
    return (x >> k) | (x << (8 - k));
}

// ============================================================================
// Stable C ABI for Rust FFI Bridge
// ============================================================================
struct IfayTransitionInput {
    uint8_t state;
    uint16_t op_code;
    uint8_t param;
    uint8_t shift_k;
};

struct IfayTransitionOutput {
    uint8_t new_state;
};

struct IfayContainerInput {
    uint8_t state;
    uint8_t prev_state;
    uint16_t op_code;
    uint8_t op_param;
    uint8_t op_active;
    uint8_t shift_k;
    uint64_t timestamp;
};

struct IfayContainerOutput {
    uint8_t state;
    uint8_t prev_state;
    uint8_t shift_k;
    uint64_t timestamp;
};

struct IfayContainerPlanInput {
    uint8_t state;
    uint8_t prev_state;
    uint16_t op_count;
    uint8_t shift_k;
    uint64_t timestamp;
};

IFAY_EXPORT uint32_t ifay_abi_version() {
    return (1u << 16) | 0u;
}

IFAY_EXPORT bool ifay_transition_single(
    const IfayTransitionInput* input,
    IfayTransitionOutput* output
) {
    if (input == nullptr || output == nullptr) {
        return false;
    }

    if (input->op_code > 255) {
        return false;
    }

    uint8_t shifted = circular_shift_left(input->state, static_cast<uint8_t>(input->shift_k & 7));
    uint8_t transitioned = ifay_ops::apply_local_operation_code(
        static_cast<ifay_ops::OperatorCode>(input->op_code),
        shifted,
        input->param
    );

    output->new_state = transitioned;
    return true;
}

IFAY_EXPORT size_t ifay_transition_batch(
    const IfayTransitionInput* inputs,
    size_t count,
    IfayTransitionOutput* outputs
) {
    if (inputs == nullptr || outputs == nullptr) {
        return 0;
    }

    size_t written = 0;
    for (size_t i = 0; i < count; i++) {
        if (inputs[i].op_code > 255) {
            break;
        }

        uint8_t shifted = circular_shift_left(inputs[i].state, static_cast<uint8_t>(inputs[i].shift_k & 7));
        uint8_t transitioned = ifay_ops::apply_local_operation_code(
            static_cast<ifay_ops::OperatorCode>(inputs[i].op_code),
            shifted,
            inputs[i].param
        );

        outputs[i].new_state = transitioned;
        written++;
    }

    return written;
}

IFAY_EXPORT bool ifay_operation_contract_ok(
    uint16_t op_code,
    uint8_t state,
    uint8_t param
);

IFAY_EXPORT bool ifay_global_operation_contract_ok(
    uint8_t global_op,
    uint8_t global_param
);

IFAY_EXPORT bool ifay_execute_container_timestep(
    const IfayContainerInput* inputs,
    size_t count,
    uint8_t global_op,
    uint8_t global_param,
    IfayContainerOutput* outputs
);

IFAY_EXPORT bool ifay_execute_container_timestep_with_kernel(
    const IfayContainerInput* inputs,
    size_t count,
    uint8_t global_op,
    uint8_t global_param,
    uint8_t enable_local_ops,
    uint8_t shift_mode,
    uint8_t shift_seed,
    IfayContainerOutput* outputs
);

IFAY_EXPORT bool ifay_execute_container_plan_timestep(
    const IfayContainerPlanInput* containers,
    const uint16_t* op_codes,
    const uint8_t* op_params,
    const uint8_t* op_actives,
    size_t op_stride,
    size_t count,
    uint8_t global_op,
    uint8_t global_param,
    IfayContainerOutput* outputs
);

IFAY_EXPORT bool ifay_execute_container_plan_timestep_with_kernel(
    const IfayContainerPlanInput* containers,
    const uint16_t* op_codes,
    const uint8_t* op_params,
    const uint8_t* op_actives,
    size_t op_stride,
    size_t count,
    uint8_t global_op,
    uint8_t global_param,
    uint8_t enable_local_ops,
    uint8_t shift_mode,
    uint8_t shift_seed,
    IfayContainerOutput* outputs
);

IFAY_EXPORT size_t ifay_execute_container_plan_timestep_buffer(
    const uint8_t* states,
    const uint8_t* prev_states,
    const uint16_t* op_counts,
    const uint16_t* op_codes,
    const uint8_t* op_params,
    const uint8_t* op_actives,
    size_t op_stride,
    size_t count,
    uint8_t global_op,
    uint8_t global_param,
    uint8_t use_kernel_shift,
    uint8_t enable_local_ops,
    uint8_t shift_mode,
    uint8_t shift_seed,
    uint8_t* out_states,
    uint8_t* out_prev_states,
    uint8_t* out_shift,
    uint64_t* out_timestamps
);

IFAY_EXPORT bool ifay_session_create(
    const IfayContainerPlanInput* containers,
    const uint16_t* op_codes,
    const uint8_t* op_params,
    const uint8_t* op_actives,
    size_t op_stride,
    size_t count,
    uint64_t* out_handle
);

IFAY_EXPORT bool ifay_session_step(
    uint64_t handle,
    uint8_t global_op,
    uint8_t global_param,
    uint8_t use_kernel_shift,
    uint8_t enable_local_ops,
    uint8_t shift_mode,
    uint8_t shift_seed
);

IFAY_EXPORT size_t ifay_session_size(uint64_t handle);

IFAY_EXPORT size_t ifay_session_snapshot(
    uint64_t handle,
    IfayContainerOutput* outputs,
    size_t count
);

IFAY_EXPORT bool ifay_session_destroy(uint64_t handle);

IFAY_EXPORT bool ifay_runtime_profile_contract_ok(uint8_t profile);

IFAY_EXPORT size_t ifay_generate_profile_operation_plan(
    uint8_t profile,
    uint8_t base_param,
    uint16_t* out_codes,
    uint8_t* out_params,
    uint8_t* out_actives,
    size_t max_ops
);

IFAY_EXPORT size_t ifay_initialize_extended_container_plan(
    uint8_t profile,
    uint8_t shift_k,
    int32_t depth,
    uint8_t base_param,
    uint64_t timestamp,
    size_t count,
    size_t op_stride,
    uint8_t* out_states,
    uint8_t* out_prev_states,
    uint8_t* out_shift,
    uint64_t* out_timestamps,
    uint16_t* out_op_counts,
    uint16_t* out_op_codes,
    uint8_t* out_op_params,
    uint8_t* out_op_actives
);

IFAY_EXPORT size_t ifay_session_query_state_at_or_before(
    uint64_t handle,
    uint64_t query_t,
    uint8_t* out_states,
    uint8_t* out_shift,
    size_t count
);

IFAY_EXPORT size_t ifay_generate_cayley_table_buffer(
    uint8_t mode,
    int32_t depth,
    uint8_t shift_k,
    int32_t* out_values,
    size_t max_values,
    size_t* out_rows,
    size_t* out_cols
);

IFAY_EXPORT bool ifay_pack_bits4x2_to_u8(const uint8_t* bits, uint8_t* out_packed);

IFAY_EXPORT bool ifay_unpack_u8_to_bits4x2(uint8_t packed, uint8_t* out_bits);

// ============================================================================
// Unified Pack/Unpack Functions for F₂⁸
// These are the CANONICAL functions for tensor <-> uint8_t conversion
// ============================================================================

// Pack a 4x2 tensor into uint8_t (canonical implementation)
inline uint8_t pack_to_uint8(const torch::Tensor& tensor) {
    uint8_t packed_value = 0;
    auto flat = tensor.flatten();
    for (int i = 0; i < 8; i++) {
        packed_value |= (uint8_t(flat[i].item<int>() & 1) << i);
    }
    return packed_value;
}

// Unpack uint8_t to 4x2 tensor (canonical implementation)
inline torch::Tensor unpack_to_tensor(uint8_t packed_value) {
    torch::Tensor tensor = torch::zeros({4, 2}, torch::kInt32);
    int bit = 0;
    for (int i = 0; i < 4; i++) {
        for (int j = 0; j < 2; j++) {
            tensor[i][j] = (packed_value >> bit) & 1;
            bit++;
        }
    }
    return tensor;
}

// ============================================================================
// End Unified Pack/Unpack
// ============================================================================

// State-Operator Pair structure
// Represents an element of F₂⁸ × {0,...,7}
// Total universe size: 256 × 8 = 2048 state-operator pairs
struct StateOperatorPair {
    uint8_t state;      // The base state in F₂⁸ (0-255)
    uint8_t shift_k;    // The shift operator index (0-7)
    
    // Default constructor
    StateOperatorPair() : state(0), shift_k(0) {}
    
    // Parameterized constructor
    StateOperatorPair(uint8_t s, uint8_t k) : state(s), shift_k(k & 7) {}
    
    // Apply the shift operator to get the transformed state
    // Returns Sₖ(state) ∈ F₂⁸
    uint8_t apply_shift() const {
        return circular_shift_left(state, shift_k);
    }
    
    // Get the unique index in the 2048-element universe
    // Maps (state, k) → [0, 2047]
    uint16_t to_universe_index() const {
        return static_cast<uint16_t>(state) * 8 + shift_k;
    }
    
    // Create from universe index
    static StateOperatorPair from_universe_index(uint16_t idx) {
        return StateOperatorPair(idx / 8, idx % 8);
    }
    
    // Comparison for use in containers
    bool operator==(const StateOperatorPair& other) const {
        return state == other.state && shift_k == other.shift_k;
    }
    
    bool operator<(const StateOperatorPair& other) const {
        if (state != other.state) return state < other.state;
        return shift_k < other.shift_k;
    }
};

// ============================================================================
// Container Architecture Layer
// ============================================================================

enum class GlobalOperatorKind : uint8_t {
    DERIVATIVE = 0,
    INTEGRATION = 1,
    PERSISTENCE = 2,
    RELATIONAL_MAP = 3
};

using TimeStep = uint64_t;

enum class TemporalPhase : uint8_t {
    INIT = 0,
    TEMPORAL = 1,
    LOCAL = 2,
    GLOBAL = 3
};

using OperatorCode = ifay_ops::OperatorCode;

struct Operation {
    OperatorCode code = 0;
    uint8_t param = 0;
    bool active = true;
};

struct OperationRange {
    OperatorCode start_code = 0;
    OperatorCode end_code = 0;
    uint8_t base_param = 0;
    bool active = true;
};

enum class RuntimeProblemProfile : uint8_t {
    GENERAL = 0,
    LINEAR_ALGEBRA = 1,
    SIGNAL_DYNAMICS = 2,
    TRIGONOMETRIC = 3,
    SHIFT_HEAVY = 4
};

enum class ExecutionLayerRule : uint8_t {
    KERNEL_EVOLUTION = 0,
    CONTAINER = 1,
    PERSISTENCE = 2
};

struct Container {
    uint8_t state[8] = {0, 0, 0, 0, 0, 0, 0, 0};
    Operation op{};
    std::vector<Operation> op_plan{};
    TimeStep timestamp = 0;
    uint8_t prev_state[8] = {0, 0, 0, 0, 0, 0, 0, 0};

    struct TemporalSnapshot {
        TimeStep t = 0;
        uint8_t state_value = 0;
        uint8_t prev_state_value = 0;
        uint8_t shift_k = 0;
        TemporalPhase phase = TemporalPhase::INIT;
    };

    std::vector<TemporalSnapshot> history{};
    uint8_t canonical_seed = 0;
    uint8_t last_shift_k = 0;
};

inline uint8_t decode_bits_to_state(const uint8_t (&bits)[8]);

inline bool operation_contract_ok(const Operation& operation, uint8_t probe_state = 0) {
    if (!operation.active) {
        return true;
    }

    const auto traits = ifay_ops::get_operation_traits(operation.code);
    const auto contract = ifay_ops::validate_operation_contract(operation.code, probe_state, operation.param);
    return traits.time_safe && contract.ok();
}

inline bool operation_allowed_for_layer(const Operation& operation, ExecutionLayerRule layer) {
    if (!operation.active) {
        return true;
    }

    const auto traits = ifay_ops::get_operation_traits(operation.code);
    switch (layer) {
        case ExecutionLayerRule::KERNEL_EVOLUTION:
            return traits.invertible;
        case ExecutionLayerRule::PERSISTENCE:
            return traits.shift_based;
        case ExecutionLayerRule::CONTAINER:
        default:
            return true;
    }
}

inline void enforce_container_operation_policy(Container& container, ExecutionLayerRule layer) {
    uint8_t probe_state = decode_bits_to_state(container.state);

    if (!container.op_plan.empty()) {
        for (auto& operation : container.op_plan) {
            if (!operation_allowed_for_layer(operation, layer) || !operation_contract_ok(operation, probe_state)) {
                operation.active = false;
            }
        }

        auto first_active = std::find_if(container.op_plan.begin(), container.op_plan.end(), [](const Operation& op) {
            return op.active;
        });
        if (first_active != container.op_plan.end()) {
            container.op = *first_active;
        } else {
            container.op.active = false;
        }
        return;
    }

    if (!operation_allowed_for_layer(container.op, layer) || !operation_contract_ok(container.op, probe_state)) {
        container.op.active = false;
    }
}

struct TemporalKernel {
    using ShiftFunction = std::function<uint8_t(TimeStep, size_t, const Container&)>;

    TimeStep current_time = 0;
    ShiftFunction shift_fn{};

    uint8_t shift_at(TimeStep t, size_t container_index, const Container& container) const {
        if (!shift_fn) {
            return container.last_shift_k & 7;
        }
        return shift_fn(t, container_index, container) & 7;
    }

    TimeStep next_time() {
        current_time += 1;
        return current_time;
    }
};

inline void encode_state_to_bits(uint8_t value, uint8_t (&bits)[8]) {
    for (int i = 0; i < 8; i++) {
        bits[i] = (value >> i) & 1;
    }
}

inline uint8_t decode_bits_to_state(const uint8_t (&bits)[8]) {
    uint8_t value = 0;
    for (int i = 0; i < 8; i++) {
        value |= (uint8_t(bits[i] & 1) << i);
    }
    return value;
}

inline uint8_t persistence_map_forward(uint8_t previous_state, uint8_t previous_shift_k, uint8_t current_shift_k) {
    uint8_t delta = static_cast<uint8_t>((current_shift_k - previous_shift_k) & 7);
    return circular_shift_left(previous_state, delta);
}

inline uint8_t persistence_map_inverse(uint8_t current_state, uint8_t previous_shift_k, uint8_t current_shift_k) {
    uint8_t delta = static_cast<uint8_t>((current_shift_k - previous_shift_k) & 7);
    return circular_shift_right(current_state, delta);
}

inline void append_temporal_snapshot(Container& container, TimeStep t, TemporalPhase phase, uint8_t shift_k) {
    container.history.push_back(Container::TemporalSnapshot{
        t,
        decode_bits_to_state(container.state),
        decode_bits_to_state(container.prev_state),
        static_cast<uint8_t>(shift_k & 7),
        phase
    });
}

inline const Container::TemporalSnapshot* get_snapshot_at_or_before(const Container& container, TimeStep t) {
    for (auto it = container.history.rbegin(); it != container.history.rend(); ++it) {
        if (it->t <= t) {
            return &(*it);
        }
    }
    return nullptr;
}

inline uint8_t view_state_at_or_before(const Container& container, TimeStep t) {
    const auto* snapshot = get_snapshot_at_or_before(container, t);
    if (snapshot != nullptr) {
        return snapshot->state_value;
    }
    return decode_bits_to_state(container.state);
}

inline std::array<uint8_t, 8> view_bits_at_or_before(const Container& container, TimeStep t) {
    std::array<uint8_t, 8> bits{};
    uint8_t value = view_state_at_or_before(container, t);
    for (int i = 0; i < 8; i++) {
        bits[i] = (value >> i) & 1;
    }
    return bits;
}

inline torch::Tensor view_tensor_at_or_before(const Container& container, TimeStep t) {
    return unpack_to_tensor(view_state_at_or_before(container, t));
}

inline uint8_t view_shifted_state_at_or_before(const Container& container, TimeStep t, uint8_t shift_k) {
    return circular_shift_left(view_state_at_or_before(container, t), static_cast<uint8_t>(shift_k & 7));
}

inline StateOperatorPair view_pair_at_or_before(const Container& container, TimeStep t) {
    const auto* snapshot = get_snapshot_at_or_before(container, t);
    if (snapshot == nullptr) {
        return StateOperatorPair(decode_bits_to_state(container.state), container.last_shift_k & 7);
    }
    return StateOperatorPair(snapshot->state_value, snapshot->shift_k);
}

inline void apply_time_varying_shift(Container& container, TimeStep t, uint8_t shift_k_t) {
    uint8_t current = decode_bits_to_state(container.state);
    uint8_t evolved = persistence_map_forward(current, container.last_shift_k, shift_k_t);

    encode_state_to_bits(current, container.prev_state);
    encode_state_to_bits(evolved, container.state);

    container.last_shift_k = static_cast<uint8_t>(shift_k_t & 7);
    container.timestamp = t;
    append_temporal_snapshot(container, t, TemporalPhase::TEMPORAL, container.last_shift_k);
}

inline void apply_time_varying_shift_to_all(std::vector<Container>& containers, TemporalKernel& kernel, TimeStep t) {
    for (size_t i = 0; i < containers.size(); i++) {
        uint8_t shift_k_t = kernel.shift_at(t, i, containers[i]);
        apply_time_varying_shift(containers[i], t, shift_k_t);
    }
}

inline Container project_container_from_cayley_state(
    uint8_t cayley_state,
    OperatorCode op_code = 0,
    uint8_t op_param = 0,
    TimeStep timestamp = 0
) {
    Container container;
    encode_state_to_bits(cayley_state, container.state);
    encode_state_to_bits(cayley_state, container.prev_state);
    container.op = Operation{op_code, op_param, true};
    container.op_plan = {container.op};
    container.timestamp = timestamp;
    container.canonical_seed = cayley_state;
    container.last_shift_k = 0;
    append_temporal_snapshot(container, timestamp, TemporalPhase::INIT, container.last_shift_k);
    return container;
}

inline std::vector<Operation> expand_operation_range(const OperationRange& range) {
    std::vector<Operation> operations;
    if (range.start_code > range.end_code) {
        return operations;
    }

    operations.reserve(static_cast<size_t>(range.end_code - range.start_code + 1));
    for (uint16_t code = range.start_code; code <= range.end_code; ++code) {
        uint8_t relative = static_cast<uint8_t>(code - range.start_code);
        operations.push_back(Operation{static_cast<OperatorCode>(code), static_cast<uint8_t>(range.base_param + relative), range.active});
    }
    return operations;
}

inline void set_operation_plan(Container& container, const std::vector<Operation>& plan) {
    container.op_plan = plan;
    if (!container.op_plan.empty()) {
        container.op = container.op_plan.front();
    }
}

inline void set_operation_plan_for_all(
    std::vector<Container>& containers,
    const std::vector<Operation>& plan
) {
    for (auto& container : containers) {
        set_operation_plan(container, plan);
    }
}

inline RuntimeProblemProfile detect_problem_profile(const std::string& problem_hint) {
    std::string normalized;
    normalized.reserve(problem_hint.size());
    for (char ch : problem_hint) {
        normalized.push_back(static_cast<char>(std::tolower(static_cast<unsigned char>(ch))));
    }

    if (normalized.find("matrix") != std::string::npos ||
        normalized.find("linear") != std::string::npos ||
        normalized.find("tensor") != std::string::npos) {
        return RuntimeProblemProfile::LINEAR_ALGEBRA;
    }

    if (normalized.find("signal") != std::string::npos ||
        normalized.find("time") != std::string::npos ||
        normalized.find("dynamics") != std::string::npos ||
        normalized.find("derivative") != std::string::npos) {
        return RuntimeProblemProfile::SIGNAL_DYNAMICS;
    }

    if (normalized.find("sin") != std::string::npos ||
        normalized.find("cos") != std::string::npos ||
        normalized.find("trig") != std::string::npos) {
        return RuntimeProblemProfile::TRIGONOMETRIC;
    }

    if (normalized.find("shift") != std::string::npos ||
        normalized.find("rotate") != std::string::npos ||
        normalized.find("circular") != std::string::npos) {
        return RuntimeProblemProfile::SHIFT_HEAVY;
    }

    return RuntimeProblemProfile::GENERAL;
}

inline std::vector<OperationRange> build_operation_ranges_for_profile(
    RuntimeProblemProfile profile,
    uint8_t base_param = 0
) {
    switch (profile) {
        case RuntimeProblemProfile::LINEAR_ALGEBRA:
            return {
                {static_cast<OperatorCode>(ifay_ops::LocalOperatorType::ADD), static_cast<OperatorCode>(ifay_ops::LocalOperatorType::AFFINE_MAP_PROXY), base_param, true}
            };
        case RuntimeProblemProfile::SIGNAL_DYNAMICS:
            return {
                {static_cast<OperatorCode>(ifay_ops::LocalOperatorType::SHIFT_LEFT), static_cast<OperatorCode>(ifay_ops::LocalOperatorType::TEMPORAL_LAG_BLEND), base_param, true}
            };
        case RuntimeProblemProfile::TRIGONOMETRIC:
            return {
                {static_cast<OperatorCode>(ifay_ops::LocalOperatorType::SIN), static_cast<OperatorCode>(ifay_ops::LocalOperatorType::ATAN), base_param, true},
                {static_cast<OperatorCode>(ifay_ops::LocalOperatorType::SINH), static_cast<OperatorCode>(ifay_ops::LocalOperatorType::TANH), base_param, true}
            };
        case RuntimeProblemProfile::SHIFT_HEAVY:
            return {
                {static_cast<OperatorCode>(ifay_ops::LocalOperatorType::SHIFT_LEFT), static_cast<OperatorCode>(ifay_ops::LocalOperatorType::ROTATE_RIGHT), base_param, true},
                {static_cast<OperatorCode>(ifay_ops::LocalOperatorType::TOPO_NEIGHBOR_MASK), static_cast<OperatorCode>(ifay_ops::LocalOperatorType::TOPO_TRANSPORT_MAP), base_param, true}
            };
        case RuntimeProblemProfile::GENERAL:
        default:
            return {
                {static_cast<OperatorCode>(ifay_ops::LocalOperatorType::XOR), static_cast<OperatorCode>(ifay_ops::LocalOperatorType::AVG_PARAM), base_param, true},
                {static_cast<OperatorCode>(ifay_ops::LocalOperatorType::SIN), static_cast<OperatorCode>(ifay_ops::LocalOperatorType::RSQRT_SAFE), base_param, true},
                {static_cast<OperatorCode>(ifay_ops::LocalOperatorType::GRAPH_AGG_SUM), static_cast<OperatorCode>(ifay_ops::LocalOperatorType::GRAPH_CLUSTER_ASSIGN), base_param, true},
                {static_cast<OperatorCode>(ifay_ops::LocalOperatorType::HD_BIND), static_cast<OperatorCode>(ifay_ops::LocalOperatorType::HD_SEQUENCE_ENCODE), base_param, true},
                {static_cast<OperatorCode>(ifay_ops::LocalOperatorType::STAT_MEAN_PROXY), static_cast<OperatorCode>(ifay_ops::LocalOperatorType::THRESHOLD_STEP), base_param, true},
                {static_cast<OperatorCode>(ifay_ops::LocalOperatorType::ACT_RELU), static_cast<OperatorCode>(ifay_ops::LocalOperatorType::ACT_GELU_APPROX), base_param, true}
            };
    }
}

inline std::vector<Operation> build_operation_plan_from_ranges(const std::vector<OperationRange>& ranges) {
    std::vector<Operation> plan;
    for (const auto& range : ranges) {
        auto expanded = expand_operation_range(range);
        plan.insert(plan.end(), expanded.begin(), expanded.end());
    }
    return plan;
}

inline std::vector<Operation> build_operation_plan_for_problem(
    const std::string& problem_hint,
    uint8_t base_param = 0
) {
    RuntimeProblemProfile profile = detect_problem_profile(problem_hint);
    return build_operation_plan_from_ranges(build_operation_ranges_for_profile(profile, base_param));
}

inline bool runtime_problem_profile_from_code(uint8_t code, RuntimeProblemProfile* out_profile) {
    if (out_profile == nullptr) {
        return false;
    }

    switch (code) {
        case 0:
            *out_profile = RuntimeProblemProfile::GENERAL;
            return true;
        case 1:
            *out_profile = RuntimeProblemProfile::LINEAR_ALGEBRA;
            return true;
        case 2:
            *out_profile = RuntimeProblemProfile::SIGNAL_DYNAMICS;
            return true;
        case 3:
            *out_profile = RuntimeProblemProfile::TRIGONOMETRIC;
            return true;
        case 4:
            *out_profile = RuntimeProblemProfile::SHIFT_HEAVY;
            return true;
        default:
            return false;
    }
}

inline uint8_t project_cayley_state_from_container(const Container& container) {
    return decode_bits_to_state(container.state);
}

inline uint8_t project_prev_cayley_state_from_container(const Container& container) {
    return decode_bits_to_state(container.prev_state);
}

inline void apply_local_operation(Container& container) {
    uint8_t state = project_cayley_state_from_container(container);

    if (!container.op_plan.empty()) {
        for (const auto& operation : container.op_plan) {
            if (!operation.active) {
                continue;
            }
            state = ifay_ops::apply_local_operation_code(operation.code, state, operation.param);
        }
        encode_state_to_bits(state, container.state);
        container.op = container.op_plan.front();
        return;
    }

    if (!container.op.active) {
        return;
    }

    state = ifay_ops::apply_local_operation_code(container.op.code, state, container.op.param);
    encode_state_to_bits(state, container.state);
}

struct EnvManager {
    std::vector<Container>& containers;

    void derivative() {
        for (auto& container : containers) {
            uint8_t current = project_cayley_state_from_container(container);
            uint8_t prev = project_prev_cayley_state_from_container(container);
            uint8_t delta = current ^ prev;
            encode_state_to_bits(current, container.prev_state);
            encode_state_to_bits(delta, container.state);
        }
    }

    void integrate() {
        uint8_t accumulator = 0;
        for (auto& container : containers) {
            uint8_t current = project_cayley_state_from_container(container);
            accumulator ^= current;
            encode_state_to_bits(current, container.prev_state);
            encode_state_to_bits(accumulator, container.state);
        }
    }

    void persist(uint8_t shift_k = 0) {
        for (auto& container : containers) {
            uint8_t current = project_cayley_state_from_container(container);
            uint8_t shifted = circular_shift_left(current, shift_k & 7);
            encode_state_to_bits(current, container.prev_state);
            encode_state_to_bits(shifted, container.state);
        }
    }

    void relational_map() {
        if (containers.empty()) {
            return;
        }

        std::vector<uint8_t> snapshot;
        snapshot.reserve(containers.size());
        for (const auto& container : containers) {
            snapshot.push_back(project_cayley_state_from_container(container));
        }

        for (size_t i = 0; i < containers.size(); i++) {
            uint8_t current = snapshot[i];
            uint8_t next = snapshot[(i + 1) % containers.size()];
            uint8_t mapped = current ^ next;
            encode_state_to_bits(current, containers[i].prev_state);
            encode_state_to_bits(mapped, containers[i].state);
        }
    }
};

inline void apply_global_operation(
    EnvManager& env,
    GlobalOperatorKind op_kind,
    uint8_t param = 0
) {
    switch (op_kind) {
        case GlobalOperatorKind::DERIVATIVE:
            env.derivative();
            break;
        case GlobalOperatorKind::INTEGRATION:
            env.integrate();
            break;
        case GlobalOperatorKind::PERSISTENCE:
            env.persist(param & 7);
            break;
        case GlobalOperatorKind::RELATIONAL_MAP:
            env.relational_map();
            break;
        default:
            break;
    }
}

inline std::vector<Container> initialize_container_layer_from_cayley_universe(
    uint8_t shift_k = 0,
    uint8_t default_local_op = static_cast<uint8_t>(ifay_ops::LocalOperatorType::XOR),
    uint8_t default_param = 0,
    TimeStep timestamp = 0
) {
    std::vector<Container> containers;
    containers.reserve(256);

    for (int state = 0; state < 256; state++) {
        uint8_t projected = circular_shift_left(static_cast<uint8_t>(state), shift_k & 7);
        containers.push_back(project_container_from_cayley_state(
            projected,
            default_local_op,
            default_param,
            timestamp
        ));
    }

    return containers;
}

inline std::vector<Container> initialize_container_layer_from_cayley_universe_with_problem_profile(
    const std::string& problem_hint,
    uint8_t shift_k = 0,
    uint8_t base_param = 0,
    TimeStep timestamp = 0
) {
    auto containers = initialize_container_layer_from_cayley_universe(
        shift_k,
        static_cast<uint8_t>(ifay_ops::LocalOperatorType::XOR),
        base_param,
        timestamp
    );

    auto plan = build_operation_plan_for_problem(problem_hint, base_param);
    set_operation_plan_for_all(containers, plan);
    return containers;
}

inline std::vector<Container> initialize_container_layer_from_extended_states(
    uint8_t shift_k = 0,
    int depth = 0,
    uint8_t default_local_op = static_cast<uint8_t>(ifay_ops::LocalOperatorType::XOR),
    uint8_t default_param = 0,
    TimeStep timestamp = 0
);

inline std::vector<Container> initialize_container_layer_from_extended_states_with_problem_profile(
    const std::string& problem_hint,
    uint8_t shift_k = 0,
    int depth = 0,
    uint8_t base_param = 0,
    TimeStep timestamp = 0
);

inline void execute_container_timestep(
    std::vector<Container>& containers,
    GlobalOperatorKind global_op,
    uint8_t global_param = 0
) {
    TimeStep next_t = containers.empty() ? 1 : (containers.front().timestamp + 1);

    for (auto& container : containers) {
        enforce_container_operation_policy(container, ExecutionLayerRule::CONTAINER);
        apply_local_operation(container);
        container.timestamp = next_t;
        append_temporal_snapshot(container, next_t, TemporalPhase::LOCAL, container.last_shift_k);
    }

    EnvManager env{containers};
    apply_global_operation(env, global_op, global_param);

    for (auto& container : containers) {
        container.timestamp = next_t;
        append_temporal_snapshot(container, next_t, TemporalPhase::GLOBAL, container.last_shift_k);
    }
}

inline void execute_container_timestep_with_kernel(
    std::vector<Container>& containers,
    TemporalKernel& kernel,
    GlobalOperatorKind global_op,
    uint8_t global_param = 0,
    bool enable_local_ops = true
) {
    TimeStep t = kernel.next_time();

    ExecutionLayerRule local_rule = (global_op == GlobalOperatorKind::PERSISTENCE)
        ? ExecutionLayerRule::PERSISTENCE
        : ExecutionLayerRule::KERNEL_EVOLUTION;

    apply_time_varying_shift_to_all(containers, kernel, t);

    if (enable_local_ops) {
        for (auto& container : containers) {
            enforce_container_operation_policy(container, local_rule);
            apply_local_operation(container);
            container.timestamp = t;
            append_temporal_snapshot(container, t, TemporalPhase::LOCAL, container.last_shift_k);
        }
    }

    EnvManager env{containers};
    apply_global_operation(env, global_op, global_param);

    for (auto& container : containers) {
        container.timestamp = t;
        append_temporal_snapshot(container, t, TemporalPhase::GLOBAL, container.last_shift_k);
    }
}

IFAY_EXPORT bool ifay_operation_contract_ok(
    uint16_t op_code,
    uint8_t state,
    uint8_t param
) {
    if (op_code > 255) {
        return false;
    }

    auto contract = ifay_ops::validate_operation_contract(
        static_cast<ifay_ops::OperatorCode>(op_code),
        state,
        param
    );
    auto traits = ifay_ops::get_operation_traits(static_cast<ifay_ops::OperatorCode>(op_code));
    return traits.time_safe && contract.ok();
}

IFAY_EXPORT bool ifay_global_operation_contract_ok(
    uint8_t global_op,
    uint8_t global_param
) {
    (void)global_param;
    return global_op <= static_cast<uint8_t>(GlobalOperatorKind::RELATIONAL_MAP);
}

IFAY_EXPORT bool ifay_execute_container_timestep(
    const IfayContainerInput* inputs,
    size_t count,
    uint8_t global_op,
    uint8_t global_param,
    IfayContainerOutput* outputs
) {
    if (inputs == nullptr || outputs == nullptr) {
        return false;
    }

    if (global_op > static_cast<uint8_t>(GlobalOperatorKind::RELATIONAL_MAP)) {
        return false;
    }

    std::vector<Container> containers;
    containers.reserve(count);

    for (size_t i = 0; i < count; i++) {
        if (inputs[i].op_code > 255) {
            return false;
        }

        Container container;
        encode_state_to_bits(inputs[i].state, container.state);
        encode_state_to_bits(inputs[i].prev_state, container.prev_state);
        container.op = Operation{
            static_cast<OperatorCode>(inputs[i].op_code),
            inputs[i].op_param,
            inputs[i].op_active != 0
        };
        container.op_plan = {container.op};
        container.last_shift_k = static_cast<uint8_t>(inputs[i].shift_k & 7);
        container.timestamp = static_cast<TimeStep>(inputs[i].timestamp);
        append_temporal_snapshot(container, container.timestamp, TemporalPhase::INIT, container.last_shift_k);
        containers.push_back(container);
    }

    execute_container_timestep(
        containers,
        static_cast<GlobalOperatorKind>(global_op),
        global_param
    );

    for (size_t i = 0; i < count; i++) {
        outputs[i].state = project_cayley_state_from_container(containers[i]);
        outputs[i].prev_state = project_prev_cayley_state_from_container(containers[i]);
        outputs[i].shift_k = containers[i].last_shift_k;
        outputs[i].timestamp = containers[i].timestamp;
    }

    return true;
}

IFAY_EXPORT bool ifay_execute_container_timestep_with_kernel(
    const IfayContainerInput* inputs,
    size_t count,
    uint8_t global_op,
    uint8_t global_param,
    uint8_t enable_local_ops,
    uint8_t shift_mode,
    uint8_t shift_seed,
    IfayContainerOutput* outputs
) {
    if (inputs == nullptr || outputs == nullptr) {
        return false;
    }

    if (global_op > static_cast<uint8_t>(GlobalOperatorKind::RELATIONAL_MAP)) {
        return false;
    }

    std::vector<Container> containers;
    containers.reserve(count);
    TimeStep max_timestamp = 0;

    for (size_t i = 0; i < count; i++) {
        if (inputs[i].op_code > 255) {
            return false;
        }

        Container container;
        encode_state_to_bits(inputs[i].state, container.state);
        encode_state_to_bits(inputs[i].prev_state, container.prev_state);
        container.op = Operation{
            static_cast<OperatorCode>(inputs[i].op_code),
            inputs[i].op_param,
            inputs[i].op_active != 0
        };
        container.op_plan = {container.op};
        container.last_shift_k = static_cast<uint8_t>(inputs[i].shift_k & 7);
        container.timestamp = static_cast<TimeStep>(inputs[i].timestamp);
        if (container.timestamp > max_timestamp) {
            max_timestamp = container.timestamp;
        }
        append_temporal_snapshot(container, container.timestamp, TemporalPhase::INIT, container.last_shift_k);
        containers.push_back(container);
    }

    TemporalKernel kernel;
    kernel.current_time = max_timestamp;
    kernel.shift_fn = [shift_mode, shift_seed](TimeStep t, size_t container_index, const Container& container) -> uint8_t {
        uint8_t base = static_cast<uint8_t>(shift_seed & 7);
        switch (shift_mode) {
            case 0:
                return static_cast<uint8_t>((container.last_shift_k + base) & 7);
            case 1:
                return static_cast<uint8_t>((base + static_cast<uint8_t>(t & 7) + static_cast<uint8_t>(container_index & 7)) & 7);
            case 2: {
                uint8_t state = decode_bits_to_state(container.state);
                return static_cast<uint8_t>((base + popcount(state) + static_cast<uint8_t>(t & 7)) & 7);
            }
            default:
                return static_cast<uint8_t>((container.last_shift_k + base + static_cast<uint8_t>(t & 7)) & 7);
        }
    };

    execute_container_timestep_with_kernel(
        containers,
        kernel,
        static_cast<GlobalOperatorKind>(global_op),
        global_param,
        enable_local_ops != 0
    );

    for (size_t i = 0; i < count; i++) {
        outputs[i].state = project_cayley_state_from_container(containers[i]);
        outputs[i].prev_state = project_prev_cayley_state_from_container(containers[i]);
        outputs[i].shift_k = containers[i].last_shift_k;
        outputs[i].timestamp = containers[i].timestamp;
    }

    return true;
}

static std::vector<Container> build_containers_from_plan_inputs(
    const IfayContainerPlanInput* containers,
    const uint16_t* op_codes,
    const uint8_t* op_params,
    const uint8_t* op_actives,
    size_t op_stride,
    size_t count,
    bool* ok
) {
    std::vector<Container> out;
    out.reserve(count);
    *ok = true;

    if (containers == nullptr || op_codes == nullptr || op_params == nullptr || op_actives == nullptr || op_stride == 0) {
        *ok = false;
        return out;
    }

    for (size_t i = 0; i < count; i++) {
        Container container;
        encode_state_to_bits(containers[i].state, container.state);
        encode_state_to_bits(containers[i].prev_state, container.prev_state);
        container.last_shift_k = static_cast<uint8_t>(containers[i].shift_k & 7);
        container.timestamp = static_cast<TimeStep>(containers[i].timestamp);

        size_t op_count = static_cast<size_t>(containers[i].op_count);
        op_count = std::min(op_count, op_stride);
        container.op_plan.reserve(op_count);
        for (size_t j = 0; j < op_count; j++) {
            size_t idx = i * op_stride + j;
            if (op_codes[idx] > 255) {
                *ok = false;
                return {};
            }

            container.op_plan.push_back(Operation{
                static_cast<OperatorCode>(op_codes[idx]),
                op_params[idx],
                op_actives[idx] != 0
            });
        }

        if (!container.op_plan.empty()) {
            container.op = container.op_plan.front();
        }

        append_temporal_snapshot(container, container.timestamp, TemporalPhase::INIT, container.last_shift_k);
        out.push_back(container);
    }

    return out;
}

static TemporalKernel make_temporal_kernel_for_mode(
    TimeStep start_time,
    uint8_t shift_mode,
    uint8_t shift_seed
) {
    TemporalKernel kernel;
    kernel.current_time = start_time;
    kernel.shift_fn = [shift_mode, shift_seed](TimeStep t, size_t container_index, const Container& container) -> uint8_t {
        uint8_t base = static_cast<uint8_t>(shift_seed & 7);
        switch (shift_mode) {
            case 0:
                return static_cast<uint8_t>((container.last_shift_k + base) & 7);
            case 1:
                return static_cast<uint8_t>((base + static_cast<uint8_t>(t & 7) + static_cast<uint8_t>(container_index & 7)) & 7);
            case 2: {
                uint8_t state = decode_bits_to_state(container.state);
                return static_cast<uint8_t>((base + popcount(state) + static_cast<uint8_t>(t & 7)) & 7);
            }
            default:
                return static_cast<uint8_t>((container.last_shift_k + base + static_cast<uint8_t>(t & 7)) & 7);
        }
    };
    return kernel;
}

IFAY_EXPORT bool ifay_execute_container_plan_timestep(
    const IfayContainerPlanInput* containers,
    const uint16_t* op_codes,
    const uint8_t* op_params,
    const uint8_t* op_actives,
    size_t op_stride,
    size_t count,
    uint8_t global_op,
    uint8_t global_param,
    IfayContainerOutput* outputs
) {
    if (outputs == nullptr || global_op > static_cast<uint8_t>(GlobalOperatorKind::RELATIONAL_MAP)) {
        return false;
    }

    bool ok = true;
    auto runtime_containers = build_containers_from_plan_inputs(containers, op_codes, op_params, op_actives, op_stride, count, &ok);
    if (!ok) {
        return false;
    }

    execute_container_timestep(runtime_containers, static_cast<GlobalOperatorKind>(global_op), global_param);

    for (size_t i = 0; i < count; i++) {
        outputs[i].state = project_cayley_state_from_container(runtime_containers[i]);
        outputs[i].prev_state = project_prev_cayley_state_from_container(runtime_containers[i]);
        outputs[i].shift_k = runtime_containers[i].last_shift_k;
        outputs[i].timestamp = runtime_containers[i].timestamp;
    }

    return true;
}

IFAY_EXPORT bool ifay_execute_container_plan_timestep_with_kernel(
    const IfayContainerPlanInput* containers,
    const uint16_t* op_codes,
    const uint8_t* op_params,
    const uint8_t* op_actives,
    size_t op_stride,
    size_t count,
    uint8_t global_op,
    uint8_t global_param,
    uint8_t enable_local_ops,
    uint8_t shift_mode,
    uint8_t shift_seed,
    IfayContainerOutput* outputs
) {
    if (outputs == nullptr || global_op > static_cast<uint8_t>(GlobalOperatorKind::RELATIONAL_MAP)) {
        return false;
    }

    bool ok = true;
    auto runtime_containers = build_containers_from_plan_inputs(containers, op_codes, op_params, op_actives, op_stride, count, &ok);
    if (!ok) {
        return false;
    }

    TimeStep max_timestamp = 0;
    for (const auto& c : runtime_containers) {
        max_timestamp = std::max(max_timestamp, c.timestamp);
    }

    auto kernel = make_temporal_kernel_for_mode(max_timestamp, shift_mode, shift_seed);
    execute_container_timestep_with_kernel(
        runtime_containers,
        kernel,
        static_cast<GlobalOperatorKind>(global_op),
        global_param,
        enable_local_ops != 0
    );

    for (size_t i = 0; i < count; i++) {
        outputs[i].state = project_cayley_state_from_container(runtime_containers[i]);
        outputs[i].prev_state = project_prev_cayley_state_from_container(runtime_containers[i]);
        outputs[i].shift_k = runtime_containers[i].last_shift_k;
        outputs[i].timestamp = runtime_containers[i].timestamp;
    }

    return true;
}

IFAY_EXPORT size_t ifay_execute_container_plan_timestep_buffer(
    const uint8_t* states,
    const uint8_t* prev_states,
    const uint16_t* op_counts,
    const uint16_t* op_codes,
    const uint8_t* op_params,
    const uint8_t* op_actives,
    size_t op_stride,
    size_t count,
    uint8_t global_op,
    uint8_t global_param,
    uint8_t use_kernel_shift,
    uint8_t enable_local_ops,
    uint8_t shift_mode,
    uint8_t shift_seed,
    uint8_t* out_states,
    uint8_t* out_prev_states,
    uint8_t* out_shift,
    uint64_t* out_timestamps
) {
    if (states == nullptr || prev_states == nullptr || op_counts == nullptr || op_codes == nullptr ||
        op_params == nullptr || op_actives == nullptr || out_states == nullptr || out_prev_states == nullptr ||
        out_shift == nullptr || out_timestamps == nullptr || op_stride == 0) {
        return 0;
    }

    std::vector<IfayContainerPlanInput> plan_inputs(count);
    for (size_t i = 0; i < count; i++) {
        plan_inputs[i] = IfayContainerPlanInput{
            states[i],
            prev_states[i],
            op_counts[i],
            0,
            0
        };
    }

    std::vector<IfayContainerOutput> outputs(count);
    bool ok = false;
    if (use_kernel_shift != 0) {
        ok = ifay_execute_container_plan_timestep_with_kernel(
            plan_inputs.data(),
            op_codes,
            op_params,
            op_actives,
            op_stride,
            count,
            global_op,
            global_param,
            enable_local_ops,
            shift_mode,
            shift_seed,
            outputs.data()
        );
    } else {
        ok = ifay_execute_container_plan_timestep(
            plan_inputs.data(),
            op_codes,
            op_params,
            op_actives,
            op_stride,
            count,
            global_op,
            global_param,
            outputs.data()
        );
    }

    if (!ok) {
        return 0;
    }

    for (size_t i = 0; i < count; i++) {
        out_states[i] = outputs[i].state;
        out_prev_states[i] = outputs[i].prev_state;
        out_shift[i] = outputs[i].shift_k;
        out_timestamps[i] = outputs[i].timestamp;
    }

    return count;
}

static std::mutex g_ifay_sessions_mutex;
static std::unordered_map<uint64_t, std::vector<Container>> g_ifay_sessions;
static uint64_t g_ifay_next_session = 1;

IFAY_EXPORT bool ifay_session_create(
    const IfayContainerPlanInput* containers,
    const uint16_t* op_codes,
    const uint8_t* op_params,
    const uint8_t* op_actives,
    size_t op_stride,
    size_t count,
    uint64_t* out_handle
) {
    if (out_handle == nullptr) {
        return false;
    }

    bool ok = true;
    auto runtime_containers = build_containers_from_plan_inputs(containers, op_codes, op_params, op_actives, op_stride, count, &ok);
    if (!ok) {
        return false;
    }

    std::lock_guard<std::mutex> lock(g_ifay_sessions_mutex);
    uint64_t handle = g_ifay_next_session++;
    g_ifay_sessions.emplace(handle, std::move(runtime_containers));
    *out_handle = handle;
    return true;
}

IFAY_EXPORT bool ifay_session_step(
    uint64_t handle,
    uint8_t global_op,
    uint8_t global_param,
    uint8_t use_kernel_shift,
    uint8_t enable_local_ops,
    uint8_t shift_mode,
    uint8_t shift_seed
) {
    if (global_op > static_cast<uint8_t>(GlobalOperatorKind::RELATIONAL_MAP)) {
        return false;
    }

    std::lock_guard<std::mutex> lock(g_ifay_sessions_mutex);
    auto it = g_ifay_sessions.find(handle);
    if (it == g_ifay_sessions.end()) {
        return false;
    }

    auto& containers = it->second;
    if (use_kernel_shift != 0) {
        TimeStep max_timestamp = 0;
        for (const auto& c : containers) {
            max_timestamp = std::max(max_timestamp, c.timestamp);
        }
        auto kernel = make_temporal_kernel_for_mode(max_timestamp, shift_mode, shift_seed);
        execute_container_timestep_with_kernel(
            containers,
            kernel,
            static_cast<GlobalOperatorKind>(global_op),
            global_param,
            enable_local_ops != 0
        );
    } else {
        execute_container_timestep(containers, static_cast<GlobalOperatorKind>(global_op), global_param);
    }

    return true;
}

IFAY_EXPORT size_t ifay_session_size(uint64_t handle) {
    std::lock_guard<std::mutex> lock(g_ifay_sessions_mutex);
    auto it = g_ifay_sessions.find(handle);
    if (it == g_ifay_sessions.end()) {
        return 0;
    }
    return it->second.size();
}

IFAY_EXPORT size_t ifay_session_snapshot(
    uint64_t handle,
    IfayContainerOutput* outputs,
    size_t count
) {
    if (outputs == nullptr) {
        return 0;
    }

    std::lock_guard<std::mutex> lock(g_ifay_sessions_mutex);
    auto it = g_ifay_sessions.find(handle);
    if (it == g_ifay_sessions.end()) {
        return 0;
    }

    const auto& containers = it->second;
    size_t written = std::min(count, containers.size());
    for (size_t i = 0; i < written; i++) {
        outputs[i].state = project_cayley_state_from_container(containers[i]);
        outputs[i].prev_state = project_prev_cayley_state_from_container(containers[i]);
        outputs[i].shift_k = containers[i].last_shift_k;
        outputs[i].timestamp = containers[i].timestamp;
    }
    return written;
}

IFAY_EXPORT bool ifay_session_destroy(uint64_t handle) {
    std::lock_guard<std::mutex> lock(g_ifay_sessions_mutex);
    return g_ifay_sessions.erase(handle) > 0;
}

IFAY_EXPORT bool ifay_runtime_profile_contract_ok(uint8_t profile) {
    RuntimeProblemProfile parsed{};
    return runtime_problem_profile_from_code(profile, &parsed);
}

IFAY_EXPORT size_t ifay_generate_profile_operation_plan(
    uint8_t profile,
    uint8_t base_param,
    uint16_t* out_codes,
    uint8_t* out_params,
    uint8_t* out_actives,
    size_t max_ops
) {
    if (out_codes == nullptr || out_params == nullptr || out_actives == nullptr || max_ops == 0) {
        return 0;
    }

    RuntimeProblemProfile parsed{};
    if (!runtime_problem_profile_from_code(profile, &parsed)) {
        return 0;
    }

    auto plan = build_operation_plan_from_ranges(build_operation_ranges_for_profile(parsed, base_param));
    size_t written = std::min(max_ops, plan.size());
    for (size_t i = 0; i < written; i++) {
        out_codes[i] = static_cast<uint16_t>(plan[i].code);
        out_params[i] = plan[i].param;
        out_actives[i] = plan[i].active ? 1 : 0;
    }
    return written;
}

IFAY_EXPORT size_t ifay_initialize_extended_container_plan(
    uint8_t profile,
    uint8_t shift_k,
    int32_t depth,
    uint8_t base_param,
    uint64_t timestamp,
    size_t count,
    size_t op_stride,
    uint8_t* out_states,
    uint8_t* out_prev_states,
    uint8_t* out_shift,
    uint64_t* out_timestamps,
    uint16_t* out_op_counts,
    uint16_t* out_op_codes,
    uint8_t* out_op_params,
    uint8_t* out_op_actives
) {
    if (out_states == nullptr || out_prev_states == nullptr || out_shift == nullptr || out_timestamps == nullptr ||
        out_op_counts == nullptr || out_op_codes == nullptr || out_op_params == nullptr || out_op_actives == nullptr ||
        op_stride == 0 || count == 0) {
        return 0;
    }

    RuntimeProblemProfile parsed{};
    if (!runtime_problem_profile_from_code(profile, &parsed)) {
        return 0;
    }

    auto ranges = build_operation_ranges_for_profile(parsed, base_param);
    auto op_plan = build_operation_plan_from_ranges(ranges);
    auto containers = initialize_container_layer_from_extended_states(
        static_cast<uint8_t>(shift_k & 7),
        static_cast<int>(depth),
        static_cast<uint8_t>(ifay_ops::LocalOperatorType::XOR),
        base_param,
        static_cast<TimeStep>(timestamp)
    );

    size_t written = std::min(count, containers.size());
    size_t each_ops = std::min(op_stride, op_plan.size());

    for (size_t i = 0; i < written; i++) {
        out_states[i] = project_cayley_state_from_container(containers[i]);
        out_prev_states[i] = project_prev_cayley_state_from_container(containers[i]);
        out_shift[i] = containers[i].last_shift_k;
        out_timestamps[i] = static_cast<uint64_t>(containers[i].timestamp);
        out_op_counts[i] = static_cast<uint16_t>(each_ops);

        for (size_t j = 0; j < each_ops; j++) {
            size_t idx = i * op_stride + j;
            out_op_codes[idx] = static_cast<uint16_t>(op_plan[j].code);
            out_op_params[idx] = op_plan[j].param;
            out_op_actives[idx] = op_plan[j].active ? 1 : 0;
        }

        for (size_t j = each_ops; j < op_stride; j++) {
            size_t idx = i * op_stride + j;
            out_op_codes[idx] = 0;
            out_op_params[idx] = 0;
            out_op_actives[idx] = 0;
        }
    }

    return written;
}

IFAY_EXPORT size_t ifay_session_query_state_at_or_before(
    uint64_t handle,
    uint64_t query_t,
    uint8_t* out_states,
    uint8_t* out_shift,
    size_t count
) {
    if (out_states == nullptr || out_shift == nullptr || count == 0) {
        return 0;
    }

    std::lock_guard<std::mutex> lock(g_ifay_sessions_mutex);
    auto it = g_ifay_sessions.find(handle);
    if (it == g_ifay_sessions.end()) {
        return 0;
    }

    const auto& containers = it->second;
    size_t written = std::min(count, containers.size());
    for (size_t i = 0; i < written; i++) {
        auto pair = view_pair_at_or_before(containers[i], static_cast<TimeStep>(query_t));
        out_states[i] = pair.state;
        out_shift[i] = pair.shift_k;
    }
    return written;
}

IFAY_EXPORT bool ifay_pack_bits4x2_to_u8(const uint8_t* bits, uint8_t* out_packed) {
    if (bits == nullptr || out_packed == nullptr) {
        return false;
    }

    uint8_t packed = 0;
    for (int i = 0; i < 8; i++) {
        packed |= static_cast<uint8_t>((bits[i] & 1) << i);
    }
    *out_packed = packed;
    return true;
}

IFAY_EXPORT bool ifay_unpack_u8_to_bits4x2(uint8_t packed, uint8_t* out_bits) {
    if (out_bits == nullptr) {
        return false;
    }

    for (int i = 0; i < 8; i++) {
        out_bits[i] = static_cast<uint8_t>((packed >> i) & 1);
    }
    return true;
}

// ============================================================================
// End Container Architecture Layer
// ============================================================================

// ============================================================================
// End Section 3.2
// ============================================================================

// Define IfayMatrix as a vector of a torch::Tensor
using IfayMatrix = std::vector<torch::Tensor>;

// A vector to hold all Ifay matrices
std::vector<IfayMatrix> ifayMatrices;

// defining the 16 matrices of odu as per https://www.sciencedirect.com/science/article/pii/S2468227623001850
IfayMatrix alpha = {
    torch::tensor(
        {{0,0},{0,0},{0,0},{0,0}}
    )
}; // 1 

IfayMatrix beta = {
    torch::tensor(
        {{1,1},{1,1},{1,1},{1,1}}
    )
}; // 2 
IfayMatrix gamma = {
    torch::tensor(
        {{1,1},{0,0},{0,0},{1,1}}
    )

}; // 3 

IfayMatrix delta = {
    torch::tensor(
        {{0,0},{1,1},{1,1},{0,0}}
    )
}; // 4
IfayMatrix epsilon = {
    torch::tensor(
        {{0,0},{0,0},{1,1},{1,1}}
    )
}; // 5 

IfayMatrix eta = {
    torch::tensor(
        {{1,1},{1,1},{0,0},{0,0}}
    )
}; // 6
IfayMatrix theta = {
    torch::tensor(
        {{0,0},{1,1},{1,1},{1,1}}
    )
}; // 7

IfayMatrix lambada = {
    torch::tensor(
        {{1,1},{1,1},{1,1},{0,0}}
    )
}; // 8
IfayMatrix mu = {
    torch::tensor(
        {{0,0},{0,0},{0,0},{1,1}}
    )
}; // 9

IfayMatrix rho = {
    torch::tensor(
        {{1,1},{1,1},{0,0},{1,1}}
    )
}; // 10
IfayMatrix sigma = {
    torch::tensor(
        {{1,1},{0,0},{1,1},{1,1}}
    )
}; // 11

IfayMatrix tau = {
    torch::tensor(
        {{1,1},{0,0},{0,0},{0,0}}
    )
}; // 12

IfayMatrix phi = {
    torch::tensor(
        {{0,0},{1,1},{0,0},{0,0}}
    )
}; // 13

IfayMatrix chi = {
    torch::tensor(
        {{0,0},{0,0},{1,1},{0,0}}
    )
}; // 14

IfayMatrix psi = {
    torch::tensor(
        {{0,0},{1,1},{0,0},{1,1}}
    )
}; // 15

IfayMatrix omega = {
    torch::tensor({{1,1},{0,0},{1,1},{0,0}})
}; // 16

torch::Tensor compute_group_add(const torch::Tensor& a, const torch::Tensor& b){
// a function to compute the group addition using bitwise xor
     
    return torch::bitwise_xor(a, b);
}



/* a function to map the ifaMatrices into a 8 bit vector
   Delegates to canonical pack_to_uint8 function */
uint8_t flatten_pack_bit(const IfayMatrix& im) {
    return pack_to_uint8(im[0]);
}

// function to hash tensors into a unique uint8_t value
// Delegates to canonical pack_to_uint8 function
uint8_t hash_tensor(torch::Tensor& im) {
    return pack_to_uint8(im);
}





/* to build an index of the elements the ifaymatrix 
would be passed to the hash_tensor and then build a mapping*/

torch::Tensor get_ifay_by_index(uint8_t index){
    // a function to get the ifay matrix by its index

    // iterate through the ifay matrices
    for(const auto& im : ifayMatrices){
        // compute the hash value of the current ifay matrix
        torch::Tensor im_tensor = im[0]; // assuming each IfayMatrix has one tensor
     
        uint8_t im_index = hash_tensor(im_tensor);

        // check if the computed index matches the requested index
        if(im_index == index){
            return im_tensor; // return the matching ifay matrix tensor
            

        }

    
    }
    // if no match is found, return an empty tensor
    return torch::empty({0});

  
}

/* building Cayley table: 16×16
in caylay table the proprties it contains must have:
closure: Every entry in the table must be an element of the group.
Associativity: The operation must be associative, but this property is not
 directly visible in the table. It is a requirement for the structure to be a group.
Identity Element: Each row and each column must contain the identity element exactly once.
Inverses: Each row and each column must contain each
 element of the group exactly once (this implies that each element has an inverse).Associativity: The operation must be associative, but this property is not directly visible in the table. It is a requirement for the structure to be a group.
Identity Element: Each row and each column must contain the identity element exactly once.
Inverses: Each row and each column must contain each element of the group exactly once (this implies that each element has an inverse).*/

// to build the caylay table we use a structfor gropuing different matrix properties in the table

// ============================================================================
// Unified Layer Structure (templated for 16-element or 256-element groups)
// ============================================================================
template<size_t N>
struct Layer {
    std::array<uint8_t, N> perm;      // permutation of N elements
    std::array<uint8_t, N> inv_perm;  // inverse permutation
    uint8_t bias = 0;                  // bias value
    uint8_t shift_k = 0;               // shift operator (for shift expansion)
    
    // Initialize as identity permutation
    void init_identity() {
        std::iota(perm.begin(), perm.end(), 0);
        std::iota(inv_perm.begin(), inv_perm.end(), 0);
    }
    
    // Apply rotation-based permutation
    void apply_rotation(int rotation) {
        init_identity();
        rotation = rotation % static_cast<int>(N);
        std::rotate(perm.begin(), perm.begin() + rotation, perm.end());
        // Rebuild inverse
        for (size_t i = 0; i < N; i++) {
            inv_perm[perm[i]] = static_cast<uint8_t>(i);
        }
    }
};

// Type aliases for common layer sizes
using Layer16 = Layer<16>;   // For 16-element Odu group
using Layer256 = Layer<256>; // For full F₂⁸ state space

// ============================================================================
// Unified Cayley Table with Shift Expansion (Section 3.2)
// Supports both 16-element Odu group and full 256-element F₂⁸
// ============================================================================
struct CaylayTable {
    // Configuration
    static constexpr size_t BASE_STATES = 256;   // |F₂⁸|
    static constexpr size_t SHIFT_VARIANTS = 8;  // k ∈ {0,...,7}
    static constexpr size_t TOTAL_PAIRS = 2048;  // 256 × 8
    static constexpr size_t NUM_LAYERS = 128;    // 8 shifts × 16 depths
    
    // Element storage (supports both 16 and 256 element groups)
    std::vector<uint8_t> elements;
    
    // Base Cayley table (dynamic size for 16×16 or 256×256)
    std::vector<std::vector<uint8_t>> table;
    
    // Layers for 16-element operations (Odu group)
    std::vector<Layer16> layers16;
    
    // Layers for 256-element operations (full F₂⁸ with shift expansion)
    std::array<Layer256, NUM_LAYERS> layers256;
    
    // Shift composition table: Sₖ₁ ∘ Sₖ₂ = Sₖ₁₊ₖ₂ mod 8
    std::array<std::array<uint8_t, SHIFT_VARIANTS>, SHIFT_VARIANTS> shift_composition;
    
    // Orbit sizes for shift-invariant detection
    std::array<uint8_t, BASE_STATES> orbit_sizes;
    
    // Track initialization state
    bool shift_initialized = false;
    
    // Get orbit size of a state under circular shifts
    static uint8_t compute_orbit_size(uint8_t state) {
        for (uint8_t k = 1; k <= 8; k++) {
            if (circular_shift_left(state, k) == state) {
                return k;
            }
        }
        return 8;
    }
    
    // Initialize 16-element layers (original behavior)
    void initialize_layers_16() {
        layers16.resize(16);
        for (int d = 0; d < 16; d++) {
            layers16[d].apply_rotation(d);
            layers16[d].bias = static_cast<uint8_t>(d);
        }
    }
    
    // Initialize shift expansion for full F₂⁸
    void initialize_shift_expansion() {
        if (shift_initialized) return;
        
        // Build shift composition table
        for (int k1 = 0; k1 < 8; k1++) {
            for (int k2 = 0; k2 < 8; k2++) {
                shift_composition[k1][k2] = (k1 + k2) % 8;
            }
        }
        
        // Compute orbit sizes
        for (int s = 0; s < 256; s++) {
            orbit_sizes[s] = compute_orbit_size(static_cast<uint8_t>(s));
        }
        
        // Initialize 128 layers (8 shifts × 16 depths)
        for (int layer_idx = 0; layer_idx < NUM_LAYERS; layer_idx++) {
            int shift_idx = layer_idx / 16;  // 0-7
            int depth_idx = layer_idx % 16;  // 0-15
            
            layers256[layer_idx].apply_rotation(depth_idx + shift_idx);
            layers256[layer_idx].shift_k = static_cast<uint8_t>(shift_idx);
            layers256[layer_idx].bias = static_cast<uint8_t>(depth_idx * 16);
        }
        
        shift_initialized = true;
    }
    
    // Perform layered group operation (16-element version)
    uint8_t layer_operation_16(uint8_t x, uint8_t y, int depth) const {
        // Find indices
        int idx_x = -1, idx_y = -1;
        for (size_t i = 0; i < elements.size() && i < 16; i++) {
            if (elements[i] == x) idx_x = static_cast<int>(i);
            if (elements[i] == y) idx_y = static_cast<int>(i);
        }
        if (idx_x == -1 || idx_y == -1) return 0;
        
        int layer_idx = depth % 16;
        const Layer16& layer = layers16[layer_idx];
        
        // Apply permutation
        int a_idx = layer.perm[idx_x];
        int b_idx = layer.perm[idx_y];
        
        // Apply bias via table lookup
        int a_prime_idx = -1, b_prime_idx = -1;
        for (size_t i = 0; i < elements.size() && i < 16; i++) {
            if (table[a_idx][layer_idx] == elements[i]) a_prime_idx = static_cast<int>(i);
            if (table[b_idx][layer_idx] == elements[i]) b_prime_idx = static_cast<int>(i);
        }
        if (a_prime_idx == -1 || b_prime_idx == -1) return elements[0];
        
        // Group operation
        uint8_t r = table[a_prime_idx][b_prime_idx];
        
        // Undo bias
        int r_idx = -1;
        for (size_t i = 0; i < elements.size() && i < 16; i++) {
            if (elements[i] == r) r_idx = static_cast<int>(i);
        }
        if (r_idx == -1) return elements[0];
        
        int r_prime_idx = -1;
        for (size_t i = 0; i < elements.size() && i < 16; i++) {
            if (table[r_idx][layer_idx] == elements[i]) r_prime_idx = static_cast<int>(i);
        }
        if (r_prime_idx == -1) return elements[0];
        
        // Undo permutation
        return elements[layer.inv_perm[r_prime_idx]];
    }
    
    // Perform shift-expanded group operation (state-operator pairs)
    StateOperatorPair shift_group_operation(
        const StateOperatorPair& x,
        const StateOperatorPair& y,
        int depth
    ) const {
        // Apply shifts
        uint8_t x_shifted = x.apply_shift();
        uint8_t y_shifted = y.apply_shift();
        
        // Select layer
        int layer_idx = ((x.shift_k + y.shift_k) % 8) * 16 + (depth % 16);
        const Layer256& layer = layers256[layer_idx];
        
        // Apply permutation and bias
        uint8_t x_perm = layer.perm[x_shifted];
        uint8_t y_perm = layer.perm[y_shifted];
        uint8_t x_biased = x_perm ^ layer.bias;
        uint8_t y_biased = y_perm ^ layer.bias;
        
        // XOR group operation
        uint8_t result = x_biased ^ y_biased;
        
        // Undo bias and permutation
        uint8_t result_unbiased = result ^ layer.bias;
        uint8_t result_unperm = layer.inv_perm[result_unbiased];
        
        // Compose shifts
        uint8_t result_shift = shift_composition[x.shift_k][y.shift_k];
        
        return StateOperatorPair(result_unperm, result_shift);
    }
    
    // Get shifted result as state only
    uint8_t shift_group_operation_state(
        const StateOperatorPair& x,
        const StateOperatorPair& y,
        int depth
    ) const {
        return shift_group_operation(x, y, depth).apply_shift();
    }
};

// Global Cayley table instance (lazy initialization)
inline CaylayTable& get_cayley_table() {
    static CaylayTable table;
    return table;
}

inline std::vector<Container> initialize_container_layer_from_extended_states(
    uint8_t shift_k,
    int depth,
    uint8_t default_local_op,
    uint8_t default_param,
    TimeStep timestamp
) {
    CaylayTable& table = get_cayley_table();
    table.initialize_shift_expansion();

    std::vector<Container> containers;
    containers.reserve(256);

    for (int state = 0; state < 256; state++) {
        StateOperatorPair pair(static_cast<uint8_t>(state), shift_k & 7);
        StateOperatorPair identity(0, shift_k & 7);
        uint8_t transformed = depth == 0 ? pair.apply_shift() : table.shift_group_operation_state(pair, identity, depth);

        containers.push_back(project_container_from_cayley_state(
            transformed,
            default_local_op,
            default_param,
            timestamp
        ));
    }

    return containers;
}

inline std::vector<Container> initialize_container_layer_from_extended_states_with_problem_profile(
    const std::string& problem_hint,
    uint8_t shift_k,
    int depth,
    uint8_t base_param,
    TimeStep timestamp
) {
    auto containers = initialize_container_layer_from_extended_states(
        shift_k,
        depth,
        static_cast<uint8_t>(ifay_ops::LocalOperatorType::XOR),
        base_param,
        timestamp
    );

    auto plan = build_operation_plan_for_problem(problem_hint, base_param);
    set_operation_plan_for_all(containers, plan);
    return containers;
}

// Legacy wrapper functions for backward compatibility
// These delegate to canonical implementations

// Convert uint8_t back to 4x2 tensor (delegates to unpack_to_tensor)
inline torch::Tensor unpack_uint8_to_tensor(uint8_t packed_value) {
    return unpack_to_tensor(packed_value);
}

// Convert 4x2 tensor to uint8_t (delegates to pack_to_uint8)
inline uint8_t pack_tensor_to_uint8(const torch::Tensor& tensor) {
    return pack_to_uint8(tensor);
}

// Layered group operation (delegates to CaylayTable::layer_operation_16)
uint8_t layer_group_operation(const CaylayTable& cayley_table, uint8_t x, uint8_t y, int depth) {
    return cayley_table.layer_operation_16(x, y, depth);
}

// Initialize 16-element layers (delegates to CaylayTable::initialize_layers_16)
void initialize_layers(CaylayTable& cayley_table) {
    cayley_table.initialize_layers_16();
}



// Build Cayley table for 16-element Odu group or with shift expansion
// Parameters:
//   ifayMatrices: the 16 Odu matrices
//   depth: layer depth (0 = base table)
//   shift_k: shift operator index (0-7) for shift expansion
torch::Tensor build_cayley_table(const std::vector<IfayMatrix>& ifayMatrices, int depth = 0, uint8_t shift_k = 0) {
    CaylayTable& cayleyTable = get_cayley_table();
    
    // Initialize table size
    size_t n = ifayMatrices.size();
    cayleyTable.table.resize(n, std::vector<uint8_t>(n));
    cayleyTable.elements.clear();
    
    // Store elements
    for (size_t i = 0; i < n; i++) {
        cayleyTable.elements.push_back(flatten_pack_bit(ifayMatrices[i]));
    }
    
    // Build base Cayley table
    for (size_t i = 0; i < n; i++) {
        for (size_t j = 0; j < n; j++) {
            torch::Tensor result = compute_group_add(ifayMatrices[i][0], ifayMatrices[j][0]);
            cayleyTable.table[i][j] = pack_to_uint8(result);
        }
    }
    
    // Initialize layers
    cayleyTable.initialize_layers_16();
    
    // Apply shift expansion if requested
    if (shift_k > 0) {
        cayleyTable.initialize_shift_expansion();
    }
    
    // Build result table
    std::vector<int> flat_table;
    flat_table.reserve(n * n);
    
    if (depth > 0 || shift_k > 0) {
        // Use layered/shifted operations
        for (size_t i = 0; i < n; i++) {
            for (size_t j = 0; j < n; j++) {
                uint8_t x = cayleyTable.elements[i];
                uint8_t y = cayleyTable.elements[j];
                
                if (shift_k > 0) {
                    // Use shift-expanded operation
                    StateOperatorPair px(x, shift_k);
                    StateOperatorPair py(y, shift_k);
                    flat_table.push_back(cayleyTable.shift_group_operation_state(px, py, depth));
                } else {
                    // Use 16-element layer operation
                    flat_table.push_back(cayleyTable.layer_operation_16(x, y, depth));
                }
            }
        }
    } else {
        // Base table
        for (const auto& row : cayleyTable.table) {
            for (const auto& val : row) {
                flat_table.push_back(static_cast<int>(val));
            }
        }
    }
    
    return torch::tensor(flat_table).reshape({static_cast<int>(n), static_cast<int>(n)});
}

// Build extended 256×256 Cayley table for full F₂⁸ with shift variant
torch::Tensor build_extended_cayley_table(uint8_t shift_k = 0, int depth = 0) {
    CaylayTable& table = get_cayley_table();
    table.initialize_shift_expansion();
    
    std::vector<int> flat_table;
    flat_table.reserve(256 * 256);
    
    for (int i = 0; i < 256; i++) {
        for (int j = 0; j < 256; j++) {
            if (depth == 0 && shift_k == 0) {
                flat_table.push_back(i ^ j);
            } else {
                StateOperatorPair x(static_cast<uint8_t>(i), shift_k);
                StateOperatorPair y(static_cast<uint8_t>(j), shift_k);
                flat_table.push_back(table.shift_group_operation_state(x, y, depth));
            }
        }
    }
    
    return torch::tensor(flat_table).reshape({256, 256});
}

// Build full 2048×2048 Cayley table for state-operator pairs
torch::Tensor build_full_shift_cayley_table(int depth = 0) {
    CaylayTable& table = get_cayley_table();
    table.initialize_shift_expansion();
    
    std::vector<int> flat_table;
    flat_table.reserve(2048 * 2048);
    
    for (uint16_t i = 0; i < 2048; i++) {
        StateOperatorPair x = StateOperatorPair::from_universe_index(i);
        for (uint16_t j = 0; j < 2048; j++) {
            StateOperatorPair y = StateOperatorPair::from_universe_index(j);
            StateOperatorPair result = table.shift_group_operation(x, y, depth);
            flat_table.push_back(static_cast<int>(result.to_universe_index()));
        }
    }
    
    return torch::tensor(flat_table).reshape({2048, 2048});
}

IFAY_EXPORT size_t ifay_generate_cayley_table_buffer(
    uint8_t mode,
    int32_t depth,
    uint8_t shift_k,
    int32_t* out_values,
    size_t max_values,
    size_t* out_rows,
    size_t* out_cols
) {
    if (out_values == nullptr || out_rows == nullptr || out_cols == nullptr) {
        return 0;
    }

    CaylayTable& table = get_cayley_table();
    table.initialize_shift_expansion();

    if (mode == 0) {
        *out_rows = 256;
        *out_cols = 256;
        size_t required = (*out_rows) * (*out_cols);
        if (max_values < required) {
            return 0;
        }

        size_t idx = 0;
        for (int i = 0; i < 256; i++) {
            for (int j = 0; j < 256; j++) {
                if (depth == 0 && (shift_k & 7) == 0) {
                    out_values[idx++] = i ^ j;
                } else {
                    StateOperatorPair x(static_cast<uint8_t>(i), static_cast<uint8_t>(shift_k & 7));
                    StateOperatorPair y(static_cast<uint8_t>(j), static_cast<uint8_t>(shift_k & 7));
                    out_values[idx++] = table.shift_group_operation_state(x, y, static_cast<int>(depth));
                }
            }
        }
        return required;
    }

    if (mode == 1) {
        *out_rows = 2048;
        *out_cols = 2048;
        size_t required = (*out_rows) * (*out_cols);
        if (max_values < required) {
            return 0;
        }

        size_t idx = 0;
        for (uint16_t i = 0; i < 2048; i++) {
            StateOperatorPair x = StateOperatorPair::from_universe_index(i);
            for (uint16_t j = 0; j < 2048; j++) {
                StateOperatorPair y = StateOperatorPair::from_universe_index(j);
                StateOperatorPair result = table.shift_group_operation(x, y, static_cast<int>(depth));
                out_values[idx++] = static_cast<int32_t>(result.to_universe_index());
            }
        }
        return required;
    }

    *out_rows = 0;
    *out_cols = 0;
    return 0;
}

