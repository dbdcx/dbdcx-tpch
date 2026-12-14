//! The table functions on the native test host of the SDK, compared with the text output of tpchgen, which is that of
//! dbgen.

use std::fmt::Display;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use dbdcx::arrow_array::cast::AsArray;
use dbdcx::arrow_array::types::{Date32Type, Decimal128Type, Int32Type, Int64Type};
use dbdcx::arrow_array::{Array, ArrayRef, Decimal128Array, Int32Array, RecordBatch};
use dbdcx::arrow_ipc::reader::StreamReader;
use dbdcx::arrow_ipc::writer::StreamWriter;
use dbdcx::arrow_schema::{DataType, Field, Schema};
use dbdcx::schemas::functions::root_as_metadata;
use dbdcx_test_core::functions::table_metadata;
use dbdcx_test_core::scheduler::{Options, Run};
use dbdcx_test_core::{HttpRequest, HttpResponse, Result, Transport};
use dbdcx_test_native::Runtime;
use dbdcx_test_native::pool::Pool;
use tpchgen::dates::{MIN_GENERATE_DATE, TOTAL_DATE_RANGE, TPCHDate};
use tpchgen::generators::{
    CustomerGenerator, LineItemGenerator, NationGenerator, OrderGenerator, PartGenerator, PartSuppGenerator,
    RegionGenerator, SupplierGenerator,
};

struct NoRequests;

impl Transport for NoRequests {
    fn send(&self, request: HttpRequest) -> Pin<Box<dyn Future<Output = HttpResponse>>> {
        panic!("a request to {}", request.url)
    }
}

/// The runtime is shared by the tests, one after the other: each would generate the text of the comments again.
fn run_metadata(metadata: &[u8]) -> Result<Run> {
    static POOL: LazyLock<Mutex<Pool<'static>>> = LazyLock::new(|| {
        let path = std::env::var_os("TPCH_WASM").expect("TPCH_WASM is set by bazel test");
        let runtime = Runtime::load(&std::fs::read(path).unwrap()).unwrap();
        Mutex::new(Pool::new(Box::leak(Box::new(runtime)), 3).unwrap())
    });
    let options = Options {
        parallelism: 64,
        ..Options::default()
    };
    let pool = POOL.lock().unwrap_or_else(PoisonError::into_inner);
    pool.run(&NoRequests, metadata, &options)
}

fn run(function: &str, arguments: &[&str]) -> Result<Run> {
    run_metadata(&table_metadata(function, arguments, &[], &[])?)
}

fn outputs(run: &Run) -> Vec<RecordBatch> {
    let read = |output: &Vec<u8>| StreamReader::try_new(output.as_slice(), None).unwrap().next().unwrap();
    run.outputs.iter().map(|output| read(output).unwrap()).collect()
}

/// The lines of the outputs in the format of dbgen, sorted.
fn lines(run: &Run) -> Vec<String> {
    let mut lines = vec![];
    for batch in outputs(run) {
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
    for (sf, text) in [(0.001, "0.001"), (0.1, "0.1")] {
        for (function, expected) in tables(sf) {
            let run = run(function, &[text]).unwrap();
            assert_lines(&lines(&run), &expected);
            let progress: u64 = run.reports.iter().map(|report| report.progress).sum();
            assert_eq!(progress, expected.len() as u64, "the progress of {function}");
        }
    }
}

#[test]
fn the_steps_generate_every_row_once() {
    for (function, expected) in tables(0.01) {
        let mut all = vec![];
        for step in 0..3 {
            all.extend(lines(&run(function, &["0.01", "3", &step.to_string()]).unwrap()));
        }
        all.sort_unstable();
        assert_lines(&all, &expected);
    }
}

#[test]
fn describes_the_columns() {
    let run = run("tpch_orders", &["0.001"]).unwrap();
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
    assert_eq!(run.description.columns, names);
    let outputs = outputs(&run);
    assert!(!outputs.is_empty());
    for output in outputs {
        assert_eq!(*output.schema(), schema);
    }
}

#[test]
fn scale_factor_0_has_no_rows() {
    for function in ["tpch_lineitem", "tpch_region"] {
        assert_eq!(run(function, &["0"]).unwrap().outputs.len(), 0);
    }
}

#[test]
fn reads_the_arguments_of_a_sql_call() {
    // tpch_supplier(0.01, 2, 1)
    let sf = Decimal128Array::from(vec![1]).with_precision_and_scale(3, 2).unwrap();
    let values: [ArrayRef; 3] = [
        Arc::new(sf),
        Arc::new(Int32Array::from(vec![2])),
        Arc::new(Int32Array::from(vec![1])),
    ];
    let fields = values
        .iter()
        .map(|value| Field::new("argument", value.data_type().clone(), true));
    let schema = Arc::new(Schema::new(fields.collect::<Vec<_>>()));
    let mut writer = StreamWriter::try_new(vec![], &schema).unwrap();
    writer
        .write(&RecordBatch::try_new(schema.clone(), values.to_vec()).unwrap())
        .unwrap();

    // The SDK only has string arguments; replace their values
    let strings = table_metadata("tpch_supplier", &["", "", ""], &[], &[]).unwrap();
    let mut metadata = root_as_metadata(&strings).unwrap().unpack();
    metadata.scalar_arguments = Some(writer.into_inner().unwrap());
    let mut builder = Default::default();
    let root = metadata.pack(&mut builder);
    builder.finish(root, None);
    let run = run_metadata(builder.finished_data()).unwrap();
    assert_lines(&lines(&run), &expected(SupplierGenerator::new(0.01, 2, 2).iter()));
}

#[test]
fn reports_invalid_arguments() {
    let error = |arguments: &[&str]| run("tpch_nation", arguments).unwrap_err().0;
    for (arguments, message) in [
        (&[][..], "the arguments are sf"),
        (&["one"], "argument 1 must be a number"),
        (&["-1"], "sf is -1"),
        (&["1", "4"], "children also needs step"),
        (&["1", "4", "4"], "step is 4"),
    ] {
        let error = error(arguments);
        assert!(error.contains(message), "{error}");
    }
}
