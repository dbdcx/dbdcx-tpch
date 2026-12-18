//! Compare the table functions through `dbdcx-driver` with tpchgen’s dbgen-format output.

use std::fmt::Display;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use dbdcx::arrow_array::cast::AsArray;
use dbdcx::arrow_array::types::{Date32Type, Decimal128Type, Int32Type, Int64Type};
use dbdcx::arrow_array::{Array, ArrayRef, Decimal128Array, Int32Array};
use dbdcx::arrow_schema::{DataType, Field, Schema};
use dbdcx_driver::{Argument, Call, Extension, Kind, Output, Result, Session};
use tpchgen::dates::{MIN_GENERATE_DATE, TOTAL_DATE_RANGE, TPCHDate};
use tpchgen::generators::{
    CustomerGenerator, LineItemGenerator, NationGenerator, OrderGenerator, PartGenerator, PartSuppGenerator,
    RegionGenerator, SupplierGenerator,
};

/// Reuse the four instances across tests. Each builds a 300 MiB cache of comment text.
fn generate(mut call: Call) -> Result<Output> {
    static SESSION: LazyLock<Mutex<Session>> = LazyLock::new(|| {
        let path = std::env::var_os("TPCH_WASM").expect("TPCH_WASM is set by bazel test");
        Mutex::new(Extension::load_file(path).unwrap().session(4).unwrap())
    });
    call.parallelism = 64;
    SESSION.lock().unwrap_or_else(PoisonError::into_inner).run(&call, &())
}

fn run(function: &str, arguments: Vec<Argument>) -> Result<Output> {
    let mut call = Call::new(Kind::Table, function);
    call.arguments = arguments;
    generate(call)
}

/// The lines of the outputs in the format of dbgen, sorted.
fn lines(run: &Output) -> Vec<String> {
    let mut lines = vec![];
    for batch in run.batches().unwrap() {
        for row in 0..batch.num_rows() {
            let values = batch.schema_ref().fields().iter().zip(batch.columns());
            let values = values.map(|(field, column)| value(field.name(), column, row));
            lines.push(values.collect::<Vec<_>>().join("|") + "|");
        }
    }
    lines.sort_unstable();
    lines
}

fn value(name: &str, column: &ArrayRef, row: usize) -> String {
    match column.data_type() {
        DataType::Int32 => column.as_primitive::<Int32Type>().value(row).to_string(),
        DataType::Int64 => column.as_primitive::<Int64Type>().value(row).to_string(),
        DataType::Utf8 => column.as_string::<i32>().value(row).to_owned(),
        DataType::Date32 => {
            // 1992-01-01 is the first date of dbgen
            let days = column.as_primitive::<Date32Type>().value(row) - 8035;
            assert!((0..TOTAL_DATE_RANGE).contains(&days));
            TPCHDate::new(MIN_GENERATE_DATE + days).to_string()
        }
        DataType::Decimal128(15, 2) => {
            let text = column.as_primitive::<Decimal128Type>().value_as_string(row);
            // dbgen writes quantities without decimals
            match name {
                "l_quantity" => text.strip_suffix(".00").expect("an integer").to_owned(),
                _ => text,
            }
        }
        other => panic!("{name} is {other}"),
    }
}

fn expected(rows: impl Iterator<Item = impl Display>) -> Vec<String> {
    let mut lines: Vec<_> = rows.map(|row| row.to_string()).collect();
    lines.sort_unstable();
    lines
}

#[track_caller]
fn assert_lines(actual: &[String], expected: &[String]) {
    assert_eq!(actual.len(), expected.len(), "the number of rows");
    for (actual, expected) in actual.iter().zip(expected) {
        assert_eq!(actual, expected);
    }
}

