#define IFAY_UNIT_TEST
#include "ifay.cpp"

#include <chrono>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <string>
#include <vector>

namespace {

struct CaseResult {
    std::string name;
    bool passed = false;
    long long ms = 0;
    int delta_failures = 0;
};

double g_runtime_max_ratio = 0.0;
int g_runtime_max_ratio_code = -1;

struct TestRunner {
    int failures = 0;

    void expect_true(bool cond, const std::string& msg) {
        if (!cond) {
            std::cerr << "FAIL: " << msg << "\n";
            failures++;
        }
    }

    template <typename T, typename U>
    void expect_eq(const T& lhs, const U& rhs, const std::string& msg) {
        if (!(lhs == rhs)) {
            std::cerr << "FAIL: " << msg << " (lhs=" << lhs << ", rhs=" << rhs << ")\n";
            failures++;
        }
    }
};

void seed_ifay_matrices() {
    ifayMatrices.clear();
    ifayMatrices.push_back(alpha);
    ifayMatrices.push_back(beta);
    ifayMatrices.push_back(gamma);
    ifayMatrices.push_back(delta);
    ifayMatrices.push_back(epsilon);
    ifayMatrices.push_back(eta);
    ifayMatrices.push_back(theta);
    ifayMatrices.push_back(lambada);
    ifayMatrices.push_back(mu);
    ifayMatrices.push_back(rho);
    ifayMatrices.push_back(sigma);
    ifayMatrices.push_back(tau);
    ifayMatrices.push_back(phi);
    ifayMatrices.push_back(chi);
    ifayMatrices.push_back(psi);
    ifayMatrices.push_back(omega);
}

void test_projection_bijection(TestRunner& t) {
    for (int state = 0; state < 256; ++state) {
        uint8_t bits[8] = {0, 0, 0, 0, 0, 0, 0, 0};
        encode_state_to_bits(static_cast<uint8_t>(state), bits);
        uint8_t roundtrip = decode_bits_to_state(bits);
        t.expect_eq(static_cast<int>(roundtrip), state, "encode/decode bijection over F2^8");

        auto c = project_container_from_cayley_state(static_cast<uint8_t>(state));
        t.expect_eq(static_cast<int>(project_cayley_state_from_container(c)), state,
                    "container projection should preserve state");
    }
}

void test_transport_shift_invertibility(TestRunner& t) {
    for (int state = 0; state < 256; ++state) {
        for (int k = 0; k < 8; ++k) {
            uint8_t s = static_cast<uint8_t>(state);
            uint8_t shifted = circular_shift_left(s, static_cast<uint8_t>(k));
            uint8_t restored = circular_shift_right(shifted, static_cast<uint8_t>(k));
            t.expect_eq(static_cast<int>(restored), state, "shift transport should be invertible");
        }
    }
}

void test_persistence_mapping_invertibility(TestRunner& t) {
    for (int state = 0; state < 256; ++state) {
        for (int prev_k = 0; prev_k < 8; ++prev_k) {
            for (int curr_k = 0; curr_k < 8; ++curr_k) {
                uint8_t s = static_cast<uint8_t>(state);
                uint8_t fwd = persistence_map_forward(s, static_cast<uint8_t>(prev_k), static_cast<uint8_t>(curr_k));
                uint8_t inv = persistence_map_inverse(fwd, static_cast<uint8_t>(prev_k), static_cast<uint8_t>(curr_k));
                t.expect_eq(static_cast<int>(inv), state, "persistence mapping should be invertible");
            }
        }
    }
}

void test_operator_defined_and_closed(TestRunner& t) {
    const auto& names = ifay_ops::get_operation_name_table();
    for (int code = 0; code < 256; ++code) {
        t.expect_true(std::string(names[code]) != "RESERVED", "all 256 opcodes must be defined");

        for (int s = 0; s < 16; ++s) {
            uint8_t state = static_cast<uint8_t>((code * 17 + s * 13) & 0xFF);
            uint8_t param = static_cast<uint8_t>((code * 29 + s * 11) & 0xFF);
            volatile uint8_t out = ifay_ops::apply_local_operation_code(static_cast<ifay_ops::OperatorCode>(code), state, param);
            (void)out;
        }
    }
}

void test_operator_runtime_scaling_is_bounded(TestRunner& t) {
    using clock = std::chrono::high_resolution_clock;
    constexpr int loops_small = 20000;
    constexpr int loops_large = 80000;
    constexpr int repeats = 5;

    double max_ratio = 0.0;
    int max_ratio_code = -1;

    for (int code = 0; code < 256; ++code) {
        uint8_t state = static_cast<uint8_t>((code * 37) & 0xFF);
        uint8_t param = static_cast<uint8_t>((code * 73) & 0xFF);

        auto run_loops = [&](int loops) {
            volatile uint8_t sink = state;

            for (int i = 0; i < 2048; ++i) {
                sink = ifay_ops::apply_local_operation_code(
                    static_cast<ifay_ops::OperatorCode>(code),
                    static_cast<uint8_t>(sink ^ static_cast<uint8_t>(i)),
                    static_cast<uint8_t>(param + static_cast<uint8_t>(i))
                );
            }

            auto start = clock::now();
            for (int i = 0; i < loops; ++i) {
                sink = ifay_ops::apply_local_operation_code(
                    static_cast<ifay_ops::OperatorCode>(code),
                    static_cast<uint8_t>(sink ^ static_cast<uint8_t>(i)),
                    static_cast<uint8_t>(param + static_cast<uint8_t>(i))
                );
            }
            auto end = clock::now();
            (void)sink;
            return std::chrono::duration_cast<std::chrono::nanoseconds>(end - start).count();
        };

        std::array<long long, repeats> small_times{};
        std::array<long long, repeats> large_times{};
        for (int r = 0; r < repeats; ++r) {
            small_times[r] = run_loops(loops_small);
            large_times[r] = run_loops(loops_large);
        }

        std::sort(small_times.begin(), small_times.end());
        std::sort(large_times.begin(), large_times.end());

        long long t_small = small_times[repeats / 2];
        long long t_large = large_times[repeats / 2];

        t.expect_true(t_small > 0 && t_large > 0, "runtime measurement must be positive");

        double ratio = static_cast<double>(t_large) / static_cast<double>(t_small);
        if (ratio > max_ratio) {
            max_ratio = ratio;
            max_ratio_code = code;
        }
        t.expect_true(ratio < 12.0,
                      "operator runtime scaling should remain bounded (empirical O(1) per op)");
    }

    g_runtime_max_ratio = max_ratio;
    g_runtime_max_ratio_code = max_ratio_code;

    std::cout << "[runtime] max ratio large/small = " << max_ratio
              << " at opcode " << max_ratio_code << "\n";
}

void test_temporal_kernel_determinism_and_persistence(TestRunner& t) {
    auto shift_rule = [](TimeStep ts, size_t idx, const Container& c) -> uint8_t {
        return static_cast<uint8_t>((ts + static_cast<TimeStep>(idx) + c.canonical_seed) & 7);
    };

    std::vector<Container> a = initialize_container_layer_from_cayley_universe(0, static_cast<uint8_t>(ifay_ops::LocalOperatorType::XOR), 3, 0);
    std::vector<Container> b = initialize_container_layer_from_cayley_universe(0, static_cast<uint8_t>(ifay_ops::LocalOperatorType::XOR), 3, 0);

    TemporalKernel ka;
    ka.shift_fn = shift_rule;
    TemporalKernel kb;
    kb.shift_fn = shift_rule;

    for (int step = 0; step < 12; ++step) {
        execute_container_timestep_with_kernel(a, ka, GlobalOperatorKind::RELATIONAL_MAP, 0, true);
        execute_container_timestep_with_kernel(b, kb, GlobalOperatorKind::RELATIONAL_MAP, 0, true);
    }

    t.expect_eq(a.size(), b.size(), "deterministic runs should keep same container count");

    for (size_t i = 0; i < a.size(); ++i) {
        t.expect_eq(static_cast<int>(project_cayley_state_from_container(a[i])),
                    static_cast<int>(project_cayley_state_from_container(b[i])),
                    "deterministic kernel should produce identical final states");
        t.expect_true(a[i].history.size() >= 1 + 12 * 3,
                      "history must persist all INIT+TEMPORAL+LOCAL+GLOBAL snapshots");
    }
}

void test_multi_view_consistency(TestRunner& t) {
    std::vector<Container> containers = initialize_container_layer_from_cayley_universe(0, static_cast<uint8_t>(ifay_ops::LocalOperatorType::ADD), 1, 0);

    TemporalKernel kernel;
    kernel.shift_fn = [](TimeStep ts, size_t idx, const Container&) {
        return static_cast<uint8_t>((ts + idx) & 7);
    };

    for (int step = 0; step < 6; ++step) {
        execute_container_timestep_with_kernel(containers, kernel, GlobalOperatorKind::PERSISTENCE, static_cast<uint8_t>(step & 7), true);
    }

    for (size_t i = 0; i < containers.size(); ++i) {
        const auto& c = containers[i];
        uint8_t v_t2 = view_state_at_or_before(c, 2);
        auto bits_t2 = view_bits_at_or_before(c, 2);
        uint8_t bits_reconstructed = 0;
        for (int b = 0; b < 8; ++b) {
            bits_reconstructed |= (static_cast<uint8_t>(bits_t2[b] & 1) << b);
        }
        t.expect_eq(static_cast<int>(bits_reconstructed), static_cast<int>(v_t2), "bit view must match state view");

        torch::Tensor tensor_t2 = view_tensor_at_or_before(c, 2);
        uint8_t tensor_repacked = pack_to_uint8(tensor_t2);
        t.expect_eq(static_cast<int>(tensor_repacked), static_cast<int>(v_t2), "tensor view must match state view");

        StateOperatorPair pair_t2 = view_pair_at_or_before(c, 2);
        t.expect_eq(static_cast<int>(pair_t2.state), static_cast<int>(v_t2), "pair view state must match state view");

        uint8_t shifted = view_shifted_state_at_or_before(c, 2, 3);
        uint8_t restored = circular_shift_right(shifted, 3);
        t.expect_eq(static_cast<int>(restored), static_cast<int>(v_t2), "shifted view should be invertible");
    }
}

void test_extended_transport_closure(TestRunner& t) {
    auto containers = initialize_container_layer_from_extended_states(3, 5, static_cast<uint8_t>(ifay_ops::LocalOperatorType::XOR), 9, 0);
    t.expect_eq(static_cast<int>(containers.size()), 256, "extended transport must create 256 states");

    for (const auto& c : containers) {
        volatile uint8_t state = project_cayley_state_from_container(c);
        (void)state;
    }
}

void test_layer_rules_and_contracts(TestRunner& t) {
    for (int code = 0; code < 256; ++code) {
        auto contract = ifay_ops::validate_operation_contract(static_cast<ifay_ops::OperatorCode>(code), 73, 19);
        t.expect_true(contract.closure, "contract closure must hold for all opcodes");
        t.expect_true(contract.determinism, "contract determinism must hold for all opcodes");
        t.expect_true(contract.bounded_state, "contract bounded-state must hold for all opcodes");
    }

    {
        Container c = project_container_from_cayley_state(31, static_cast<uint8_t>(ifay_ops::LocalOperatorType::SIN), 7, 0);
        enforce_container_operation_policy(c, ExecutionLayerRule::KERNEL_EVOLUTION);
        t.expect_true(!c.op.active, "kernel evolution should reject non-invertible ops");
    }

    {
        Container c = project_container_from_cayley_state(31, static_cast<uint8_t>(ifay_ops::LocalOperatorType::XOR), 7, 0);
        enforce_container_operation_policy(c, ExecutionLayerRule::KERNEL_EVOLUTION);
        t.expect_true(c.op.active, "kernel evolution should allow invertible ops");
    }

    {
        Container c = project_container_from_cayley_state(31, static_cast<uint8_t>(ifay_ops::LocalOperatorType::XOR), 3, 0);
        enforce_container_operation_policy(c, ExecutionLayerRule::PERSISTENCE);
        t.expect_true(!c.op.active, "persistence layer should reject non-shift ops");
    }

    {
        Container c = project_container_from_cayley_state(31, static_cast<uint8_t>(ifay_ops::LocalOperatorType::ROTATE_LEFT), 3, 0);
        enforce_container_operation_policy(c, ExecutionLayerRule::PERSISTENCE);
        t.expect_true(c.op.active, "persistence layer should allow shift-based ops");
    }
}

} // namespace

