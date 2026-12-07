//! The tables: their generators and their columns, with the types that they have in DuckDB.

use std::fmt::{Display, Write};
use std::sync::Arc;

use dbdcx::arrow_array::builder::StringBuilder;
use dbdcx::arrow_array::{ArrayRef, Date32Array, Decimal128Array, Int32Array, Int64Array, StringArray};
use tpchgen::dates::TPCHDate;
use tpchgen::decimal::TPCHDecimal;
use tpchgen::generators as tpch;

/// A column with its name
pub type Column = (&'static str, ArrayRef);

pub trait Table: Send + Sync + 'static {
    type Row;

    /// The rows per unit, on average
    const ROWS_PER_UNIT: u64 = 1;

    /// The table in units that tpchgen divides into parts: its rows, or the orders of line items and the parts of
    /// part suppliers.
    fn units(scale_factor: f64) -> i64;

    /// The rows of a part, from 1.
    fn rows(scale_factor: f64, part: i32, parts: i32) -> impl Iterator<Item = Self::Row> + Send;

    /// The columns for these rows. None is nullable.
    fn columns(rows: &[Self::Row]) -> Vec<Column>;
}

pub struct Customer;
pub struct LineItem;
pub struct Nation;
pub struct Orders;
pub struct Part;
pub struct PartSupp;
pub struct Region;
pub struct Supplier;

impl Table for Customer {
    type Row = tpch::Customer<'static>;

    fn units(scale_factor: f64) -> i64 {
        tpch::CustomerGenerator::calculate_row_count(scale_factor, 1, 1)
    }

    fn rows(scale_factor: f64, part: i32, parts: i32) -> impl Iterator<Item = Self::Row> + Send {
        tpch::CustomerGenerator::new(scale_factor, part, parts).into_iter()
    }

    fn columns(rows: &[Self::Row]) -> Vec<Column> {
        vec![
            ("c_custkey", bigint(rows, |r| r.c_custkey)),
            ("c_name", text(rows, |r| &r.c_name)),
            ("c_address", text(rows, |r| &r.c_address)),
            ("c_nationkey", integer(rows, |r| r.c_nationkey as i32)),
            ("c_phone", text(rows, |r| &r.c_phone)),
            ("c_acctbal", decimal(rows, |r| r.c_acctbal)),
            ("c_mktsegment", varchar(rows, |r| r.c_mktsegment)),
            ("c_comment", varchar(rows, |r| r.c_comment)),
        ]
    }
}

impl Table for LineItem {
    type Row = tpch::LineItem<'static>;

    const ROWS_PER_UNIT: u64 = 4;

    fn units(scale_factor: f64) -> i64 {
        Orders::units(scale_factor)
    }

    fn rows(scale_factor: f64, part: i32, parts: i32) -> impl Iterator<Item = Self::Row> + Send {
        tpch::LineItemGenerator::new(scale_factor, part, parts).into_iter()
    }

    fn columns(rows: &[Self::Row]) -> Vec<Column> {
        vec![
            ("l_orderkey", bigint(rows, |r| r.l_orderkey)),
            ("l_partkey", bigint(rows, |r| r.l_partkey)),
            ("l_suppkey", bigint(rows, |r| r.l_suppkey)),
            ("l_linenumber", bigint(rows, |r| r.l_linenumber.into())),
            // A number of pieces, not of hundredths like the other decimals
            ("l_quantity", decimal(rows, |r| TPCHDecimal(r.l_quantity * 100))),
            ("l_extendedprice", decimal(rows, |r| r.l_extendedprice)),
            ("l_discount", decimal(rows, |r| r.l_discount)),
            ("l_tax", decimal(rows, |r| r.l_tax)),
            ("l_returnflag", varchar(rows, |r| r.l_returnflag)),
            ("l_linestatus", varchar(rows, |r| r.l_linestatus)),
            ("l_shipdate", date(rows, |r| r.l_shipdate)),
            ("l_commitdate", date(rows, |r| r.l_commitdate)),
            ("l_receiptdate", date(rows, |r| r.l_receiptdate)),
            ("l_shipinstruct", varchar(rows, |r| r.l_shipinstruct)),
            ("l_shipmode", varchar(rows, |r| r.l_shipmode)),
            ("l_comment", varchar(rows, |r| r.l_comment)),
        ]
    }
}

