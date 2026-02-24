use bigdecimal::BigDecimal;
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Zero};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::str::FromStr;
use std::sync::Arc;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum NumericError {
    #[error("dimension mismatch: {0}")]
    Dimension(String),
    #[error("mode mismatch: {0}")]
    Mode(String),
    #[error("parse error: {0}")]
    Parse(String),
    #[error("precision policy error: {0}")]
    Policy(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrecisionPolicySnapshot {
    pub base_precision_digits: u32,
    pub max_precision_digits: u32,
    pub hard_op_limit: u32,
    pub per_op_min_precision: HashMap<u16, u32>,
    pub per_trace_precision_override: HashMap<u64, u32>,
    pub last_effective_precision: u32,
    pub last_trace_id: u64,
    pub last_op_code: u16,
    pub last_estimated_ops: u32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum NumericMode {
    ExactRational,
    Decimal,
}

impl NumericMode {
    pub fn parse(mode: &str) -> Self {
        match mode.to_ascii_lowercase().as_str() {
            "decimal" | "ap-decimal" | "ap_float" | "ap-float" => NumericMode::Decimal,
            _ => NumericMode::ExactRational,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum ApScalar {
    Rational(BigRational),
    Decimal(BigDecimal),
}

impl ApScalar {
    pub fn zero_for(mode: NumericMode) -> Self {
        match mode {
            NumericMode::ExactRational => ApScalar::Rational(BigRational::zero()),
            NumericMode::Decimal => ApScalar::Decimal(BigDecimal::zero()),
        }
    }

    pub fn one_for(mode: NumericMode) -> Self {
        match mode {
            NumericMode::ExactRational => ApScalar::Rational(BigRational::one()),
            NumericMode::Decimal => ApScalar::Decimal(BigDecimal::one()),
        }
    }

    pub fn from_i64(mode: NumericMode, value: i64) -> Self {
        match mode {
            NumericMode::ExactRational => ApScalar::Rational(BigRational::from_integer(BigInt::from(value))),
            NumericMode::Decimal => ApScalar::Decimal(BigDecimal::from(value)),
        }
    }

    pub fn from_str_decimal(value: &str) -> Result<Self, NumericError> {
        let parsed = BigDecimal::from_str(value).map_err(|e| NumericError::Parse(e.to_string()))?;
        Ok(ApScalar::Decimal(parsed))
    }

    pub fn add(&self, other: &ApScalar) -> Result<ApScalar, NumericError> {
        match (self, other) {
            (ApScalar::Rational(a), ApScalar::Rational(b)) => Ok(ApScalar::Rational(a + b)),
            (ApScalar::Decimal(a), ApScalar::Decimal(b)) => Ok(ApScalar::Decimal(a + b)),
            _ => Err(NumericError::Mode("cannot add mixed scalar variants".to_string())),
        }
    }

    pub fn mul(&self, other: &ApScalar) -> Result<ApScalar, NumericError> {
        match (self, other) {
            (ApScalar::Rational(a), ApScalar::Rational(b)) => Ok(ApScalar::Rational(a * b)),
            (ApScalar::Decimal(a), ApScalar::Decimal(b)) => Ok(ApScalar::Decimal(a * b)),
            _ => Err(NumericError::Mode("cannot multiply mixed scalar variants".to_string())),
        }
    }

    pub fn ge(&self, other: &ApScalar) -> Result<bool, NumericError> {
        match (self, other) {
            (ApScalar::Rational(a), ApScalar::Rational(b)) => Ok(a >= b),
            (ApScalar::Decimal(a), ApScalar::Decimal(b)) => Ok(a >= b),
            _ => Err(NumericError::Mode("cannot compare mixed scalar variants".to_string())),
        }
    }

    pub fn mode(&self) -> NumericMode {
        match self {
            ApScalar::Rational(_) => NumericMode::ExactRational,
            ApScalar::Decimal(_) => NumericMode::Decimal,
        }
    }

    pub fn to_readable_string(&self) -> String {
        match self {
            ApScalar::Rational(v) => format!("{}/{}", v.numer(), v.denom()),
            ApScalar::Decimal(v) => v.to_string(),
        }
    }

}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DenseMatrix {
    pub rows: usize,
    pub cols: usize,
    pub mode: NumericMode,
    pub data: Vec<ApScalar>,
}

impl DenseMatrix {
    pub fn new(rows: usize, cols: usize, mode: NumericMode, data: Vec<ApScalar>) -> Result<Self, NumericError> {
        if data.len() != rows * cols {
            return Err(NumericError::Dimension(format!(
                "expected {} values got {}",
                rows * cols,
                data.len()
            )));
        }
        if data.iter().any(|x| x.mode() != mode) {
            return Err(NumericError::Mode("matrix data contains mixed scalar modes".to_string()));
        }
        Ok(Self { rows, cols, mode, data })
    }

    pub fn zeros(rows: usize, cols: usize, mode: NumericMode) -> Result<Self, NumericError> {
        Self::new(
            rows,
            cols,
            mode,
            vec![ApScalar::zero_for(mode); rows * cols],
        )
    }

    #[inline]
    pub fn get(&self, r: usize, c: usize) -> &ApScalar {
        &self.data[r * self.cols + c]
    }

    #[inline]
    pub fn set(&mut self, r: usize, c: usize, v: ApScalar) {
        self.data[r * self.cols + c] = v;
    }
}

#[derive(Clone)]
pub struct NumericEngine {
    tile_size: usize,
    mode: NumericMode,
    decimal_scale: i64,
    max_precision_digits: Arc<RwLock<u32>>,
    hard_op_limit: Arc<RwLock<u32>>,
    per_op_min_precision: Arc<RwLock<HashMap<u16, u32>>>,
    per_trace_precision_override: Arc<RwLock<HashMap<u64, u32>>>,
    last_effective_precision: Arc<RwLock<u32>>,
    last_trace_id: Arc<RwLock<u64>>,
    last_op_code: Arc<RwLock<u16>>,
    last_estimated_ops: Arc<RwLock<u32>>,
}

impl NumericEngine {
    pub fn new(tile_size: usize, mode: NumericMode, precision_digits: u32) -> Self {
        let base = precision_digits.clamp(8, 2048);
        Self {
            tile_size: tile_size.max(8),
            mode,
            decimal_scale: base as i64,
            max_precision_digits: Arc::new(RwLock::new(base.min(4096))),
            hard_op_limit: Arc::new(RwLock::new(5_000_000)),
            per_op_min_precision: Arc::new(RwLock::new(HashMap::new())),
            per_trace_precision_override: Arc::new(RwLock::new(HashMap::new())),
            last_effective_precision: Arc::new(RwLock::new(base)),
            last_trace_id: Arc::new(RwLock::new(0)),
            last_op_code: Arc::new(RwLock::new(0)),
            last_estimated_ops: Arc::new(RwLock::new(0)),
        }
    }

    pub fn configure_precision_policy(&self, max_precision_digits: u32, hard_op_limit: u32) {
        *self.max_precision_digits.write() = max_precision_digits.clamp(self.precision_digits(), 4096);
        *self.hard_op_limit.write() = hard_op_limit.max(1_000);
    }

    pub fn set_trace_precision_override(&self, trace_id: u64, precision_digits: u32) {
        self.per_trace_precision_override
            .write()
            .insert(trace_id, precision_digits.clamp(self.precision_digits(), 4096));
    }

    pub fn set_op_min_precision(&self, op_code: u16, precision_digits: u32) {
        self.per_op_min_precision
            .write()
            .insert(op_code, precision_digits.clamp(self.precision_digits(), 4096));
    }

    pub fn set_hard_op_limit(&self, hard_op_limit: u32) {
        *self.hard_op_limit.write() = hard_op_limit.max(1_000);
    }

    pub fn resolve_precision(
        &self,
        trace_id: u64,
        op_code: u16,
        estimated_ops: u32,
    ) -> Result<u32, NumericError> {
        let hard_limit = *self.hard_op_limit.read();
        if estimated_ops > hard_limit {
            return Err(NumericError::Policy(format!(
                "estimated ops {} exceeds hard limit {}",
                estimated_ops, hard_limit
            )));
        }

        let base = self.precision_digits();
        let escalation = (estimated_ops / 64).min(1024);
        let mut effective = base.saturating_add(escalation);

        if let Some(op_floor) = self.per_op_min_precision.read().get(&op_code).copied() {
            effective = effective.max(op_floor);
        }
        if let Some(trace_override) = self
            .per_trace_precision_override
            .read()
            .get(&trace_id)
            .copied()
        {
            effective = effective.max(trace_override);
        }

        effective = effective.min(*self.max_precision_digits.read());

        *self.last_effective_precision.write() = effective;
        *self.last_trace_id.write() = trace_id;
        *self.last_op_code.write() = op_code;
        *self.last_estimated_ops.write() = estimated_ops;

        Ok(effective)
    }

    pub fn precision_policy_snapshot(&self) -> PrecisionPolicySnapshot {
        PrecisionPolicySnapshot {
            base_precision_digits: self.precision_digits(),
            max_precision_digits: *self.max_precision_digits.read(),
            hard_op_limit: *self.hard_op_limit.read(),
            per_op_min_precision: self.per_op_min_precision.read().clone(),
            per_trace_precision_override: self.per_trace_precision_override.read().clone(),
            last_effective_precision: *self.last_effective_precision.read(),
            last_trace_id: *self.last_trace_id.read(),
            last_op_code: *self.last_op_code.read(),
            last_estimated_ops: *self.last_estimated_ops.read(),
        }
    }

    pub fn matmul_high_precision(
        &self,
        left: &DenseMatrix,
        right: &DenseMatrix,
    ) -> Result<DenseMatrix, NumericError> {
        if left.cols != right.rows {
            return Err(NumericError::Dimension(format!(
                "left cols {} != right rows {}",
                left.cols, right.rows
            )));
        }

        if left.mode != self.mode || right.mode != self.mode {
            return Err(NumericError::Mode("matrix mode does not match engine mode".to_string()));
        }

        let mut out = DenseMatrix::zeros(left.rows, right.cols, self.mode)?;
        let tile = self.tile_size;

        for i0 in (0..left.rows).step_by(tile) {
            for k0 in (0..left.cols).step_by(tile) {
                for j0 in (0..right.cols).step_by(tile) {
                    let i_max = (i0 + tile).min(left.rows);
                    let k_max = (k0 + tile).min(left.cols);
                    let j_max = (j0 + tile).min(right.cols);

                    for i in i0..i_max {
                        for j in j0..j_max {
                            let mut sum = out.get(i, j).clone();
                            for k in k0..k_max {
                                let prod = left.get(i, k).mul(right.get(k, j))?;
                                sum = sum.add(&prod)?;
                            }
                            out.set(i, j, sum);
                        }
                    }
                }
            }
        }

        Ok(out)
    }

    pub fn vector_dot_high_precision(&self, a: &[ApScalar], b: &[ApScalar]) -> Result<ApScalar, NumericError> {
        if a.len() != b.len() {
            return Err(NumericError::Dimension(format!(
                "dot dimensions {} != {}",
                a.len(),
                b.len()
            )));
        }
        if a.iter().any(|x| x.mode() != self.mode) || b.iter().any(|x| x.mode() != self.mode) {
            return Err(NumericError::Mode("vector mode does not match engine mode".to_string()));
        }

        let mut sum = ApScalar::zero_for(self.mode);
        for idx in 0..a.len() {
            let prod = a[idx].mul(&b[idx])?;
            sum = sum.add(&prod)?;
        }
        Ok(sum)
    }

    pub fn lift_state_to_vector(&self, state: u8, scale: ApScalar) -> Vec<ApScalar> {
        (0..8)
            .map(|i| {
                if ((state >> i) & 1) == 1 {
                    scale.clone()
                } else {
                    ApScalar::zero_for(self.mode)
                }
            })
            .collect()
    }

    pub fn project_vector_to_state(&self, vec: &[ApScalar], threshold: ApScalar) -> Result<u8, NumericError> {
        if vec.iter().any(|x| x.mode() != self.mode) || threshold.mode() != self.mode {
            return Err(NumericError::Mode("vector mode does not match engine mode".to_string()));
        }

        let mut state = 0u8;
        for (i, value) in vec.iter().take(8).enumerate() {
            if value.ge(&threshold)? {
                state |= 1 << i;
            }
        }
        Ok(state)
    }

    pub fn lift_states_to_matrix(&self, states: &[u8]) -> DenseMatrix {
        let rows = states.len();
        let cols = 8;
        let mut data = vec![ApScalar::zero_for(self.mode); rows * cols];
        let scale = match self.mode {
            NumericMode::ExactRational => ApScalar::one_for(self.mode),
            NumericMode::Decimal => ApScalar::Decimal(BigDecimal::new(BigInt::from(1), self.decimal_scale)),
        };
        for (r, state) in states.iter().enumerate() {
            let v = self.lift_state_to_vector(*state, scale.clone());
            for c in 0..cols {
                data[r * cols + c] = v[c].clone();
            }
        }
        DenseMatrix {
            rows,
            cols,
            mode: self.mode,
            data,
        }
    }

    pub fn tile_size(&self) -> usize {
        self.tile_size
    }

    pub fn mode(&self) -> NumericMode {
        self.mode
    }

    pub fn precision_digits(&self) -> u32 {
        self.decimal_scale as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_rational_dot_is_exact() {
        let engine = NumericEngine::new(8, NumericMode::ExactRational, 128);
        let one_third = ApScalar::Rational(BigRational::new(BigInt::from(1), BigInt::from(3)));
        let one = ApScalar::Rational(BigRational::from_integer(BigInt::from(1)));

        let a = vec![one_third.clone(), one_third.clone(), one_third.clone()];
        let b = vec![one.clone(), one.clone(), one.clone()];
        let dot = engine
            .vector_dot_high_precision(&a, &b)
            .expect("dot should compute");

        assert_eq!(dot, one);
    }

    #[test]
    fn decimal_matmul_runs_in_decimal_mode() {
        let engine = NumericEngine::new(8, NumericMode::Decimal, 64);
        let mode = NumericMode::Decimal;

        let left = DenseMatrix::new(
            1,
            2,
            mode,
            vec![
                ApScalar::Decimal(BigDecimal::from(2)),
                ApScalar::Decimal(BigDecimal::from(3)),
            ],
        )
        .expect("left matrix");
        let right = DenseMatrix::new(
            2,
            1,
            mode,
            vec![
                ApScalar::Decimal(BigDecimal::from(4)),
                ApScalar::Decimal(BigDecimal::from(5)),
            ],
        )
        .expect("right matrix");

        let out = engine
            .matmul_high_precision(&left, &right)
            .expect("matmul should compute");

        assert_eq!(out.rows, 1);
        assert_eq!(out.cols, 1);
        assert_eq!(out.mode, NumericMode::Decimal);
        assert_eq!(out.data[0], ApScalar::Decimal(BigDecimal::from(23)));
    }
}
