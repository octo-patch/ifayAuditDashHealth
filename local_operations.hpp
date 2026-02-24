#pragma once

#include <array>
#include <cstdint>

namespace ifay_ops {

using OperatorCode = uint8_t;

struct OperationTraits {
    bool invertible = false;
    bool associative = false;
    bool commutative = false;
    bool time_safe = false;
    bool shift_based = false;
};

struct OperationContractStatus {
    bool closure = false;
    bool determinism = false;
    bool bounded_state = false;
    bool ok() const {
        return closure && determinism && bounded_state;
    }
};

enum class LocalOperatorType : uint8_t {
    // --- 0: Core ---
    NOOP = 0,

    // --- 1-15: Bitwise ---
    XOR = 1,
    SHIFT_LEFT = 2,
    SHIFT_RIGHT = 3,
    ROTATE_LEFT = 4,
    ROTATE_RIGHT = 5,
    BIT_NOT = 6,
    BIT_AND_PARAM = 7,
    BIT_OR_PARAM = 8,
    BIT_SWAP_NIBBLE = 9,
    BIT_REVERSE = 10,
    BIT_INTERLEAVE = 11,
    BIT_DEINTERLEAVE = 12,
    BIT_GRAY_ENCODE = 13,
    BIT_GRAY_DECODE = 14,
    BIT_PARITY = 15,

    // --- 16-31: Arithmetic ---
    ADD = 16,
    SUB = 17,
    MUL = 18,
    DIV_SAFE = 19,
    MOD_SAFE = 20,
    NEGATE = 21,
    ABS_DIFF = 22,
    SCALE = 23,
    MIN_PARAM = 24,
    MAX_PARAM = 25,
    AVG_PARAM = 26,
    WRAP_ADD = 27,
    SAT_ADD = 28,
    SAT_SUB = 29,
    MUL_HIGH = 30,
    LERP_PARAM = 31,

    // --- 32-47: Trigonometric ---
    SIN = 32,
    COS = 33,
    TAN = 34,
    SINH = 35,
    COSH = 36,
    TANH = 37,
    ASIN = 38,
    ACOS = 39,
    ATAN = 40,
    ATAN2_PROXY = 41,
    SINCOS_BLEND = 42,
    HYPOT_PROXY = 43,
    ANGLE_WRAP = 44,
    PHASE_SHIFT = 45,
    SEC_PROXY = 46,
    CSC_PROXY = 47,

    // --- 48-63: Exponential / Logarithmic ---
    EXP = 48,
    EXP2 = 49,
    LOG_SAFE = 50,
    LOG2_SAFE = 51,
    LOG10_SAFE = 52,
    POW_INT = 53,
    SQRT_SAFE = 54,
    RSQRT_SAFE = 55,
    EXPM1_SAFE = 56,
    LOG1P_SAFE = 57,
    CBRT_SAFE = 58,
    POW_FRAC = 59,
    LDEXP_PROXY = 60,
    LOGISTIC_GROWTH = 61,
    EXP_DECAY = 62,
    SIGMOID_FAST = 63,

    // --- 64-79: Linear Algebra ---
    MATMUL_PROXY = 64,
    DOT_PROXY = 65,
    OUTER_PROXY = 66,
    PROJECTION_PROXY = 67,
    BASIS_CHANGE_PROXY = 68,
    AFFINE_MAP_PROXY = 69,
    CROSS_PROXY = 70,
    TRACE_PROXY = 71,
    DET_PROXY_2X2 = 72,
    NORM_L1 = 73,
    NORM_LINF = 74,
    HADAMARD_PROD = 75,
    GIVENS_ROT_PROXY = 76,
    HOUSEHOLDER_PROXY = 77,
    QR_STEP_PROXY = 78,
    SVD_STEP_PROXY = 79,

    // --- 80-95: Cytograph / Graph ---
    GRAPH_AGG_SUM = 80,
    GRAPH_AGG_MEAN = 81,
    GRAPH_AGG_MAX = 82,
    GRAPH_DIFFUSE = 83,
    GRAPH_LAPLACIAN_STEP = 84,
    GRAPH_ATTENTION_WEIGHT = 85,
    GRAPH_MESSAGE_PASS = 86,
    GRAPH_EDGE_GATE = 87,
    GRAPH_CLUSTER_ASSIGN = 88,
    GRAPH_DEGREE_PROXY = 89,
    GRAPH_BETWEENNESS_PROXY = 90,
    GRAPH_PAGERANK_STEP = 91,
    GRAPH_SPECTRAL_GAP_PROXY = 92,
    GRAPH_TRIANGLE_COUNT_PROXY = 93,
    GRAPH_BIPARTITE_CHECK_PROXY = 94,
    GRAPH_COLORING_STEP = 95,