/// The rows of every table, in one part.
fn tables(sf: f64) -> [(&'static str, Vec<String>); 8] {
    [
        ("tpch_customer", expected(CustomerGenerator::new(sf, 1, 1).iter())),
        ("tpch_lineitem", expected(LineItemGenerator::new(sf, 1, 1).iter())),
        ("tpch_nation", expected(NationGenerator::new(sf, 1, 1).iter())),
        ("tpch_orders", expected(OrderGenerator::new(sf, 1, 1).iter())),
        ("tpch_part", expected(PartGenerator::new(sf, 1, 1).iter())),
        ("tpch_partsupp", expected(PartSuppGenerator::new(sf, 1, 1).iter())),
        ("tpch_region", expected(RegionGenerator::new(sf, 1, 1).iter())),
        ("tpch_supplier", expected(SupplierGenerator::new(sf, 1, 1).iter())),
    ]
}

#[test]
fn generates_the_rows_of_dbgen() {
    // 0.1 has several tasks for the larger tables
    for sf in [0.001, 0.1] {
        for (function, expected) in tables(sf) {
            let run = run(function, vec![Argument::Float(sf)]).unwrap();
            assert_lines(&lines(&run), &expected);
            let progress = run.progress();
            assert_eq!(progress, expected.len() as u64, "the progress of {function}");
        }
    }
}

#[test]
fn the_steps_generate_every_row_once() {
    for (function, expected) in tables(0.01) {
        let mut all = vec![];
        for step in 0..3 {
            let arguments = vec![Argument::Float(0.01), Argument::Integer(3), Argument::Integer(step)];
            all.extend(lines(&run(function, arguments).unwrap()));
        }
        all.sort_unstable();
        assert_lines(&all, &expected);
    }
}

#[test]
fn describes_the_columns() {
    let run = run("tpch_orders", vec![Argument::Float(0.001)]).unwrap();
    let columns = [
        ("o_orderkey", DataType::Int64),
        ("o_custkey", DataType::Int64),
        ("o_orderstatus", DataType::Utf8),
        ("o_totalprice", DataType::Decimal128(15, 2)),
        ("o_orderdate", DataType::Date32),
        ("o_orderpriority", DataType::Utf8),
        ("o_clerk", DataType::Utf8),
        ("o_shippriority", DataType::Int32),
        ("o_comment", DataType::Utf8),
    ];
    let columns = columns.map(|(name, data_type)| Field::new(name, data_type, false));
    let schema = Schema::new(columns.to_vec());
    let names: Vec<_> = schema.fields().iter().map(|field| field.name().clone()).collect();
    assert_eq!(run.columns(), names);
    let outputs = run.batches().unwrap();
    assert!(!outputs.is_empty());
    for output in outputs {
        assert_eq!(*output.schema(), schema);
    }
}

#[test]
fn scale_factor_0_has_no_rows() {
    for function in ["tpch_lineitem", "tpch_region"] {
        assert!(
            run(function, vec![Argument::Integer(0)])
                .unwrap()
                .run
                .outputs
                .is_empty()
        );
    }
}

#[test]
fn reads_the_arguments_of_a_sql_call() {
    // tpch_supplier(0.01, 2, 1): the host converts the Numeric to a Double
    let sf = Decimal128Array::from(vec![1]).with_precision_and_scale(3, 2).unwrap();
    let mut call = Call::new(Kind::Table, "tpch_supplier");
    call.arguments = vec![
        Argument::Constant(Arc::new(sf)),
        Argument::Constant(Arc::new(Int32Array::from(vec![2]))),
        Argument::Constant(Arc::new(Int32Array::from(vec![1]))),
    ];
    let run = generate(call).unwrap();
    assert_lines(&lines(&run), &expected(SupplierGenerator::new(0.01, 2, 2).iter()));
}

#[test]
fn reports_invalid_arguments() {
    use Argument::{Float, Integer, Null, Text};
    for (arguments, message) in [
        (vec![], "sf, is missing"),
        (vec![Null], "argument 1 must be a number that is not NULL"),
        (vec![Integer(-1)], "sf is -1"),
        (vec![Integer(1), Integer(4)], "children also needs step"),
        (vec![Integer(1), Null, Integer(0)], "step also needs children"),
        (vec![Integer(1), Integer(4), Integer(4)], "step is 4"),
        // The host does not convert other types
        (vec![Text("1".into())], "sf, is Utf8 and not Float64"),
        (
            vec![Integer(1), Float(4.0), Integer(0)],
            "children, is Float64 and not Int32",
        ),
    ] {
        let error = run("tpch_nation", arguments).unwrap_err().0;
        assert!(error.contains(message), "{error}");
    }
}