impl Table for Nation {
    type Row = tpch::Nation<'static>;

    fn units(_: f64) -> i64 {
        25
    }

    /// tpchgen does not divide this table: the first part has every row.
    fn rows(_: f64, part: i32, _: i32) -> impl Iterator<Item = Self::Row> + Send {
        tpch::NationGenerator::default().into_iter().filter(move |_| part == 1)
    }

    fn columns(rows: &[Self::Row]) -> Vec<Column> {
        vec![
            ("n_nationkey", integer(rows, |r| r.n_nationkey as i32)),
            ("n_name", varchar(rows, |r| r.n_name)),
            ("n_regionkey", integer(rows, |r| r.n_regionkey as i32)),
            ("n_comment", varchar(rows, |r| r.n_comment)),
        ]
    }
}

impl Table for Orders {
    type Row = tpch::Order<'static>;

    fn units(scale_factor: f64) -> i64 {
        tpch::OrderGenerator::calculate_row_count(scale_factor, 1, 1)
    }

    fn rows(scale_factor: f64, part: i32, parts: i32) -> impl Iterator<Item = Self::Row> + Send {
        tpch::OrderGenerator::new(scale_factor, part, parts).into_iter()
    }

    fn columns(rows: &[Self::Row]) -> Vec<Column> {
        vec![
            ("o_orderkey", bigint(rows, |r| r.o_orderkey)),
            ("o_custkey", bigint(rows, |r| r.o_custkey)),
            ("o_orderstatus", varchar(rows, |r| r.o_orderstatus.as_str())),
            ("o_totalprice", decimal(rows, |r| r.o_totalprice)),
            ("o_orderdate", date(rows, |r| r.o_orderdate)),
            ("o_orderpriority", varchar(rows, |r| r.o_orderpriority)),
            ("o_clerk", text(rows, |r| &r.o_clerk)),
            ("o_shippriority", integer(rows, |r| r.o_shippriority)),
            ("o_comment", varchar(rows, |r| r.o_comment)),
        ]
    }
}

impl Table for Part {
    type Row = tpch::Part<'static>;

    fn units(scale_factor: f64) -> i64 {
        tpch::PartGenerator::calculate_row_count(scale_factor, 1, 1)
    }

    fn rows(scale_factor: f64, part: i32, parts: i32) -> impl Iterator<Item = Self::Row> + Send {
        tpch::PartGenerator::new(scale_factor, part, parts).into_iter()
    }

    fn columns(rows: &[Self::Row]) -> Vec<Column> {
        vec![
            ("p_partkey", bigint(rows, |r| r.p_partkey)),
            ("p_name", text(rows, |r| &r.p_name)),
            ("p_mfgr", text(rows, |r| &r.p_mfgr)),
            ("p_brand", text(rows, |r| &r.p_brand)),
            ("p_type", varchar(rows, |r| r.p_type)),
            ("p_size", integer(rows, |r| r.p_size)),
            ("p_container", varchar(rows, |r| r.p_container)),
            ("p_retailprice", decimal(rows, |r| r.p_retailprice)),
            ("p_comment", varchar(rows, |r| r.p_comment)),
        ]
    }
}

impl Table for PartSupp {
    type Row = tpch::PartSupp<'static>;

    const ROWS_PER_UNIT: u64 = 4;

    fn units(scale_factor: f64) -> i64 {
        Part::units(scale_factor)
    }

    fn rows(scale_factor: f64, part: i32, parts: i32) -> impl Iterator<Item = Self::Row> + Send {
        tpch::PartSuppGenerator::new(scale_factor, part, parts).into_iter()
    }