    // --- 96-111: Hyperdimensional Computing ---
    HD_BIND = 96,
    HD_BUNDLE = 97,
    HD_PERMUTE = 98,
    HD_UNBIND = 99,
    HD_SIMILARITY_HAMMING = 100,
    HD_SIMILARITY_COSINE_PROXY = 101,
    HD_CLEANUP_MEMORY_LOOKUP = 102,
    HD_ITEM_MEMORY_WRITE = 103,
    HD_ROLE_FILLER_BIND = 104,
    HD_SEQUENCE_ENCODE = 105,
    HD_THIN_PROXY = 106,
    HD_SEGMENT_ENCODE = 107,
    HD_LEVEL_ENCODE = 108,
    HD_THERMOMETER_CODE = 109,
    HD_RANDOM_PROJECT_PROXY = 110,
    HD_MAJORITY_VOTE = 111,

    // --- 112-127: Topology ---
    TOPO_NEIGHBOR_MASK = 112,
    TOPO_K_RING_EXPAND = 113,
    TOPO_BOUNDARY_DETECT = 114,
    TOPO_CONNECTED_COMPONENT_STEP = 115,
    TOPO_FLOW_STEP = 116,
    TOPO_TRANSPORT_MAP = 117,
    TOPO_CURVATURE_PROXY = 118,
    TOPO_HOMOLOGY_PROXY = 119,
    TOPO_EULER_CHAR_PROXY = 120,
    TOPO_MORSE_PROXY = 121,
    TOPO_PERSISTENCE_STEP = 122,
    TOPO_FILTRATION_VAL = 123,
    TOPO_BETTI_PROXY = 124,
    TOPO_SIMPLEX_STEP = 125,
    TOPO_CHAIN_MAP = 126,
    TOPO_COBOUNDARY = 127,

    // --- 128-143: Statistics ---
    STAT_MEAN_PROXY = 128,
    STAT_VAR_PROXY = 129,
    STAT_STD_PROXY = 130,
    STAT_NORMALIZE_L1 = 131,
    STAT_NORMALIZE_L2 = 132,
    CLAMP = 133,
    THRESHOLD_STEP = 134,
    STAT_MEDIAN_PROXY = 135,
    STAT_SKEW_PROXY = 136,
    STAT_KURTOSIS_PROXY = 137,
    STAT_ENTROPY_PROXY = 138,
    STAT_MUTUAL_INFO_PROXY = 139,
    STAT_ZSCORE_PROXY = 140,
    STAT_PERCENTILE_PROXY = 141,
    STAT_QUANTIZE_4 = 142,
    STAT_QUANTIZE_8 = 143,

    // --- 144-159: Temporal ---
    TEMPORAL_DELTA = 144,
    TEMPORAL_ACCUMULATE = 145,
    TEMPORAL_DECAY = 146,
    TEMPORAL_EMA_PROXY = 147,
    TEMPORAL_LAG_BLEND = 148,
    TEMPORAL_MOMENTUM = 149,
    TEMPORAL_SPRING = 150,
    TEMPORAL_DAMPED_WAVE = 151,
    TEMPORAL_INTEGRATOR = 152,
    TEMPORAL_DIFFERENTIATOR = 153,
    TEMPORAL_PID_STEP = 154,
    TEMPORAL_SAMPLE_HOLD = 155,
    TEMPORAL_RING_SHIFT = 156,
    TEMPORAL_HILBERT_PROXY = 157,
    TEMPORAL_PHASE_LOCK = 158,
    TEMPORAL_FREQ_DETECT = 159,

    // --- 160-175: Activation / Signal Processing ---
    ACT_RELU = 160,
    ACT_LEAKY_RELU = 161,
    ACT_SIGMOID = 162,
    ACT_SOFTSIGN = 163,
    ACT_SOFTPLUS = 164,
    ACT_GELU_APPROX = 165,
    SIG_LOW_PASS = 166,
    SIG_HIGH_PASS = 167,
    SIG_BAND_PASS = 168,
    SIG_NOTCH = 169,
    SIG_DOWNSAMPLE = 170,
    SIG_UPSAMPLE = 171,
    SIG_CONVOLVE_3 = 172,
    SIG_CORRELATE = 173,
    SIG_ENVELOPE = 174,
    SIG_WINDOW_HANN = 175,

