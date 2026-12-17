//! The arguments of the table functions: those of `dbgen` in DuckDB that are about the rows.

use dbdcx::Error;
use dbdcx::arrow_array::cast::AsArray;
use dbdcx::arrow_array::types::{Decimal128Type, Float32Type, Float64Type, Int16Type, Int32Type, Int64Type};
use dbdcx::arrow_array::{Array, ArrayRef};
use dbdcx::arrow_schema::DataType;
use dbdcx::functions::{Metadata, read_batch};
use dbdcx::schemas::functions::ArgumentSource;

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
    pub fn new(metadata: &Metadata) -> Result<Self, Error> {
        let count = metadata.root().arguments().map_or(0, |arguments| arguments.len());
        let mut values = (0..count)
            .map(|position| number(metadata, position))
            .collect::<Result<Vec<_>, _>>()?;
        // Optional parameters that the call left out are NULL
        while values.last() == Some(&None) {
            values.pop();
        }
        let values = values
            .into_iter()
            .enumerate()
            .map(|(position, value)| {
                value.ok_or_else(|| Error::new(format!("argument {} must be a number that is not NULL", position + 1)))
            })
            .collect::<Result<Vec<_>, _>>()?;
        Self::from_values(&values)
    }

    fn from_values(values: &[f64]) -> Result<Self, Error> {
        let (scale_factor, children, step) = match *values {
            [scale_factor] => (scale_factor, 1.0, 0.0),
            [scale_factor, children, step] => (scale_factor, children, step),
            [_, _] => return Err(Error::new("children also needs step, the part to generate")),
            _ => return Err(Error::new("the arguments are sf, or sf, children and step")),
        };
        if scale_factor != 0.0 && !(MIN_SCALE_FACTOR..=MAX_SCALE_FACTOR).contains(&scale_factor) {
            return Err(Error::new(format!(
                "sf is {scale_factor} instead of 0 or a number from {MIN_SCALE_FACTOR} to {MAX_SCALE_FACTOR}"
            )));
        }
        if children.fract() != 0.0 || !(1.0..=f64::from(i32::MAX)).contains(&children) {
            return Err(Error::new(format!(
                "children is {children} instead of a positive integer"
            )));
        }
        if step.fract() != 0.0 || !(0.0..children).contains(&step) {
            return Err(Error::new(format!(
                "step is {step} instead of an integer from 0 to children - 1"
            )));
        }
        Ok(Self {
            scale_factor,
            children: children as i32,
            step: step as i32,
        })
    }
}

/// The value of the argument at this position of the call, None if it is NULL. SQL has several types for numbers, e.g.
/// `0.1` is a Numeric.
fn number(metadata: &Metadata, position: usize) -> Result<Option<f64>, Error> {
    let invalid = |problem: &str| Error::new(format!("argument {} {problem}", position + 1));
    let arguments = metadata.root().arguments().unwrap_or_default();
    let argument = arguments
        .get(position)
        .data_as_scalar_argument()
        .ok_or_else(|| invalid("is not a scalar"))?;
    if argument.source() != ArgumentSource::Metadata || !argument.value_available() {
        return Err(invalid("must be known when the query is planned"));
    }
    let values = metadata.root().scalar_arguments();
    let values = read_batch(values.ok_or_else(|| invalid("has no value"))?.bytes())?;
    let column = values
        .columns()
        .get(argument.field() as usize)
        .ok_or_else(|| invalid("has no value"))?;
    if column.is_empty() || column.is_null(0) {
        return Ok(None);
    }
    first_number(column)
        .map(Some)
        .ok_or_else(|| invalid("must be a number"))
}

/// The first value of a column as a number; strings are parsed.
fn first_number(column: &ArrayRef) -> Option<f64> {
    if column.is_empty() || column.is_null(0) {
        return None;
    }
    match column.data_type() {
        DataType::Int16 => Some(column.as_primitive::<Int16Type>().value(0).into()),
        DataType::Int32 => Some(column.as_primitive::<Int32Type>().value(0).into()),
        DataType::Int64 => Some(column.as_primitive::<Int64Type>().value(0) as f64),
        // Through text: the nearest Double of 0.1 is not that of 0.1 as a Float
        DataType::Float32 => column.as_primitive::<Float32Type>().value(0).to_string().parse().ok(),
        DataType::Float64 => Some(column.as_primitive::<Float64Type>().value(0)),
        DataType::Decimal128(..) => column.as_primitive::<Decimal128Type>().value_as_string(0).parse().ok(),
        DataType::Utf8 => column.as_string::<i32>().value(0).trim().parse().ok(),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use dbdcx::arrow_array::{
        BooleanArray, Decimal128Array, Float32Array, Float64Array, Int16Array, Int32Array, Int64Array, StringArray,
    };

    use super::*;

    #[test]
    fn reads_the_number_types_of_sql() {
        let decimal = |value, scale| {
            Decimal128Array::from(vec![value])
                .with_precision_and_scale(10, scale)
                .unwrap()
        };
        let numbers: [(ArrayRef, f64); 8] = [
            (Arc::new(Int16Array::from(vec![10])), 10.0),
            (Arc::new(Int32Array::from(vec![10])), 10.0),
            (Arc::new(Int64Array::from(vec![10])), 10.0),
            (Arc::new(Float32Array::from(vec![0.1])), 0.1),
            (Arc::new(Float64Array::from(vec![0.1])), 0.1),
            (Arc::new(decimal(1, 1)), 0.1),
            (Arc::new(decimal(10, 0)), 10.0),
            (Arc::new(StringArray::from(vec!["0.1"])), 0.1),
        ];
        for (column, number) in numbers {
            assert_eq!(first_number(&column), Some(number), "{}", column.data_type());
        }
        let others: [ArrayRef; 3] = [
            Arc::new(Int32Array::from(vec![None])),
            Arc::new(StringArray::from(vec!["one"])),
            Arc::new(BooleanArray::from(vec![true])),
        ];
        for column in others {
            assert_eq!(first_number(&column), None, "{}", column.data_type());
        }
    }

    #[test]
    fn checks_the_values() {
        let arguments = |scale_factor, children, step| Arguments {
            scale_factor,
            children,
            step,
        };
        assert_eq!(Arguments::from_values(&[0.0]).unwrap(), arguments(0.0, 1, 0));
        assert_eq!(
            Arguments::from_values(&[10.0, 4.0, 3.0]).unwrap(),
            arguments(10.0, 4, 3)
        );
        for invalid in [
            &[][..],
            &[1.0, 4.0],
            &[1.0, 4.0, 0.0, 0.0],
            &[-1.0],
            &[0.0001],
            &[1e6],
            &[f64::NAN],
            &[f64::INFINITY],
            &[1.0, 0.0, 0.0],
            &[1.0, 1.5, 0.0],
            &[1.0, 1e10, 0.0],
            &[1.0, f64::NAN, 0.0],
            &[1.0, 4.0, 4.0],
            &[1.0, 4.0, -1.0],
            &[1.0, 4.0, 0.5],
        ] {
            assert!(Arguments::from_values(invalid).is_err(), "{invalid:?}");
        }
    }
}