    fn columns(rows: &[Self::Row]) -> Vec<Column> {
        vec![
            ("ps_partkey", bigint(rows, |r| r.ps_partkey)),
            ("ps_suppkey", bigint(rows, |r| r.ps_suppkey)),
            ("ps_availqty", bigint(rows, |r| r.ps_availqty.into())),
            ("ps_supplycost", decimal(rows, |r| r.ps_supplycost)),
            ("ps_comment", varchar(rows, |r| r.ps_comment)),
        ]
    }
}

impl Table for Region {
    type Row = tpch::Region<'static>;

    fn units(_: f64) -> i64 {
        5
    }

    /// Like [`Nation`].
    fn rows(_: f64, part: i32, _: i32) -> impl Iterator<Item = Self::Row> + Send {
        tpch::RegionGenerator::default().into_iter().filter(move |_| part == 1)
    }

    fn columns(rows: &[Self::Row]) -> Vec<Column> {
        vec![
            ("r_regionkey", integer(rows, |r| r.r_regionkey as i32)),
            ("r_name", varchar(rows, |r| r.r_name)),
            ("r_comment", varchar(rows, |r| r.r_comment)),
        ]
    }
}

impl Table for Supplier {
    type Row = tpch::Supplier;

    fn units(scale_factor: f64) -> i64 {
        tpch::SupplierGenerator::calculate_row_count(scale_factor, 1, 1)
    }

    fn rows(scale_factor: f64, part: i32, parts: i32) -> impl Iterator<Item = Self::Row> + Send {
        tpch::SupplierGenerator::new(scale_factor, part, parts).into_iter()
    }

    fn columns(rows: &[Self::Row]) -> Vec<Column> {
        vec![
            ("s_suppkey", bigint(rows, |r| r.s_suppkey)),
            ("s_name", text(rows, |r| &r.s_name)),
            ("s_address", text(rows, |r| &r.s_address)),
            ("s_nationkey", integer(rows, |r| r.s_nationkey as i32)),
            ("s_phone", text(rows, |r| &r.s_phone)),
            ("s_acctbal", decimal(rows, |r| r.s_acctbal)),
            ("s_comment", varchar(rows, |r| &r.s_comment)),
        ]
    }
}

fn bigint<R>(rows: &[R], value: impl Fn(&R) -> i64) -> ArrayRef {
    Arc::new(Int64Array::from_iter_values(rows.iter().map(value)))
}

fn integer<R>(rows: &[R], value: impl Fn(&R) -> i32) -> ArrayRef {
    Arc::new(Int32Array::from_iter_values(rows.iter().map(value)))
}

/// A Numeric(15, 2).
fn decimal<R>(rows: &[R], value: impl Fn(&R) -> TPCHDecimal) -> ArrayRef {
    let values = Decimal128Array::from_iter_values(rows.iter().map(|row| value(row).into_inner().into()));
    Arc::new(values.with_precision_and_scale(15, 2).expect("a valid type"))
}

fn date<R>(rows: &[R], value: impl Fn(&R) -> TPCHDate) -> ArrayRef {
    Arc::new(Date32Array::from_iter_values(
        rows.iter().map(|row| value(row).to_unix_epoch()),
    ))
}

fn varchar<R>(rows: &[R], value: impl Fn(&R) -> &str) -> ArrayRef {
    Arc::new(StringArray::from_iter_values(rows.iter().map(value)))
}

/// A Varchar of values that tpchgen formats.
fn text<R, V: Display>(rows: &[R], value: impl Fn(&R) -> &V) -> ArrayRef {
    let mut values = StringBuilder::with_capacity(rows.len(), rows.len() * 32);
    for row in rows {
        write!(values, "{}", value(row)).expect("writing to memory");
        // Ends the value that was written
        values.append_value("");
    }
    Arc::new(values.finish())
}
