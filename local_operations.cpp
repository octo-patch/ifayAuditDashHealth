#include "local_operations.hpp"

#include <algorithm>
#include <cmath>
#include <cstring>

namespace ifay_ops {

namespace {

inline uint8_t rotl8(uint8_t x, uint8_t k) {
    k &= 7;
    return static_cast<uint8_t>((x << k) | (x >> (8 - k)));
}

inline uint8_t rotr8(uint8_t x, uint8_t k) {
    k &= 7;
    return static_cast<uint8_t>((x >> k) | (x << (8 - k)));
}

inline int popcount8(uint8_t x) {
#ifdef _MSC_VER
    return __popcnt(x);
#else
    return __builtin_popcount(x);
#endif
}

inline float to_unit(uint8_t x) {
    return static_cast<float>(x) / 255.0f;
}

inline uint8_t from_unit(float x) {
    x = std::clamp(x, 0.0f, 1.0f);
    return static_cast<uint8_t>(std::round(x * 255.0f));
}

inline uint8_t from_signed_unit(float x) {
    x = std::clamp(x, -1.0f, 1.0f);
    return static_cast<uint8_t>(std::round((x * 0.5f + 0.5f) * 255.0f));
}

inline uint8_t safe_div(uint8_t a, uint8_t b) {
    return b == 0 ? a : static_cast<uint8_t>(a / b);
}

inline uint8_t safe_mod(uint8_t a, uint8_t b) {
    return b == 0 ? a : static_cast<uint8_t>(a % b);
}

inline uint8_t clamp_byte(int value) {
    return static_cast<uint8_t>(std::clamp(value, 0, 255));
}

} // namespace

uint8_t apply_local_operation_code(OperatorCode code, uint8_t state, uint8_t param) {
    const auto op = static_cast<LocalOperatorType>(code);

    switch (op) {
        case LocalOperatorType::NOOP:
            return state;

        case LocalOperatorType::XOR:
            return static_cast<uint8_t>(state ^ param);
        case LocalOperatorType::SHIFT_LEFT:
            return static_cast<uint8_t>(state << (param & 7));
        case LocalOperatorType::SHIFT_RIGHT:
            return static_cast<uint8_t>(state >> (param & 7));
        case LocalOperatorType::ROTATE_LEFT:
            return rotl8(state, param);
        case LocalOperatorType::ROTATE_RIGHT:
            return rotr8(state, param);
        case LocalOperatorType::BIT_NOT:
            return static_cast<uint8_t>(~state);
        case LocalOperatorType::BIT_AND_PARAM:
            return static_cast<uint8_t>(state & param);
        case LocalOperatorType::BIT_OR_PARAM:
            return static_cast<uint8_t>(state | param);
        case LocalOperatorType::BIT_SWAP_NIBBLE:
            return static_cast<uint8_t>((state >> 4) | (state << 4));
        case LocalOperatorType::BIT_REVERSE: {
            uint8_t r = state;
            r = static_cast<uint8_t>(((r & 0xAA) >> 1) | ((r & 0x55) << 1));
            r = static_cast<uint8_t>(((r & 0xCC) >> 2) | ((r & 0x33) << 2));
            r = static_cast<uint8_t>((r >> 4) | (r << 4));
            return r;
        }
        case LocalOperatorType::BIT_INTERLEAVE:
            return static_cast<uint8_t>(((state & 0x0F) << 1) | (param & 0x0F));
        case LocalOperatorType::BIT_DEINTERLEAVE:
            return static_cast<uint8_t>((state & 0x55) | ((state >> 1) & 0x55));
        case LocalOperatorType::BIT_GRAY_ENCODE:
            return static_cast<uint8_t>(state ^ (state >> 1));
        case LocalOperatorType::BIT_GRAY_DECODE: {
            uint8_t g = state;
            g ^= (g >> 4); g ^= (g >> 2); g ^= (g >> 1);
            return g;
        }
        case LocalOperatorType::BIT_PARITY:
            return static_cast<uint8_t>(popcount8(state) & 1 ? 0xFF : 0x00);

        case LocalOperatorType::ADD:
            return static_cast<uint8_t>(state + param);
        case LocalOperatorType::SUB:
            return static_cast<uint8_t>(state - param);
        case LocalOperatorType::MUL:
            return static_cast<uint8_t>(state * (param == 0 ? 1 : param));
        case LocalOperatorType::DIV_SAFE:
            return safe_div(state, param);
        case LocalOperatorType::MOD_SAFE:
            return safe_mod(state, param);
        case LocalOperatorType::NEGATE:
            return static_cast<uint8_t>(-static_cast<int8_t>(state));
        case LocalOperatorType::ABS_DIFF:
            return static_cast<uint8_t>(std::abs(static_cast<int>(state) - static_cast<int>(param)));
        case LocalOperatorType::SCALE:
            return clamp_byte(static_cast<int>(state) * (param == 0 ? 1 : param));
        case LocalOperatorType::MIN_PARAM:
            return std::min(state, param);
        case LocalOperatorType::MAX_PARAM:
            return std::max(state, param);
        case LocalOperatorType::AVG_PARAM:
            return static_cast<uint8_t>((static_cast<int>(state) + static_cast<int>(param)) / 2);
        case LocalOperatorType::WRAP_ADD:
            return static_cast<uint8_t>((state + param) & 0xFF);
        case LocalOperatorType::SAT_ADD:
            return clamp_byte(static_cast<int>(state) + static_cast<int>(param));
        case LocalOperatorType::SAT_SUB:
            return clamp_byte(static_cast<int>(state) - static_cast<int>(param));
        case LocalOperatorType::MUL_HIGH:
            return static_cast<uint8_t>((static_cast<uint16_t>(state) * static_cast<uint16_t>(param)) >> 8);
        case LocalOperatorType::LERP_PARAM: {
            int blend = (static_cast<int>(state) * (256 - param) + 128 * param) >> 8;
            return clamp_byte(blend);
        }

        case LocalOperatorType::SIN:
            return from_signed_unit(std::sin(6.28318530718f * to_unit(state) * std::max<int>(1, param & 7)));
        case LocalOperatorType::COS:
            return from_signed_unit(std::cos(6.28318530718f * to_unit(state) * std::max<int>(1, param & 7)));
        case LocalOperatorType::TAN:
            return from_signed_unit(std::tanh(std::tan(1.57079632679f * (to_unit(state) - 0.5f))));
        case LocalOperatorType::SINH:
            return from_signed_unit(std::tanh(std::sinh(2.0f * (to_unit(state) - 0.5f))));
        case LocalOperatorType::COSH:
            return from_unit(std::tanh(std::cosh(2.0f * (to_unit(state) - 0.5f))));
        case LocalOperatorType::TANH:
            return from_signed_unit(std::tanh(4.0f * (to_unit(state) - 0.5f)));
        case LocalOperatorType::ASIN:
            return from_signed_unit(std::asin(std::clamp(2.0f * to_unit(state) - 1.0f, -1.0f, 1.0f)) / 1.57079632679f);
        case LocalOperatorType::ACOS:
            return from_unit(std::acos(std::clamp(2.0f * to_unit(state) - 1.0f, -1.0f, 1.0f)) / 3.14159265359f);
        case LocalOperatorType::ATAN:
            return from_unit((std::atan(4.0f * (to_unit(state) - 0.5f)) + 1.57079632679f) / 3.14159265359f);
        case LocalOperatorType::ATAN2_PROXY:
            return from_unit((std::atan2(2.0f * to_unit(state) - 1.0f, 2.0f * to_unit(param) - 1.0f) + 3.14159265359f) / 6.28318530718f);
        case LocalOperatorType::SINCOS_BLEND: {
            float a = 6.28318530718f * to_unit(state);
            return from_signed_unit(0.5f * (std::sin(a) + std::cos(a)));
        }
        case LocalOperatorType::HYPOT_PROXY:
            return from_unit(std::min(1.0f, std::hypot(to_unit(state), to_unit(param))));
        case LocalOperatorType::ANGLE_WRAP:
            return static_cast<uint8_t>((state + param) & 0xFF);
        case LocalOperatorType::PHASE_SHIFT:
            return from_signed_unit(std::sin(6.28318530718f * to_unit(state) + 6.28318530718f * to_unit(param)));
        case LocalOperatorType::SEC_PROXY: {
            float c = std::cos(3.14159265359f * (to_unit(state) - 0.5f));
            return from_unit(std::min(1.0f, 1.0f / std::max(0.01f, std::abs(c))));
        }
        case LocalOperatorType::CSC_PROXY: {
            float s = std::sin(3.14159265359f * to_unit(state));
            return from_unit(std::min(1.0f, 1.0f / std::max(0.01f, std::abs(s))));
        }

        case LocalOperatorType::EXP:
            return from_unit((std::exp(to_unit(state)) - 1.0f) / (2.71828182846f - 1.0f));
        case LocalOperatorType::EXP2:
            return from_unit((std::exp2(to_unit(state)) - 1.0f));
        case LocalOperatorType::LOG_SAFE: {
            float v = std::max(1e-6f, to_unit(state));
            return from_unit((std::log(v) + 13.81551055796f) / 13.81551055796f);
        }
        case LocalOperatorType::LOG2_SAFE: {
            float v = std::max(1e-6f, to_unit(state));
            return from_unit((std::log2(v) + 19.93156856932f) / 19.93156856932f);
        }
        case LocalOperatorType::LOG10_SAFE: {
            float v = std::max(1e-6f, to_unit(state));
            return from_unit((std::log10(v) + 6.0f) / 6.0f);
        }
        case LocalOperatorType::POW_INT:
            return from_unit(std::pow(to_unit(state), static_cast<float>((param & 3) + 1)));
        case LocalOperatorType::SQRT_SAFE:
            return from_unit(std::sqrt(to_unit(state)));
        case LocalOperatorType::RSQRT_SAFE: {
            float v = std::max(1e-6f, to_unit(state));
            return from_unit(1.0f / std::sqrt(v) / 1000.0f);
        }
        case LocalOperatorType::EXPM1_SAFE:
            return from_unit(std::clamp(std::expm1(to_unit(state)) / (2.71828182846f - 1.0f), 0.0f, 1.0f));
        case LocalOperatorType::LOG1P_SAFE:
            return from_unit(std::log1p(to_unit(state)) / std::log(2.0f));
        case LocalOperatorType::CBRT_SAFE:
            return from_signed_unit(std::cbrt(2.0f * to_unit(state) - 1.0f));
        case LocalOperatorType::POW_FRAC:
            return from_unit(std::pow(to_unit(state), to_unit(param) + 0.25f));
        case LocalOperatorType::LDEXP_PROXY:
            return clamp_byte(static_cast<int>(state) << std::min<int>(3, param & 3));
        case LocalOperatorType::LOGISTIC_GROWTH:
            return from_unit(1.0f / (1.0f + std::exp(-6.0f * (to_unit(state) - 0.5f))));
        case LocalOperatorType::EXP_DECAY:
            return from_unit(std::exp(-4.0f * to_unit(state)));
        case LocalOperatorType::SIGMOID_FAST: {
            float x = 4.0f * (to_unit(state) - 0.5f);
            return from_unit(0.5f + 0.5f * x / (1.0f + std::abs(x)));
        }

        case LocalOperatorType::MATMUL_PROXY:
            return static_cast<uint8_t>(rotl8(state, 1) ^ rotr8(state, 1) ^ param);
        case LocalOperatorType::DOT_PROXY:
            return static_cast<uint8_t>((popcount8(state & param) * 31) & 0xFF);
        case LocalOperatorType::OUTER_PROXY:
            return static_cast<uint8_t>((state * popcount8(param)) & 0xFF);
        case LocalOperatorType::PROJECTION_PROXY:
            return static_cast<uint8_t>(state & rotl8(param, 1));
        case LocalOperatorType::BASIS_CHANGE_PROXY:
            return static_cast<uint8_t>(rotl8(state ^ param, param & 7));
        case LocalOperatorType::AFFINE_MAP_PROXY:
            return static_cast<uint8_t>((state * 17 + param * 13) & 0xFF);
        case LocalOperatorType::CROSS_PROXY:
            return static_cast<uint8_t>((rotl8(state, 2) * rotr8(param, 1) - rotr8(state, 2) * rotl8(param, 1)) & 0xFF);
        case LocalOperatorType::TRACE_PROXY:
            return static_cast<uint8_t>((state & 0xC3) + (param & 0x3C));
        case LocalOperatorType::DET_PROXY_2X2:
            return static_cast<uint8_t>((state * (param ^ 0xFF)) - ((state ^ 0xFF) * param));
        case LocalOperatorType::NORM_L1:
            return static_cast<uint8_t>(popcount8(state) * 32);
        case LocalOperatorType::NORM_LINF:
            return std::max(static_cast<uint8_t>(state & 0x0F), static_cast<uint8_t>((state >> 4) & 0x0F)) * 17;
        case LocalOperatorType::HADAMARD_PROD:
            return static_cast<uint8_t>((static_cast<uint16_t>(state) * static_cast<uint16_t>(param)) >> 8);
        case LocalOperatorType::GIVENS_ROT_PROXY: {
            float c = std::cos(3.14159265359f * to_unit(param));
            float s = std::sin(3.14159265359f * to_unit(param));
            return from_unit(std::abs(c * to_unit(state) - s * (1.0f - to_unit(state))));
        }
        case LocalOperatorType::HOUSEHOLDER_PROXY:
            return static_cast<uint8_t>(state ^ (2 * (state & param)));
        case LocalOperatorType::QR_STEP_PROXY:
            return static_cast<uint8_t>(rotl8(state, 1) ^ (param & rotl8(state, 2)));
        case LocalOperatorType::SVD_STEP_PROXY:
            return static_cast<uint8_t>((rotl8(state, 1) + rotr8(state, 1)) / 2 ^ param);

        case LocalOperatorType::GRAPH_AGG_SUM:
            return static_cast<uint8_t>(state + rotl8(state, 1) + rotr8(state, 1));
        case LocalOperatorType::GRAPH_AGG_MEAN:
            return static_cast<uint8_t>((state + rotl8(state, 1) + rotr8(state, 1)) / 3);
        case LocalOperatorType::GRAPH_AGG_MAX:
            return std::max(state, std::max(rotl8(state, 1), rotr8(state, 1)));
        case LocalOperatorType::GRAPH_DIFFUSE:
            return static_cast<uint8_t>(state ^ rotl8(state, 1));
        case LocalOperatorType::GRAPH_LAPLACIAN_STEP:
            return static_cast<uint8_t>(state ^ ((rotl8(state, 1) + rotr8(state, 1)) / 2));
        case LocalOperatorType::GRAPH_ATTENTION_WEIGHT:
            return static_cast<uint8_t>((state & param) | (rotl8(state, 1) & static_cast<uint8_t>(~param)));
        case LocalOperatorType::GRAPH_MESSAGE_PASS:
            return static_cast<uint8_t>(rotl8(state ^ param, 1));
        case LocalOperatorType::GRAPH_EDGE_GATE:
            return static_cast<uint8_t>((state & param) ^ (rotr8(state, 1) & static_cast<uint8_t>(~param)));
        case LocalOperatorType::GRAPH_CLUSTER_ASSIGN:
            return static_cast<uint8_t>((popcount8(state) + popcount8(param)) * 17);
        case LocalOperatorType::GRAPH_DEGREE_PROXY:
            return static_cast<uint8_t>(popcount8(state) * 32);
        case LocalOperatorType::GRAPH_BETWEENNESS_PROXY:
            return static_cast<uint8_t>((popcount8(state & param) * popcount8(state | param)) & 0xFF);
        case LocalOperatorType::GRAPH_PAGERANK_STEP:
            return static_cast<uint8_t>((state / 4) + (3 * param / 4));
        case LocalOperatorType::GRAPH_SPECTRAL_GAP_PROXY:
            return static_cast<uint8_t>(std::abs(static_cast<int>(popcount8(state)) - static_cast<int>(popcount8(param))) * 32);
        case LocalOperatorType::GRAPH_TRIANGLE_COUNT_PROXY:
            return static_cast<uint8_t>(popcount8(state & param & rotl8(state, 1)) * 36);
        case LocalOperatorType::GRAPH_BIPARTITE_CHECK_PROXY:
            return static_cast<uint8_t>((state & 0x55) == 0 || (state & 0xAA) == 0 ? 255 : 0);
        case LocalOperatorType::GRAPH_COLORING_STEP:
            return static_cast<uint8_t>((state % std::max<uint8_t>(1, param & 7)) * (256 / std::max<uint8_t>(1, param & 7)));

        case LocalOperatorType::HD_BIND:
            return static_cast<uint8_t>(state ^ param);
        case LocalOperatorType::HD_BUNDLE:
            return static_cast<uint8_t>((state & param) | (rotl8(state, 1) & rotr8(param, 1)));
        case LocalOperatorType::HD_PERMUTE:
            return rotl8(state, (param & 7) + 1);
        case LocalOperatorType::HD_UNBIND:
            return static_cast<uint8_t>(state ^ param);
        case LocalOperatorType::HD_SIMILARITY_HAMMING:
            return static_cast<uint8_t>((8 - popcount8(state ^ param)) * 32);
        case LocalOperatorType::HD_SIMILARITY_COSINE_PROXY:
            return static_cast<uint8_t>((popcount8(state & param) * 255) / std::max(1, popcount8(state | param)));
        case LocalOperatorType::HD_CLEANUP_MEMORY_LOOKUP:
            return static_cast<uint8_t>((state & 0xF0) | (param & 0x0F));
        case LocalOperatorType::HD_ITEM_MEMORY_WRITE:
            return static_cast<uint8_t>(state ^ rotl8(param, 2));
        case LocalOperatorType::HD_ROLE_FILLER_BIND:
            return static_cast<uint8_t>(rotl8(state, 2) ^ rotr8(param, 2));
        case LocalOperatorType::HD_SEQUENCE_ENCODE:
            return static_cast<uint8_t>(rotl8(state, param & 7) ^ static_cast<uint8_t>(param * 31));
        case LocalOperatorType::HD_THIN_PROXY:
            return static_cast<uint8_t>(state & (param | rotl8(param, 1)));
        case LocalOperatorType::HD_SEGMENT_ENCODE:
            return static_cast<uint8_t>(rotl8(state, param & 3) ^ (param >> 4));
        case LocalOperatorType::HD_LEVEL_ENCODE:
            return static_cast<uint8_t>((state >= param) ? (state ^ rotl8(param, 1)) : (state ^ rotr8(param, 1)));
        case LocalOperatorType::HD_THERMOMETER_CODE:
            return static_cast<uint8_t>((1 << std::min<int>(8, state >> 5)) - 1);
        case LocalOperatorType::HD_RANDOM_PROJECT_PROXY:
            return static_cast<uint8_t>(rotl8(state, 3) ^ rotr8(param, 5) ^ (state * 7));
        case LocalOperatorType::HD_MAJORITY_VOTE: {
            int cnt = popcount8(state) + popcount8(param);
            return static_cast<uint8_t>(cnt >= 8 ? 0xFF : 0x00);
        }

        case LocalOperatorType::TOPO_NEIGHBOR_MASK:
            return static_cast<uint8_t>(state & (rotl8(param, 1) | rotr8(param, 1)));
        case LocalOperatorType::TOPO_K_RING_EXPAND:
            return static_cast<uint8_t>(state | rotl8(state, param & 7));
        case LocalOperatorType::TOPO_BOUNDARY_DETECT:
            return static_cast<uint8_t>(state ^ rotl8(state, 1) ^ rotr8(state, 1));
        case LocalOperatorType::TOPO_CONNECTED_COMPONENT_STEP:
            return static_cast<uint8_t>(state | (state & rotl8(state, 1)));
        case LocalOperatorType::TOPO_FLOW_STEP:
            return static_cast<uint8_t>((state >> 1) | (param & 0x80));
        case LocalOperatorType::TOPO_TRANSPORT_MAP:
            return static_cast<uint8_t>(rotl8(state, param & 7) ^ (param * 9));
        case LocalOperatorType::TOPO_CURVATURE_PROXY:
            return static_cast<uint8_t>(std::abs(static_cast<int>(rotl8(state, 1)) - static_cast<int>(rotr8(state, 1))));
        case LocalOperatorType::TOPO_HOMOLOGY_PROXY:
            return static_cast<uint8_t>((popcount8(state) % 4) * 64);
        case LocalOperatorType::TOPO_EULER_CHAR_PROXY: {
            int v = popcount8(state), e = popcount8(state & param);
            return clamp_byte(128 + v - e);
        }
        case LocalOperatorType::TOPO_MORSE_PROXY:
            return static_cast<uint8_t>(state > rotl8(state, 1) && state > rotr8(state, 1) ? 255 :
                                        state < rotl8(state, 1) && state < rotr8(state, 1) ? 0 : 128);
        case LocalOperatorType::TOPO_PERSISTENCE_STEP:
            return static_cast<uint8_t>(std::max(state, param) - std::min(state, param));
        case LocalOperatorType::TOPO_FILTRATION_VAL:
            return static_cast<uint8_t>((state * 3 + param) / 4);
        case LocalOperatorType::TOPO_BETTI_PROXY:
            return static_cast<uint8_t>((popcount8(state) - popcount8(state & param) + 4) * 32);
        case LocalOperatorType::TOPO_SIMPLEX_STEP:
            return static_cast<uint8_t>(state | (state & rotl8(param, 1)) | (state & rotr8(param, 1)));
        case LocalOperatorType::TOPO_CHAIN_MAP:
            return static_cast<uint8_t>(rotl8(state, 2) ^ param ^ rotr8(state, 2));
        case LocalOperatorType::TOPO_COBOUNDARY:
            return static_cast<uint8_t>((state ^ rotl8(state, 1)) & param);

        case LocalOperatorType::STAT_MEAN_PROXY:
            return static_cast<uint8_t>((state + param) / 2);
        case LocalOperatorType::STAT_VAR_PROXY: {
            int d = static_cast<int>(state) - static_cast<int>(param);
            return clamp_byte((d * d) / 8);
        }
        case LocalOperatorType::STAT_STD_PROXY: {
            int d = std::abs(static_cast<int>(state) - static_cast<int>(param));
            return clamp_byte(static_cast<int>(std::sqrt(static_cast<float>(d) * 16.0f)));
        }
        case LocalOperatorType::STAT_NORMALIZE_L1: {
            int norm = popcount8(state) + popcount8(param);
            return norm == 0 ? 0 : static_cast<uint8_t>((state * 8) / norm);
        }
        case LocalOperatorType::STAT_NORMALIZE_L2: {
            float v = to_unit(state);
            float p = to_unit(param);
            float n = std::sqrt(v * v + p * p);
            return n <= 1e-6f ? 0 : from_unit(v / n);
        }
        case LocalOperatorType::CLAMP:
            return std::min(state, param);
        case LocalOperatorType::THRESHOLD_STEP:
            return state >= param ? 255 : 0;
        case LocalOperatorType::STAT_MEDIAN_PROXY:
            return static_cast<uint8_t>((std::min(state, param) + std::max(state, param)) / 2);
        case LocalOperatorType::STAT_SKEW_PROXY: {
            int d = static_cast<int>(state) - 128;
            return clamp_byte(128 + (d * d * d) / (128 * 128));
        }
        case LocalOperatorType::STAT_KURTOSIS_PROXY: {
            int d = static_cast<int>(state) - 128;
            return clamp_byte((d * d * d * d) / (128 * 128 * 128));
        }
        case LocalOperatorType::STAT_ENTROPY_PROXY: {
            int p = popcount8(state);
            float prob = static_cast<float>(p) / 8.0f;
            float ent = (prob > 0.001f && prob < 0.999f) ? -(prob * std::log2(prob) + (1.0f - prob) * std::log2(1.0f - prob)) : 0.0f;
            return from_unit(ent);
        }
        case LocalOperatorType::STAT_MUTUAL_INFO_PROXY: {
            int joint = popcount8(state & param);
            int margS = popcount8(state), margP = popcount8(param);
            float mi = (margS > 0 && margP > 0) ? std::abs(static_cast<float>(joint) - static_cast<float>(margS * margP) / 8.0f) / 4.0f : 0.0f;
            return from_unit(std::min(1.0f, mi));
        }
        case LocalOperatorType::STAT_ZSCORE_PROXY:
            return clamp_byte(128 + (static_cast<int>(state) - static_cast<int>(param)));
        case LocalOperatorType::STAT_PERCENTILE_PROXY:
            return static_cast<uint8_t>(state <= param ? (state * 255) / std::max<uint8_t>(1, param) : 255);
        case LocalOperatorType::STAT_QUANTIZE_4:
            return static_cast<uint8_t>((state >> 6) * 85);
        case LocalOperatorType::STAT_QUANTIZE_8:
            return static_cast<uint8_t>((state >> 5) * 36);

        case LocalOperatorType::TEMPORAL_DELTA:
            return static_cast<uint8_t>(state ^ param);
        case LocalOperatorType::TEMPORAL_ACCUMULATE:
            return static_cast<uint8_t>(state + param);
        case LocalOperatorType::TEMPORAL_DECAY:
            return static_cast<uint8_t>(state - (state >> std::min<uint8_t>(7, (param & 7) + 1)));
        case LocalOperatorType::TEMPORAL_EMA_PROXY:
            return static_cast<uint8_t>((3 * state + param) / 4);
        case LocalOperatorType::TEMPORAL_LAG_BLEND:
            return static_cast<uint8_t>((state + rotr8(state, 1) + param) / 3);
        case LocalOperatorType::TEMPORAL_MOMENTUM:
            return static_cast<uint8_t>((9 * state + param) / 10);
        case LocalOperatorType::TEMPORAL_SPRING:
            return clamp_byte(static_cast<int>(state) + (static_cast<int>(param) - static_cast<int>(state)) / 4);
        case LocalOperatorType::TEMPORAL_DAMPED_WAVE:
            return from_signed_unit(std::sin(6.28318530718f * to_unit(state)) * std::exp(-2.0f * to_unit(param)));
        case LocalOperatorType::TEMPORAL_INTEGRATOR:
            return clamp_byte(static_cast<int>(state) + static_cast<int>(param) / 4);
        case LocalOperatorType::TEMPORAL_DIFFERENTIATOR:
            return static_cast<uint8_t>(std::abs(static_cast<int>(state) - static_cast<int>(param)));
        case LocalOperatorType::TEMPORAL_PID_STEP: {
            int err = static_cast<int>(param) - static_cast<int>(state);
            return clamp_byte(static_cast<int>(state) + err / 2 + err / 8);
        }
        case LocalOperatorType::TEMPORAL_SAMPLE_HOLD:
            return (param & 1) ? state : param;
        case LocalOperatorType::TEMPORAL_RING_SHIFT:
            return rotl8(state, (param & 7) + 1);
        case LocalOperatorType::TEMPORAL_HILBERT_PROXY:
            return from_signed_unit(std::cos(6.28318530718f * to_unit(state)));
        case LocalOperatorType::TEMPORAL_PHASE_LOCK:
            return static_cast<uint8_t>((3 * state + param) / 4);
        case LocalOperatorType::TEMPORAL_FREQ_DETECT:
            return static_cast<uint8_t>(std::abs(static_cast<int>(state) - static_cast<int>(rotl8(state, 1))) * 4);

        case LocalOperatorType::ACT_RELU:
            return state;
        case LocalOperatorType::ACT_LEAKY_RELU:
            return state >= 128 ? state : static_cast<uint8_t>(state / 4);
        case LocalOperatorType::ACT_SIGMOID:
            return from_unit(1.0f / (1.0f + std::exp(-8.0f * (to_unit(state) - 0.5f))));
        case LocalOperatorType::ACT_SOFTSIGN: {
            float x = 2.0f * to_unit(state) - 1.0f;
            return from_signed_unit(x / (1.0f + std::abs(x)));
        }
        case LocalOperatorType::ACT_SOFTPLUS: {
            float x = 8.0f * (to_unit(state) - 0.5f);
            return from_unit(std::log1p(std::exp(x)) / 8.0f);
        }
        case LocalOperatorType::ACT_GELU_APPROX: {
            float x = 2.0f * to_unit(state) - 1.0f;
            float y = 0.5f * x * (1.0f + std::tanh(0.79788456f * (x + 0.044715f * x * x * x)));
            return from_signed_unit(y);
        }

        // --- Signal Processing (166-175) ---
        case LocalOperatorType::SIG_LOW_PASS:
            return static_cast<uint8_t>((3 * state + param) / 4);
        case LocalOperatorType::SIG_HIGH_PASS:
            return clamp_byte(static_cast<int>(state) - static_cast<int>((3 * state + param) / 4) + 128);
        case LocalOperatorType::SIG_BAND_PASS: {
            uint8_t lo = static_cast<uint8_t>((3 * state + param) / 4);
            return clamp_byte(static_cast<int>(state) - static_cast<int>(lo) + 128);
        }
        case LocalOperatorType::SIG_NOTCH:
            return (state >= (param - 8) && state <= (param + 8)) ? static_cast<uint8_t>(128) : state;
        case LocalOperatorType::SIG_DOWNSAMPLE:
            return static_cast<uint8_t>(state & (0xFF << (param & 3)));
        case LocalOperatorType::SIG_UPSAMPLE:
            return static_cast<uint8_t>(state | (state >> (param & 3)));
        case LocalOperatorType::SIG_CONVOLVE_3:
            return static_cast<uint8_t>((rotl8(state, 1) + state + rotr8(state, 1)) / 3);
        case LocalOperatorType::SIG_CORRELATE:
            return static_cast<uint8_t>(popcount8(state ^ param) < 4 ? 200 : 55);
        case LocalOperatorType::SIG_ENVELOPE:
            return std::max(state, static_cast<uint8_t>(std::abs(static_cast<int>(state) - 128) * 2));
        case LocalOperatorType::SIG_WINDOW_HANN:
            return from_unit(to_unit(state) * (0.5f - 0.5f * std::cos(6.28318530718f * to_unit(param))));

        // --- Information / Coding Theory (176-185) ---
        case LocalOperatorType::INFO_ENTROPY_BIT:
            return static_cast<uint8_t>(popcount8(state) * 32);
        case LocalOperatorType::INFO_HAMMING_DIST:
            return static_cast<uint8_t>(popcount8(state ^ param) * 32);
        case LocalOperatorType::INFO_CRC4_PROXY: {
            uint8_t crc = state;
            for (int i = 0; i < 4; ++i)
                crc = (crc & 0x80) ? static_cast<uint8_t>((crc << 1) ^ 0x1D) : static_cast<uint8_t>(crc << 1);
            return crc ^ param;
        }
        case LocalOperatorType::INFO_PARITY_CHECK:
            return static_cast<uint8_t>((popcount8(state) & 1) == (param & 1) ? 0xFF : 0x00);
        case LocalOperatorType::INFO_ERROR_CORRECT_PROXY:
            return static_cast<uint8_t>(state ^ (1 << (param & 7)));
        case LocalOperatorType::INFO_COMPRESS_RLE_PROXY: {
            int runs = 1;
            for (int i = 1; i < 8; ++i)
                if (((state >> i) & 1) != ((state >> (i - 1)) & 1)) ++runs;
            return static_cast<uint8_t>(runs * 32);
        }
        case LocalOperatorType::INFO_HASH_FOLD:
            return static_cast<uint8_t>((state ^ (state >> 4)) * 0x9D);
        case LocalOperatorType::INFO_CHECKSUM_ADD:
            return static_cast<uint8_t>(state + param + ((static_cast<uint16_t>(state) + param) >> 8));
        case LocalOperatorType::INFO_SCRAMBLE:
            return static_cast<uint8_t>(state * 0xB5 + 0x3B);
        case LocalOperatorType::INFO_DESCRAMBLE:
            return static_cast<uint8_t>((state - 0x3B) * 0xAD);

        // --- Logic / Set Operations (186-195) ---
        case LocalOperatorType::LOGIC_NAND:
            return static_cast<uint8_t>(~(state & param));
        case LocalOperatorType::LOGIC_NOR:
            return static_cast<uint8_t>(~(state | param));
        case LocalOperatorType::LOGIC_XNOR:
            return static_cast<uint8_t>(~(state ^ param));
        case LocalOperatorType::LOGIC_IMPLICATION:
            return static_cast<uint8_t>((~state) | param);
        case LocalOperatorType::LOGIC_EQUIVALENCE:
            return static_cast<uint8_t>((state & param) | (~state & ~param));
        case LocalOperatorType::LOGIC_MAJORITY3:
            return static_cast<uint8_t>((state & param) | (state & rotl8(param, 1)) | (param & rotl8(param, 1)));
        case LocalOperatorType::LOGIC_MINORITY3:
            return static_cast<uint8_t>(state ^ param ^ rotl8(param, 1));
        case LocalOperatorType::LOGIC_MUX:
            return static_cast<uint8_t>((state & param) | (rotl8(state, 1) & ~param));
        case LocalOperatorType::LOGIC_DEMUX_LOW:
            return static_cast<uint8_t>(state & param);
        case LocalOperatorType::LOGIC_DEMUX_HIGH:
            return static_cast<uint8_t>(state & ~param);

        // --- Geometric Transforms (196-205) ---
        case LocalOperatorType::GEO_REFLECT_X:
            return static_cast<uint8_t>(255 - state);
        case LocalOperatorType::GEO_REFLECT_Y:
            return static_cast<uint8_t>((state & 0xF0) | (0x0F - (state & 0x0F)));
        case LocalOperatorType::GEO_ROTATE_90_PROXY:
            return rotl8(state, 2);
        case LocalOperatorType::GEO_ROTATE_180_PROXY:
            return rotl8(state, 4);
        case LocalOperatorType::GEO_SHEAR_PROXY:
            return static_cast<uint8_t>(state + ((state >> 4) * (param & 0x0F)));
        case LocalOperatorType::GEO_SCALE_UP:
            return clamp_byte(static_cast<int>(state) * 2 - 128);
        case LocalOperatorType::GEO_SCALE_DOWN:
            return static_cast<uint8_t>((state / 2) + 64);
        case LocalOperatorType::GEO_TRANSLATE_WRAP:
            return static_cast<uint8_t>(state + param);
        case LocalOperatorType::GEO_POLAR_R_PROXY:
            return from_unit(std::sqrt(to_unit(state) * to_unit(state) + to_unit(param) * to_unit(param)) / 1.41421356f);
        case LocalOperatorType::GEO_POLAR_THETA_PROXY:
            return from_unit((std::atan2(2.0f * to_unit(state) - 1.0f, 2.0f * to_unit(param) - 1.0f) + 3.14159265359f) / 6.28318530718f);

        // --- Color / Image Processing (206-215) ---
        case LocalOperatorType::COLOR_BRIGHTNESS:
            return clamp_byte(static_cast<int>(state) + static_cast<int>(param) - 128);
        case LocalOperatorType::COLOR_CONTRAST: {
            float factor = (to_unit(param) * 2.0f);
            return from_unit(std::clamp(0.5f + factor * (to_unit(state) - 0.5f), 0.0f, 1.0f));
        }
        case LocalOperatorType::COLOR_INVERT:
            return static_cast<uint8_t>(255 - state);
        case LocalOperatorType::COLOR_GAMMA_CORRECT:
            return from_unit(std::pow(to_unit(state), 1.0f / std::max(0.1f, 3.0f * to_unit(param))));
        case LocalOperatorType::COLOR_DITHER:
            return static_cast<uint8_t>((state & 0xE0) | ((state ^ param) & 0x1F));
        case LocalOperatorType::COLOR_POSTERIZE:
            return static_cast<uint8_t>((state / std::max<uint8_t>(1, 256 >> ((param & 3) + 1))) * (256 >> ((param & 3) + 1)));
        case LocalOperatorType::COLOR_SOLARIZE:
            return state > 128 ? static_cast<uint8_t>(255 - state) : state;
        case LocalOperatorType::COLOR_SEPIA_PROXY:
            return clamp_byte(static_cast<int>(state * 0.9f + 20));
        case LocalOperatorType::COLOR_HUE_ROTATE_PROXY:
            return rotl8(state, (param >> 5) + 1);
        case LocalOperatorType::COLOR_SATURATE_PROXY: {
            float grey = 0.5f;
            float sat = to_unit(param);
            return from_unit(std::clamp(grey + sat * (to_unit(state) - grey), 0.0f, 1.0f));
        }

        // --- Encoding / Transform (216-225) ---
        case LocalOperatorType::ENCODE_UNARY:
            return static_cast<uint8_t>((1 << std::min<int>(8, state >> 5)) - 1);
        case LocalOperatorType::ENCODE_ONE_HOT_POS:
            return static_cast<uint8_t>(1 << (state >> 5));
        case LocalOperatorType::ENCODE_DELTA:
            return static_cast<uint8_t>(state - param);
        case LocalOperatorType::ENCODE_BINARY_MIRROR:
            return static_cast<uint8_t>(state ^ (255 - state));
        case LocalOperatorType::ENCODE_ZIGZAG:
            return static_cast<uint8_t>((static_cast<int8_t>(state) << 1) ^ (static_cast<int8_t>(state) >> 7));
        case LocalOperatorType::TRANSFORM_DCT_PROXY:
            return from_signed_unit(std::cos(3.14159265359f * (2.0f * to_unit(state) + 1.0f) * to_unit(param) / 2.0f));
        case LocalOperatorType::TRANSFORM_HAAR_PROXY:
            return static_cast<uint8_t>(((state + param) / 2));
        case LocalOperatorType::TRANSFORM_WALSH_HADAMARD:
            return static_cast<uint8_t>((state + param) ^ (state - param));
        case LocalOperatorType::TRANSFORM_BUTTERFLY:
            return static_cast<uint8_t>((state + rotl8(param, 1)) ^ rotr8(state, 1));
        case LocalOperatorType::TRANSFORM_BIT_REVERSAL_ORDER: {
            uint8_t r = state;
            r = static_cast<uint8_t>(((r & 0xAA) >> 1) | ((r & 0x55) << 1));
            r = static_cast<uint8_t>(((r & 0xCC) >> 2) | ((r & 0x33) << 2));
            r = static_cast<uint8_t>((r >> 4) | (r << 4));
            return r;
        }

        // --- Stochastic / Noise (226-235) ---
        case LocalOperatorType::NOISE_LCG_STEP:
            return static_cast<uint8_t>(state * 141 + 77);
        case LocalOperatorType::NOISE_XORSHIFT: {
            uint8_t x = state;
            x ^= static_cast<uint8_t>(x << 3);
            x ^= static_cast<uint8_t>(x >> 5);
            x ^= static_cast<uint8_t>(x << 4);
            return x;
        }
        case LocalOperatorType::NOISE_LFSR_STEP: {
            uint8_t bit = ((state >> 7) ^ (state >> 5) ^ (state >> 4) ^ (state >> 3)) & 1;
            return static_cast<uint8_t>((state << 1) | bit);
        }
        case LocalOperatorType::NOISE_SALT_PEPPER:
            return (param < 16) ? static_cast<uint8_t>(0) : (param > 240) ? static_cast<uint8_t>(255) : state;
        case LocalOperatorType::NOISE_QUANTIZE:
            return static_cast<uint8_t>((state / std::max<uint8_t>(1, param)) * param);
        case LocalOperatorType::NOISE_ROUND_NEAREST:
            return static_cast<uint8_t>(((state + (param / 2)) / std::max<uint8_t>(1, param)) * param);
        case LocalOperatorType::NOISE_FLOOR:
            return static_cast<uint8_t>((state / std::max<uint8_t>(1, param)) * param);
        case LocalOperatorType::NOISE_CEIL:
            return static_cast<uint8_t>(((state + param - 1) / std::max<uint8_t>(1, param)) * param);
        case LocalOperatorType::NOISE_TRUNCATE:
            return static_cast<uint8_t>(state & (0xFF << (param & 7)));
        case LocalOperatorType::NOISE_STOCHASTIC_ROUND: {
            uint8_t frac = state & ((1 << (param & 3)) - 1);
            uint8_t base = state & ~((1 << (param & 3)) - 1);
            return frac > ((1 << (param & 3)) / 2) ? static_cast<uint8_t>(base + (1 << (param & 3))) : base;
        }

        // --- Miscellaneous (236-239) ---
        case LocalOperatorType::MISC_SWAP_WITH_PARAM:
            return param;
        case LocalOperatorType::MISC_CONDITIONAL_NEGATE:
            return (param & 1) ? static_cast<uint8_t>(255 - state) : state;
        case LocalOperatorType::MISC_BYTE_SELECT:
            return (param & 1) ? static_cast<uint8_t>(state >> 4) : static_cast<uint8_t>(state & 0x0F);
        case LocalOperatorType::MISC_MIRROR:
            return static_cast<uint8_t>(state >= 128 ? 255 - state : state);

        case LocalOperatorType::UTIL_FREEZE:
        case LocalOperatorType::UTIL_UNFREEZE:
        case LocalOperatorType::UTIL_COMPOSE_NEXT:
            return state;

        // --- System / Meta (243-255) ---
        case LocalOperatorType::META_ECHO_PARAM:
            return param;
        case LocalOperatorType::META_SELF_COMPOSE:
            return static_cast<uint8_t>(state ^ rotl8(state, 4));
        case LocalOperatorType::META_CONDITIONAL_SWAP:
            return (state > param) ? param : state;
        case LocalOperatorType::META_FEEDBACK:
            return static_cast<uint8_t>(state ^ rotr8(state, 3));
        case LocalOperatorType::META_HEARTBEAT:
            return static_cast<uint8_t>(state ^ 0x55);
        case LocalOperatorType::META_COUNTER_INC:
            return static_cast<uint8_t>(state + 1);
        case LocalOperatorType::META_COUNTER_DEC:
            return static_cast<uint8_t>(state - 1);
        case LocalOperatorType::META_FLAG_SET:
            return static_cast<uint8_t>(state | (1 << (param & 7)));
        case LocalOperatorType::META_FLAG_CLEAR:
            return static_cast<uint8_t>(state & ~(1 << (param & 7)));
        case LocalOperatorType::META_FLAG_TOGGLE:
            return static_cast<uint8_t>(state ^ (1 << (param & 7)));
        case LocalOperatorType::META_REGISTER_LOAD:
            return param;
        case LocalOperatorType::META_REGISTER_STORE:
            return state;
        case LocalOperatorType::META_IDENTITY_FULL:
            return state;

        default:
            return state;
    }
}

const std::array<const char*, 256>& get_operation_name_table() {
    static const std::array<const char*, 256> names = [] {
        std::array<const char*, 256> table{};
        table.fill("RESERVED");

        auto set_name = [&table](LocalOperatorType op, const char* name) {
            table[static_cast<uint8_t>(op)] = name;
        };

        set_name(LocalOperatorType::NOOP, "NOOP");
        set_name(LocalOperatorType::XOR, "XOR");
        set_name(LocalOperatorType::SHIFT_LEFT, "SHIFT_LEFT");
        set_name(LocalOperatorType::SHIFT_RIGHT, "SHIFT_RIGHT");
        set_name(LocalOperatorType::ROTATE_LEFT, "ROTATE_LEFT");
        set_name(LocalOperatorType::ROTATE_RIGHT, "ROTATE_RIGHT");
        set_name(LocalOperatorType::BIT_NOT, "BIT_NOT");
        set_name(LocalOperatorType::BIT_AND_PARAM, "BIT_AND_PARAM");
        set_name(LocalOperatorType::BIT_OR_PARAM, "BIT_OR_PARAM");
        set_name(LocalOperatorType::BIT_SWAP_NIBBLE, "BIT_SWAP_NIBBLE");
        set_name(LocalOperatorType::BIT_REVERSE, "BIT_REVERSE");
        set_name(LocalOperatorType::BIT_INTERLEAVE, "BIT_INTERLEAVE");
        set_name(LocalOperatorType::BIT_DEINTERLEAVE, "BIT_DEINTERLEAVE");
        set_name(LocalOperatorType::BIT_GRAY_ENCODE, "BIT_GRAY_ENCODE");
        set_name(LocalOperatorType::BIT_GRAY_DECODE, "BIT_GRAY_DECODE");
        set_name(LocalOperatorType::BIT_PARITY, "BIT_PARITY");

        set_name(LocalOperatorType::ADD, "ADD");
        set_name(LocalOperatorType::SUB, "SUB");
        set_name(LocalOperatorType::MUL, "MUL");
        set_name(LocalOperatorType::DIV_SAFE, "DIV_SAFE");
        set_name(LocalOperatorType::MOD_SAFE, "MOD_SAFE");
        set_name(LocalOperatorType::NEGATE, "NEGATE");
        set_name(LocalOperatorType::ABS_DIFF, "ABS_DIFF");
        set_name(LocalOperatorType::SCALE, "SCALE");
        set_name(LocalOperatorType::MIN_PARAM, "MIN_PARAM");
        set_name(LocalOperatorType::MAX_PARAM, "MAX_PARAM");
        set_name(LocalOperatorType::AVG_PARAM, "AVG_PARAM");
        set_name(LocalOperatorType::WRAP_ADD, "WRAP_ADD");
        set_name(LocalOperatorType::SAT_ADD, "SAT_ADD");
        set_name(LocalOperatorType::SAT_SUB, "SAT_SUB");
        set_name(LocalOperatorType::MUL_HIGH, "MUL_HIGH");
        set_name(LocalOperatorType::LERP_PARAM, "LERP_PARAM");

        set_name(LocalOperatorType::SIN, "SIN");
        set_name(LocalOperatorType::COS, "COS");
        set_name(LocalOperatorType::TAN, "TAN");
        set_name(LocalOperatorType::SINH, "SINH");
        set_name(LocalOperatorType::COSH, "COSH");
        set_name(LocalOperatorType::TANH, "TANH");
        set_name(LocalOperatorType::ASIN, "ASIN");
        set_name(LocalOperatorType::ACOS, "ACOS");
        set_name(LocalOperatorType::ATAN, "ATAN");
        set_name(LocalOperatorType::ATAN2_PROXY, "ATAN2_PROXY");
        set_name(LocalOperatorType::SINCOS_BLEND, "SINCOS_BLEND");
        set_name(LocalOperatorType::HYPOT_PROXY, "HYPOT_PROXY");
        set_name(LocalOperatorType::ANGLE_WRAP, "ANGLE_WRAP");
        set_name(LocalOperatorType::PHASE_SHIFT, "PHASE_SHIFT");
        set_name(LocalOperatorType::SEC_PROXY, "SEC_PROXY");
        set_name(LocalOperatorType::CSC_PROXY, "CSC_PROXY");

        set_name(LocalOperatorType::EXP, "EXP");
        set_name(LocalOperatorType::EXP2, "EXP2");
        set_name(LocalOperatorType::LOG_SAFE, "LOG_SAFE");
        set_name(LocalOperatorType::LOG2_SAFE, "LOG2_SAFE");
        set_name(LocalOperatorType::LOG10_SAFE, "LOG10_SAFE");
        set_name(LocalOperatorType::POW_INT, "POW_INT");
        set_name(LocalOperatorType::SQRT_SAFE, "SQRT_SAFE");
        set_name(LocalOperatorType::RSQRT_SAFE, "RSQRT_SAFE");
        set_name(LocalOperatorType::EXPM1_SAFE, "EXPM1_SAFE");
        set_name(LocalOperatorType::LOG1P_SAFE, "LOG1P_SAFE");
        set_name(LocalOperatorType::CBRT_SAFE, "CBRT_SAFE");
        set_name(LocalOperatorType::POW_FRAC, "POW_FRAC");
        set_name(LocalOperatorType::LDEXP_PROXY, "LDEXP_PROXY");
        set_name(LocalOperatorType::LOGISTIC_GROWTH, "LOGISTIC_GROWTH");
        set_name(LocalOperatorType::EXP_DECAY, "EXP_DECAY");
        set_name(LocalOperatorType::SIGMOID_FAST, "SIGMOID_FAST");

        set_name(LocalOperatorType::MATMUL_PROXY, "MATMUL_PROXY");
        set_name(LocalOperatorType::DOT_PROXY, "DOT_PROXY");
        set_name(LocalOperatorType::OUTER_PROXY, "OUTER_PROXY");
        set_name(LocalOperatorType::PROJECTION_PROXY, "PROJECTION_PROXY");
        set_name(LocalOperatorType::BASIS_CHANGE_PROXY, "BASIS_CHANGE_PROXY");
        set_name(LocalOperatorType::AFFINE_MAP_PROXY, "AFFINE_MAP_PROXY");
        set_name(LocalOperatorType::CROSS_PROXY, "CROSS_PROXY");
        set_name(LocalOperatorType::TRACE_PROXY, "TRACE_PROXY");
        set_name(LocalOperatorType::DET_PROXY_2X2, "DET_PROXY_2X2");
        set_name(LocalOperatorType::NORM_L1, "NORM_L1");
        set_name(LocalOperatorType::NORM_LINF, "NORM_LINF");
        set_name(LocalOperatorType::HADAMARD_PROD, "HADAMARD_PROD");
        set_name(LocalOperatorType::GIVENS_ROT_PROXY, "GIVENS_ROT_PROXY");
        set_name(LocalOperatorType::HOUSEHOLDER_PROXY, "HOUSEHOLDER_PROXY");
        set_name(LocalOperatorType::QR_STEP_PROXY, "QR_STEP_PROXY");
        set_name(LocalOperatorType::SVD_STEP_PROXY, "SVD_STEP_PROXY");

        set_name(LocalOperatorType::GRAPH_AGG_SUM, "GRAPH_AGG_SUM");
        set_name(LocalOperatorType::GRAPH_AGG_MEAN, "GRAPH_AGG_MEAN");
        set_name(LocalOperatorType::GRAPH_AGG_MAX, "GRAPH_AGG_MAX");
        set_name(LocalOperatorType::GRAPH_DIFFUSE, "GRAPH_DIFFUSE");
        set_name(LocalOperatorType::GRAPH_LAPLACIAN_STEP, "GRAPH_LAPLACIAN_STEP");
        set_name(LocalOperatorType::GRAPH_ATTENTION_WEIGHT, "GRAPH_ATTENTION_WEIGHT");
        set_name(LocalOperatorType::GRAPH_MESSAGE_PASS, "GRAPH_MESSAGE_PASS");
        set_name(LocalOperatorType::GRAPH_EDGE_GATE, "GRAPH_EDGE_GATE");
        set_name(LocalOperatorType::GRAPH_CLUSTER_ASSIGN, "GRAPH_CLUSTER_ASSIGN");
        set_name(LocalOperatorType::GRAPH_DEGREE_PROXY, "GRAPH_DEGREE_PROXY");
        set_name(LocalOperatorType::GRAPH_BETWEENNESS_PROXY, "GRAPH_BETWEENNESS_PROXY");
        set_name(LocalOperatorType::GRAPH_PAGERANK_STEP, "GRAPH_PAGERANK_STEP");
        set_name(LocalOperatorType::GRAPH_SPECTRAL_GAP_PROXY, "GRAPH_SPECTRAL_GAP_PROXY");
        set_name(LocalOperatorType::GRAPH_TRIANGLE_COUNT_PROXY, "GRAPH_TRIANGLE_COUNT_PROXY");
        set_name(LocalOperatorType::GRAPH_BIPARTITE_CHECK_PROXY, "GRAPH_BIPARTITE_CHECK_PROXY");
        set_name(LocalOperatorType::GRAPH_COLORING_STEP, "GRAPH_COLORING_STEP");

        set_name(LocalOperatorType::HD_BIND, "HD_BIND");
        set_name(LocalOperatorType::HD_BUNDLE, "HD_BUNDLE");
        set_name(LocalOperatorType::HD_PERMUTE, "HD_PERMUTE");
        set_name(LocalOperatorType::HD_UNBIND, "HD_UNBIND");
        set_name(LocalOperatorType::HD_SIMILARITY_HAMMING, "HD_SIMILARITY_HAMMING");
        set_name(LocalOperatorType::HD_SIMILARITY_COSINE_PROXY, "HD_SIMILARITY_COSINE_PROXY");
        set_name(LocalOperatorType::HD_CLEANUP_MEMORY_LOOKUP, "HD_CLEANUP_MEMORY_LOOKUP");
        set_name(LocalOperatorType::HD_ITEM_MEMORY_WRITE, "HD_ITEM_MEMORY_WRITE");
        set_name(LocalOperatorType::HD_ROLE_FILLER_BIND, "HD_ROLE_FILLER_BIND");
        set_name(LocalOperatorType::HD_SEQUENCE_ENCODE, "HD_SEQUENCE_ENCODE");
        set_name(LocalOperatorType::HD_THIN_PROXY, "HD_THIN_PROXY");
        set_name(LocalOperatorType::HD_SEGMENT_ENCODE, "HD_SEGMENT_ENCODE");
        set_name(LocalOperatorType::HD_LEVEL_ENCODE, "HD_LEVEL_ENCODE");
        set_name(LocalOperatorType::HD_THERMOMETER_CODE, "HD_THERMOMETER_CODE");
        set_name(LocalOperatorType::HD_RANDOM_PROJECT_PROXY, "HD_RANDOM_PROJECT_PROXY");
        set_name(LocalOperatorType::HD_MAJORITY_VOTE, "HD_MAJORITY_VOTE");

        set_name(LocalOperatorType::TOPO_NEIGHBOR_MASK, "TOPO_NEIGHBOR_MASK");
        set_name(LocalOperatorType::TOPO_K_RING_EXPAND, "TOPO_K_RING_EXPAND");
        set_name(LocalOperatorType::TOPO_BOUNDARY_DETECT, "TOPO_BOUNDARY_DETECT");
        set_name(LocalOperatorType::TOPO_CONNECTED_COMPONENT_STEP, "TOPO_CONNECTED_COMPONENT_STEP");
        set_name(LocalOperatorType::TOPO_FLOW_STEP, "TOPO_FLOW_STEP");
        set_name(LocalOperatorType::TOPO_TRANSPORT_MAP, "TOPO_TRANSPORT_MAP");
        set_name(LocalOperatorType::TOPO_CURVATURE_PROXY, "TOPO_CURVATURE_PROXY");
        set_name(LocalOperatorType::TOPO_HOMOLOGY_PROXY, "TOPO_HOMOLOGY_PROXY");
        set_name(LocalOperatorType::TOPO_EULER_CHAR_PROXY, "TOPO_EULER_CHAR_PROXY");
        set_name(LocalOperatorType::TOPO_MORSE_PROXY, "TOPO_MORSE_PROXY");
        set_name(LocalOperatorType::TOPO_PERSISTENCE_STEP, "TOPO_PERSISTENCE_STEP");
        set_name(LocalOperatorType::TOPO_FILTRATION_VAL, "TOPO_FILTRATION_VAL");
        set_name(LocalOperatorType::TOPO_BETTI_PROXY, "TOPO_BETTI_PROXY");
        set_name(LocalOperatorType::TOPO_SIMPLEX_STEP, "TOPO_SIMPLEX_STEP");
        set_name(LocalOperatorType::TOPO_CHAIN_MAP, "TOPO_CHAIN_MAP");
        set_name(LocalOperatorType::TOPO_COBOUNDARY, "TOPO_COBOUNDARY");

        set_name(LocalOperatorType::STAT_MEAN_PROXY, "STAT_MEAN_PROXY");
        set_name(LocalOperatorType::STAT_VAR_PROXY, "STAT_VAR_PROXY");
        set_name(LocalOperatorType::STAT_STD_PROXY, "STAT_STD_PROXY");
        set_name(LocalOperatorType::STAT_NORMALIZE_L1, "STAT_NORMALIZE_L1");
        set_name(LocalOperatorType::STAT_NORMALIZE_L2, "STAT_NORMALIZE_L2");
        set_name(LocalOperatorType::CLAMP, "CLAMP");
        set_name(LocalOperatorType::THRESHOLD_STEP, "THRESHOLD_STEP");
        set_name(LocalOperatorType::STAT_MEDIAN_PROXY, "STAT_MEDIAN_PROXY");
        set_name(LocalOperatorType::STAT_SKEW_PROXY, "STAT_SKEW_PROXY");
        set_name(LocalOperatorType::STAT_KURTOSIS_PROXY, "STAT_KURTOSIS_PROXY");
        set_name(LocalOperatorType::STAT_ENTROPY_PROXY, "STAT_ENTROPY_PROXY");
        set_name(LocalOperatorType::STAT_MUTUAL_INFO_PROXY, "STAT_MUTUAL_INFO_PROXY");
        set_name(LocalOperatorType::STAT_ZSCORE_PROXY, "STAT_ZSCORE_PROXY");
        set_name(LocalOperatorType::STAT_PERCENTILE_PROXY, "STAT_PERCENTILE_PROXY");
        set_name(LocalOperatorType::STAT_QUANTIZE_4, "STAT_QUANTIZE_4");
        set_name(LocalOperatorType::STAT_QUANTIZE_8, "STAT_QUANTIZE_8");

        set_name(LocalOperatorType::TEMPORAL_DELTA, "TEMPORAL_DELTA");
        set_name(LocalOperatorType::TEMPORAL_ACCUMULATE, "TEMPORAL_ACCUMULATE");
        set_name(LocalOperatorType::TEMPORAL_DECAY, "TEMPORAL_DECAY");
        set_name(LocalOperatorType::TEMPORAL_EMA_PROXY, "TEMPORAL_EMA_PROXY");
        set_name(LocalOperatorType::TEMPORAL_LAG_BLEND, "TEMPORAL_LAG_BLEND");
        set_name(LocalOperatorType::TEMPORAL_MOMENTUM, "TEMPORAL_MOMENTUM");
        set_name(LocalOperatorType::TEMPORAL_SPRING, "TEMPORAL_SPRING");
        set_name(LocalOperatorType::TEMPORAL_DAMPED_WAVE, "TEMPORAL_DAMPED_WAVE");
        set_name(LocalOperatorType::TEMPORAL_INTEGRATOR, "TEMPORAL_INTEGRATOR");
        set_name(LocalOperatorType::TEMPORAL_DIFFERENTIATOR, "TEMPORAL_DIFFERENTIATOR");
        set_name(LocalOperatorType::TEMPORAL_PID_STEP, "TEMPORAL_PID_STEP");
        set_name(LocalOperatorType::TEMPORAL_SAMPLE_HOLD, "TEMPORAL_SAMPLE_HOLD");
        set_name(LocalOperatorType::TEMPORAL_RING_SHIFT, "TEMPORAL_RING_SHIFT");
        set_name(LocalOperatorType::TEMPORAL_HILBERT_PROXY, "TEMPORAL_HILBERT_PROXY");
        set_name(LocalOperatorType::TEMPORAL_PHASE_LOCK, "TEMPORAL_PHASE_LOCK");
        set_name(LocalOperatorType::TEMPORAL_FREQ_DETECT, "TEMPORAL_FREQ_DETECT");

        set_name(LocalOperatorType::ACT_RELU, "ACT_RELU");
        set_name(LocalOperatorType::ACT_LEAKY_RELU, "ACT_LEAKY_RELU");
        set_name(LocalOperatorType::ACT_SIGMOID, "ACT_SIGMOID");
        set_name(LocalOperatorType::ACT_SOFTSIGN, "ACT_SOFTSIGN");
        set_name(LocalOperatorType::ACT_SOFTPLUS, "ACT_SOFTPLUS");
        set_name(LocalOperatorType::ACT_GELU_APPROX, "ACT_GELU_APPROX");
        set_name(LocalOperatorType::SIG_LOW_PASS, "SIG_LOW_PASS");
        set_name(LocalOperatorType::SIG_HIGH_PASS, "SIG_HIGH_PASS");
        set_name(LocalOperatorType::SIG_BAND_PASS, "SIG_BAND_PASS");
        set_name(LocalOperatorType::SIG_NOTCH, "SIG_NOTCH");
        set_name(LocalOperatorType::SIG_DOWNSAMPLE, "SIG_DOWNSAMPLE");
        set_name(LocalOperatorType::SIG_UPSAMPLE, "SIG_UPSAMPLE");
        set_name(LocalOperatorType::SIG_CONVOLVE_3, "SIG_CONVOLVE_3");
        set_name(LocalOperatorType::SIG_CORRELATE, "SIG_CORRELATE");
        set_name(LocalOperatorType::SIG_ENVELOPE, "SIG_ENVELOPE");
        set_name(LocalOperatorType::SIG_WINDOW_HANN, "SIG_WINDOW_HANN");

        set_name(LocalOperatorType::INFO_ENTROPY_BIT, "INFO_ENTROPY_BIT");
        set_name(LocalOperatorType::INFO_HAMMING_DIST, "INFO_HAMMING_DIST");
        set_name(LocalOperatorType::INFO_CRC4_PROXY, "INFO_CRC4_PROXY");
        set_name(LocalOperatorType::INFO_PARITY_CHECK, "INFO_PARITY_CHECK");
        set_name(LocalOperatorType::INFO_ERROR_CORRECT_PROXY, "INFO_ERROR_CORRECT_PROXY");
        set_name(LocalOperatorType::INFO_COMPRESS_RLE_PROXY, "INFO_COMPRESS_RLE_PROXY");
        set_name(LocalOperatorType::INFO_HASH_FOLD, "INFO_HASH_FOLD");
        set_name(LocalOperatorType::INFO_CHECKSUM_ADD, "INFO_CHECKSUM_ADD");
        set_name(LocalOperatorType::INFO_SCRAMBLE, "INFO_SCRAMBLE");
        set_name(LocalOperatorType::INFO_DESCRAMBLE, "INFO_DESCRAMBLE");

        set_name(LocalOperatorType::LOGIC_NAND, "LOGIC_NAND");
        set_name(LocalOperatorType::LOGIC_NOR, "LOGIC_NOR");
        set_name(LocalOperatorType::LOGIC_XNOR, "LOGIC_XNOR");
        set_name(LocalOperatorType::LOGIC_IMPLICATION, "LOGIC_IMPLICATION");
        set_name(LocalOperatorType::LOGIC_EQUIVALENCE, "LOGIC_EQUIVALENCE");
        set_name(LocalOperatorType::LOGIC_MAJORITY3, "LOGIC_MAJORITY3");
        set_name(LocalOperatorType::LOGIC_MINORITY3, "LOGIC_MINORITY3");
        set_name(LocalOperatorType::LOGIC_MUX, "LOGIC_MUX");
        set_name(LocalOperatorType::LOGIC_DEMUX_LOW, "LOGIC_DEMUX_LOW");
        set_name(LocalOperatorType::LOGIC_DEMUX_HIGH, "LOGIC_DEMUX_HIGH");

        set_name(LocalOperatorType::GEO_REFLECT_X, "GEO_REFLECT_X");
        set_name(LocalOperatorType::GEO_REFLECT_Y, "GEO_REFLECT_Y");
        set_name(LocalOperatorType::GEO_ROTATE_90_PROXY, "GEO_ROTATE_90_PROXY");
        set_name(LocalOperatorType::GEO_ROTATE_180_PROXY, "GEO_ROTATE_180_PROXY");
        set_name(LocalOperatorType::GEO_SHEAR_PROXY, "GEO_SHEAR_PROXY");
        set_name(LocalOperatorType::GEO_SCALE_UP, "GEO_SCALE_UP");
        set_name(LocalOperatorType::GEO_SCALE_DOWN, "GEO_SCALE_DOWN");
        set_name(LocalOperatorType::GEO_TRANSLATE_WRAP, "GEO_TRANSLATE_WRAP");
        set_name(LocalOperatorType::GEO_POLAR_R_PROXY, "GEO_POLAR_R_PROXY");
        set_name(LocalOperatorType::GEO_POLAR_THETA_PROXY, "GEO_POLAR_THETA_PROXY");

        set_name(LocalOperatorType::COLOR_BRIGHTNESS, "COLOR_BRIGHTNESS");
        set_name(LocalOperatorType::COLOR_CONTRAST, "COLOR_CONTRAST");
        set_name(LocalOperatorType::COLOR_INVERT, "COLOR_INVERT");
        set_name(LocalOperatorType::COLOR_GAMMA_CORRECT, "COLOR_GAMMA_CORRECT");
        set_name(LocalOperatorType::COLOR_DITHER, "COLOR_DITHER");
        set_name(LocalOperatorType::COLOR_POSTERIZE, "COLOR_POSTERIZE");
        set_name(LocalOperatorType::COLOR_SOLARIZE, "COLOR_SOLARIZE");
        set_name(LocalOperatorType::COLOR_SEPIA_PROXY, "COLOR_SEPIA_PROXY");
        set_name(LocalOperatorType::COLOR_HUE_ROTATE_PROXY, "COLOR_HUE_ROTATE_PROXY");
        set_name(LocalOperatorType::COLOR_SATURATE_PROXY, "COLOR_SATURATE_PROXY");

        set_name(LocalOperatorType::ENCODE_UNARY, "ENCODE_UNARY");
        set_name(LocalOperatorType::ENCODE_ONE_HOT_POS, "ENCODE_ONE_HOT_POS");
        set_name(LocalOperatorType::ENCODE_DELTA, "ENCODE_DELTA");
        set_name(LocalOperatorType::ENCODE_BINARY_MIRROR, "ENCODE_BINARY_MIRROR");
        set_name(LocalOperatorType::ENCODE_ZIGZAG, "ENCODE_ZIGZAG");
        set_name(LocalOperatorType::TRANSFORM_DCT_PROXY, "TRANSFORM_DCT_PROXY");
        set_name(LocalOperatorType::TRANSFORM_HAAR_PROXY, "TRANSFORM_HAAR_PROXY");
        set_name(LocalOperatorType::TRANSFORM_WALSH_HADAMARD, "TRANSFORM_WALSH_HADAMARD");
        set_name(LocalOperatorType::TRANSFORM_BUTTERFLY, "TRANSFORM_BUTTERFLY");
        set_name(LocalOperatorType::TRANSFORM_BIT_REVERSAL_ORDER, "TRANSFORM_BIT_REVERSAL_ORDER");

        set_name(LocalOperatorType::NOISE_LCG_STEP, "NOISE_LCG_STEP");
        set_name(LocalOperatorType::NOISE_XORSHIFT, "NOISE_XORSHIFT");
        set_name(LocalOperatorType::NOISE_LFSR_STEP, "NOISE_LFSR_STEP");
        set_name(LocalOperatorType::NOISE_SALT_PEPPER, "NOISE_SALT_PEPPER");
        set_name(LocalOperatorType::NOISE_QUANTIZE, "NOISE_QUANTIZE");
        set_name(LocalOperatorType::NOISE_ROUND_NEAREST, "NOISE_ROUND_NEAREST");
        set_name(LocalOperatorType::NOISE_FLOOR, "NOISE_FLOOR");
        set_name(LocalOperatorType::NOISE_CEIL, "NOISE_CEIL");
        set_name(LocalOperatorType::NOISE_TRUNCATE, "NOISE_TRUNCATE");
        set_name(LocalOperatorType::NOISE_STOCHASTIC_ROUND, "NOISE_STOCHASTIC_ROUND");

        set_name(LocalOperatorType::MISC_SWAP_WITH_PARAM, "MISC_SWAP_WITH_PARAM");
        set_name(LocalOperatorType::MISC_CONDITIONAL_NEGATE, "MISC_CONDITIONAL_NEGATE");
        set_name(LocalOperatorType::MISC_BYTE_SELECT, "MISC_BYTE_SELECT");
        set_name(LocalOperatorType::MISC_MIRROR, "MISC_MIRROR");

        set_name(LocalOperatorType::UTIL_FREEZE, "UTIL_FREEZE");
        set_name(LocalOperatorType::UTIL_UNFREEZE, "UTIL_UNFREEZE");
        set_name(LocalOperatorType::UTIL_COMPOSE_NEXT, "UTIL_COMPOSE_NEXT");

        set_name(LocalOperatorType::META_ECHO_PARAM, "META_ECHO_PARAM");
        set_name(LocalOperatorType::META_SELF_COMPOSE, "META_SELF_COMPOSE");
        set_name(LocalOperatorType::META_CONDITIONAL_SWAP, "META_CONDITIONAL_SWAP");
        set_name(LocalOperatorType::META_FEEDBACK, "META_FEEDBACK");
        set_name(LocalOperatorType::META_HEARTBEAT, "META_HEARTBEAT");
        set_name(LocalOperatorType::META_COUNTER_INC, "META_COUNTER_INC");
        set_name(LocalOperatorType::META_COUNTER_DEC, "META_COUNTER_DEC");
        set_name(LocalOperatorType::META_FLAG_SET, "META_FLAG_SET");
        set_name(LocalOperatorType::META_FLAG_CLEAR, "META_FLAG_CLEAR");
        set_name(LocalOperatorType::META_FLAG_TOGGLE, "META_FLAG_TOGGLE");
        set_name(LocalOperatorType::META_REGISTER_LOAD, "META_REGISTER_LOAD");
        set_name(LocalOperatorType::META_REGISTER_STORE, "META_REGISTER_STORE");
        set_name(LocalOperatorType::META_IDENTITY_FULL, "META_IDENTITY_FULL");

        return table;
    }();

    return names;
}

bool is_defined_operation(OperatorCode code) {
    return std::strcmp(get_operation_name_table()[code], "RESERVED") != 0;
}

const std::array<OperationTraits, 256>& get_operation_traits_table() {
    static const std::array<OperationTraits, 256> traits = [] {
        std::array<OperationTraits, 256> table{};

        for (int code = 0; code < 256; ++code) {
            if (is_defined_operation(static_cast<OperatorCode>(code))) {
                table[code].time_safe = true;
            }
        }

        auto set_commutative = [&table](LocalOperatorType op) {
            table[static_cast<uint8_t>(op)].commutative = true;
        };
        auto set_associative = [&table](LocalOperatorType op) {
            table[static_cast<uint8_t>(op)].associative = true;
        };
        auto set_invertible = [&table](LocalOperatorType op) {
            table[static_cast<uint8_t>(op)].invertible = true;
        };
        auto set_shift_based = [&table](LocalOperatorType op) {
            table[static_cast<uint8_t>(op)].shift_based = true;
        };

        // Commutative (selected algebraically stable operators)
        set_commutative(LocalOperatorType::XOR);
        set_commutative(LocalOperatorType::BIT_AND_PARAM);
        set_commutative(LocalOperatorType::BIT_OR_PARAM);
        set_commutative(LocalOperatorType::ADD);
        set_commutative(LocalOperatorType::ABS_DIFF);
        set_commutative(LocalOperatorType::MIN_PARAM);
        set_commutative(LocalOperatorType::MAX_PARAM);
        set_commutative(LocalOperatorType::WRAP_ADD);
        set_commutative(LocalOperatorType::SAT_ADD);
        set_commutative(LocalOperatorType::ANGLE_WRAP);
        set_commutative(LocalOperatorType::HD_BIND);
        set_commutative(LocalOperatorType::HD_UNBIND);
        set_commutative(LocalOperatorType::TEMPORAL_DELTA);
        set_commutative(LocalOperatorType::TEMPORAL_ACCUMULATE);
        set_commutative(LocalOperatorType::LOGIC_XNOR);
        set_commutative(LocalOperatorType::LOGIC_EQUIVALENCE);
        set_commutative(LocalOperatorType::GEO_TRANSLATE_WRAP);

        // Associative
        set_associative(LocalOperatorType::XOR);
        set_associative(LocalOperatorType::BIT_AND_PARAM);
        set_associative(LocalOperatorType::BIT_OR_PARAM);
        set_associative(LocalOperatorType::ADD);
        set_associative(LocalOperatorType::MIN_PARAM);
        set_associative(LocalOperatorType::MAX_PARAM);
        set_associative(LocalOperatorType::WRAP_ADD);
        set_associative(LocalOperatorType::HD_BIND);
        set_associative(LocalOperatorType::HD_UNBIND);
        set_associative(LocalOperatorType::TEMPORAL_DELTA);
        set_associative(LocalOperatorType::TEMPORAL_ACCUMULATE);
        set_associative(LocalOperatorType::LOGIC_XNOR);
        set_associative(LocalOperatorType::LOGIC_EQUIVALENCE);

        // Invertible (with fixed param)
        set_invertible(LocalOperatorType::XOR);
        set_invertible(LocalOperatorType::ADD);
        set_invertible(LocalOperatorType::WRAP_ADD);
        set_invertible(LocalOperatorType::SHIFT_LEFT);
        set_invertible(LocalOperatorType::SHIFT_RIGHT);
        set_invertible(LocalOperatorType::ROTATE_LEFT);
        set_invertible(LocalOperatorType::ROTATE_RIGHT);
        set_invertible(LocalOperatorType::ANGLE_WRAP);
        set_invertible(LocalOperatorType::HD_BIND);
        set_invertible(LocalOperatorType::HD_UNBIND);
        set_invertible(LocalOperatorType::TEMPORAL_DELTA);
        set_invertible(LocalOperatorType::TEMPORAL_ACCUMULATE);
        set_invertible(LocalOperatorType::TEMPORAL_RING_SHIFT);
        set_invertible(LocalOperatorType::GEO_TRANSLATE_WRAP);
        set_invertible(LocalOperatorType::META_FLAG_TOGGLE);

        // Shift-based (allowed in persistence layer)
        set_shift_based(LocalOperatorType::SHIFT_LEFT);
        set_shift_based(LocalOperatorType::SHIFT_RIGHT);
        set_shift_based(LocalOperatorType::ROTATE_LEFT);
        set_shift_based(LocalOperatorType::ROTATE_RIGHT);
        set_shift_based(LocalOperatorType::ANGLE_WRAP);
        set_shift_based(LocalOperatorType::HD_PERMUTE);
        set_shift_based(LocalOperatorType::TOPO_TRANSPORT_MAP);
        set_shift_based(LocalOperatorType::TEMPORAL_RING_SHIFT);
        set_shift_based(LocalOperatorType::GEO_ROTATE_90_PROXY);
        set_shift_based(LocalOperatorType::GEO_ROTATE_180_PROXY);
        set_shift_based(LocalOperatorType::GEO_TRANSLATE_WRAP);
        set_shift_based(LocalOperatorType::COLOR_HUE_ROTATE_PROXY);

        return table;
    }();

    return traits;
}

const OperationTraits& get_operation_traits(OperatorCode code) {
    return get_operation_traits_table()[code];
}

OperationContractStatus validate_operation_contract(OperatorCode code, uint8_t state, uint8_t param) {
    OperationContractStatus status{};

    uint8_t out1 = apply_local_operation_code(code, state, param);
    uint8_t out2 = apply_local_operation_code(code, state, param);

    status.closure = is_defined_operation(code);
    status.determinism = (out1 == out2);
    status.bounded_state = (static_cast<unsigned int>(out1) <= 255u);

    return status;
}

} // namespace ifay_ops