int main() {
    TestRunner t;
    seed_ifay_matrices();

    std::vector<CaseResult> results;
    results.reserve(8);

    auto run_case = [&](const char* name, auto&& fn) {
        int before = t.failures;
        auto start = std::chrono::high_resolution_clock::now();
        fn(t);
        auto end = std::chrono::high_resolution_clock::now();
        auto ms = std::chrono::duration_cast<std::chrono::milliseconds>(end - start).count();
        int delta = t.failures - before;
        bool passed = (delta == 0);

        results.push_back(CaseResult{std::string(name), passed, ms, delta});
        if (passed) {
            std::cout << "[PASS] " << name << " (" << ms << " ms)\n";
        } else {
            std::cout << "[FAIL] " << name << " (" << ms << " ms, +"
                      << delta << " failure(s))\n";
        }
    };

    std::cout << "=== IFAY property test run ===\n";
    run_case("projection_bijection", test_projection_bijection);
    run_case("transport_shift_invertibility", test_transport_shift_invertibility);
    run_case("persistence_mapping_invertibility", test_persistence_mapping_invertibility);
    run_case("operator_defined_and_closed", test_operator_defined_and_closed);
    run_case("operator_runtime_scaling_bounded", test_operator_runtime_scaling_is_bounded);
    run_case("temporal_kernel_determinism_persistence", test_temporal_kernel_determinism_and_persistence);
    run_case("multi_view_consistency", test_multi_view_consistency);
    run_case("extended_transport_closure", test_extended_transport_closure);
    run_case("layer_rules_and_contracts", test_layer_rules_and_contracts);

    std::filesystem::create_directories("outputs");
    const std::string csv_path = "outputs/test_ifay_metrics.csv";
    {
        std::ofstream csv(csv_path, std::ios::trunc);
        if (csv.is_open()) {
            csv << "case,passed,ms,delta_failures\n";
            for (const auto& row : results) {
                csv << row.name << ","
                    << (row.passed ? "1" : "0") << ","
                    << row.ms << ","
                    << row.delta_failures << "\n";
            }
            csv << "runtime_max_ratio,1,0,0\n";
            csv << "runtime_max_ratio_value," << g_runtime_max_ratio << ",runtime_max_ratio_opcode," << g_runtime_max_ratio_code << "\n";
            csv << "total_failures," << t.failures << ",total_cases," << results.size() << ",0\n";
        }
    }
    std::cout << "[metrics] wrote " << csv_path << "\n";

    if (t.failures == 0) {
        std::cout << "All tests passed." << std::endl;
        return 0;
    }

    std::cerr << t.failures << " test assertion(s) failed." << std::endl;
    return 1;
}