    // --- 176-185: Information / Coding Theory ---
    INFO_ENTROPY_BIT = 176,
    INFO_HAMMING_DIST = 177,
    INFO_CRC4_PROXY = 178,
    INFO_PARITY_CHECK = 179,
    INFO_ERROR_CORRECT_PROXY = 180,
    INFO_COMPRESS_RLE_PROXY = 181,
    INFO_HASH_FOLD = 182,
    INFO_CHECKSUM_ADD = 183,
    INFO_SCRAMBLE = 184,
    INFO_DESCRAMBLE = 185,

    // --- 186-195: Logic / Set Operations ---
    LOGIC_NAND = 186,
    LOGIC_NOR = 187,
    LOGIC_XNOR = 188,
    LOGIC_IMPLICATION = 189,
    LOGIC_EQUIVALENCE = 190,
    LOGIC_MAJORITY3 = 191,
    LOGIC_MINORITY3 = 192,
    LOGIC_MUX = 193,
    LOGIC_DEMUX_LOW = 194,
    LOGIC_DEMUX_HIGH = 195,

    // --- 196-205: Geometric Transforms ---
    GEO_REFLECT_X = 196,
    GEO_REFLECT_Y = 197,
    GEO_ROTATE_90_PROXY = 198,
    GEO_ROTATE_180_PROXY = 199,
    GEO_SHEAR_PROXY = 200,
    GEO_SCALE_UP = 201,
    GEO_SCALE_DOWN = 202,
    GEO_TRANSLATE_WRAP = 203,
    GEO_POLAR_R_PROXY = 204,
    GEO_POLAR_THETA_PROXY = 205,

    // --- 206-215: Color / Image Processing ---
    COLOR_BRIGHTNESS = 206,
    COLOR_CONTRAST = 207,
    COLOR_INVERT = 208,
    COLOR_GAMMA_CORRECT = 209,
    COLOR_DITHER = 210,
    COLOR_POSTERIZE = 211,
    COLOR_SOLARIZE = 212,
    COLOR_SEPIA_PROXY = 213,
    COLOR_HUE_ROTATE_PROXY = 214,
    COLOR_SATURATE_PROXY = 215,

    // --- 216-225: Encoding / Transform ---
    ENCODE_UNARY = 216,
    ENCODE_ONE_HOT_POS = 217,
    ENCODE_DELTA = 218,
    ENCODE_BINARY_MIRROR = 219,
    ENCODE_ZIGZAG = 220,
    TRANSFORM_DCT_PROXY = 221,
    TRANSFORM_HAAR_PROXY = 222,
    TRANSFORM_WALSH_HADAMARD = 223,
    TRANSFORM_BUTTERFLY = 224,
    TRANSFORM_BIT_REVERSAL_ORDER = 225,

    // --- 226-235: Stochastic / Noise ---
    NOISE_LCG_STEP = 226,
    NOISE_XORSHIFT = 227,
    NOISE_LFSR_STEP = 228,
    NOISE_SALT_PEPPER = 229,
    NOISE_QUANTIZE = 230,
    NOISE_ROUND_NEAREST = 231,
    NOISE_FLOOR = 232,
    NOISE_CEIL = 233,
    NOISE_TRUNCATE = 234,
    NOISE_STOCHASTIC_ROUND = 235,

    // --- 236-239: Miscellaneous ---
    MISC_SWAP_WITH_PARAM = 236,
    MISC_CONDITIONAL_NEGATE = 237,
    MISC_BYTE_SELECT = 238,
    MISC_MIRROR = 239,

    // --- 240-242: Utility ---
    UTIL_FREEZE = 240,
    UTIL_UNFREEZE = 241,
    UTIL_COMPOSE_NEXT = 242,

    // --- 243-255: System / Meta ---
    META_ECHO_PARAM = 243,
    META_SELF_COMPOSE = 244,
    META_CONDITIONAL_SWAP = 245,
    META_FEEDBACK = 246,
    META_HEARTBEAT = 247,
    META_COUNTER_INC = 248,
    META_COUNTER_DEC = 249,
    META_FLAG_SET = 250,
    META_FLAG_CLEAR = 251,
    META_FLAG_TOGGLE = 252,
    META_REGISTER_LOAD = 253,
    META_REGISTER_STORE = 254,
    META_IDENTITY_FULL = 255
};

uint8_t apply_local_operation_code(OperatorCode code, uint8_t state, uint8_t param);
const std::array<const char*, 256>& get_operation_name_table();
bool is_defined_operation(OperatorCode code);
const std::array<OperationTraits, 256>& get_operation_traits_table();
const OperationTraits& get_operation_traits(OperatorCode code);
OperationContractStatus validate_operation_contract(OperatorCode code, uint8_t state, uint8_t param);

} // namespace ifay_ops
