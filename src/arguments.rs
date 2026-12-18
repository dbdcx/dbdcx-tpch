//! The arguments of the table functions: those of `dbgen` in DuckDB that are about the rows.

use dbdcx::Error;
use dbdcx::functions::Metadata;

/// Below, tables have so few rows that the keys of tpchgen are not valid
const MIN_SCALE_FACTOR: f64 = 0.001;
/// The largest one of the specification
const MAX_SCALE_FACTOR: f64 = 100_000.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arguments {
    /// 0 for tables without rows
    pub scale_factor: f64,
    /// Into how many parts the table is divided
    pub children: i32,
    /// The part to generate, from 0
    pub step: i32,
}

impl Arguments {
    /// The arguments in the types of the parameters: sf a double, children and step integers, NULL if the call left them
    /// out.
    pub fn new(metadata: &Metadata) -> Result<Self, Error> {
        Self::from_values(
            metadata.float_argument(0)?,
            metadata.optional_integer_argument(1)?,
            metadata.optional_integer_argument(2)?,
        )
    }

    fn from_values(scale_factor: f64, children: Option<i64>, step: Option<i64>) -> Result<Self, Error> {
        let (children, step) = match (children, step) {
            (None, None) => (1, 0),
            (Some(children), Some(step)) => (children, step),
            (Some(_), None) => return Err(Error::new("children also needs step, the part to generate")),
            (None, Some(_)) => return Err(Error::new("step also needs children, the number of parts")),
        };
        if scale_factor != 0.0 && !(MIN_SCALE_FACTOR..=MAX_SCALE_FACTOR).contains(&scale_factor) {
            return Err(Error::new(format!(
                "sf is {scale_factor} instead of 0 or a number from {MIN_SCALE_FACTOR} to {MAX_SCALE_FACTOR}"
            )));
        }
        let children = i32::try_from(children)
            .ok()
            .filter(|&children| children >= 1)
            .ok_or_else(|| Error::new(format!("children is {children} instead of a positive integer")))?;
        let step = i32::try_from(step)
            .ok()
            .filter(|step| (0..children).contains(step))
            .ok_or_else(|| Error::new(format!("step is {step} instead of an integer from 0 to children - 1")))?;
        Ok(Self {
            scale_factor,
            children,
            step,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_the_values() {
        let arguments = |scale_factor, children, step| Arguments {
            scale_factor,
            children,
            step,
        };
        assert_eq!(Arguments::from_values(0.0, None, None).unwrap(), arguments(0.0, 1, 0));
        assert_eq!(
            Arguments::from_values(10.0, Some(4), Some(3)).unwrap(),
            arguments(10.0, 4, 3)
        );
        for (scale_factor, children, step) in [
            (1.0, Some(4), None),
            (1.0, None, Some(0)),
            (-1.0, None, None),
            (0.0001, None, None),
            (1e6, None, None),
            (f64::NAN, None, None),
            (f64::INFINITY, None, None),
            (1.0, Some(0), Some(0)),
            (1.0, Some(-1), Some(0)),
            (1.0, Some(1 << 40), Some(0)),
            (1.0, Some(4), Some(4)),
            (1.0, Some(4), Some(-1)),
        ] {
            assert!(
                Arguments::from_values(scale_factor, children, step).is_err(),
                "{scale_factor} {children:?} {step:?}"
            );
        }
    }
}
