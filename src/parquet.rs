//! Columnar frozen datasets in Apache Parquet: Zstd compression, dictionary encoding, `psefo:*` footer metadata,
//! and static column pruning. Native targets only; zero impact on `wasm32`.
use crate::{Row, prints, rows::exact};
use indexmap::IndexSet;
use parquet::{
    basic::{Compression, LogicalType, Repetition, Type as PhysicalType, ZstdLevel},
    column::writer::ColumnWriter,
    data_type::ByteArray,
    file::{
        metadata::KeyValue,
        properties::WriterProperties,
        reader::{FileReader, SerializedFileReader},
        writer::SerializedFileWriter,
    },
    record::Field,
    schema::types::Type,
};
use serde_json::{Number, Value, json};
use std::{
    collections::{HashMap, HashSet},
    fs::File,
    path::Path,
    sync::Arc,
};

const FORMAT_KEY: &str = "psefo:format";
const FORMAT_VAL: &str = "psefo-parquet/1";
const DATASET_KEY: &str = "psefo:dataset";
const ROWS_KEY: &str = "psefo:rows";
const ROWS_SHA_KEY: &str = "psefo:rows_sha256";
const JSON_COLS_KEY: &str = "psefo:json_columns";

/// Footer metadata written into a Psefo Parquet file (informational; callers still verify `rows_sha256` against rows).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Meta {
    pub num_rows: usize,
    pub columns: Vec<String>,
    pub rows_sha256: Option<String>,
    pub dataset: Option<String>,
}

/// Read only the Parquet footer metadata without decoding any data pages.
pub fn read_meta(path: &Path) -> Result<Meta, String> {
    let file = File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let reader = SerializedFileReader::new(file).map_err(|e| format!("{}: {e}", path.display()))?;
    let meta = reader.metadata().file_metadata();
    let kv = kv_map(meta.key_value_metadata());
    let columns = meta.schema_descr().root_schema().get_fields().iter().map(|f| f.name().to_owned()).collect();
    Ok(Meta {
        num_rows: meta.num_rows().max(0) as usize,
        columns,
        rows_sha256: kv.get(ROWS_SHA_KEY).cloned(),
        dataset: kv.get(DATASET_KEY).cloned(),
    })
}

/// Read rows from a Parquet file. When `columns` is `Some`, only those column chunks are read from disk (column pruning).
pub fn read_file(path: &Path, columns: Option<&[&str]>) -> Result<Vec<Row>, String> {
    let file = File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let reader = SerializedFileReader::new(file).map_err(|e| format!("{}: {e}", path.display()))?;
    let file_meta = reader.metadata().file_metadata();
    let kv = kv_map(file_meta.key_value_metadata());
    let json_cols: HashSet<String> =
        kv.get(JSON_COLS_KEY).map(|s| s.split(',').filter(|x| !x.is_empty()).map(str::to_owned).collect()).unwrap_or_default();

    let projection = match columns {
        Some(wanted) => {
            let set: HashSet<&str> = wanted.iter().copied().collect();
            let fields: Vec<Arc<Type>> =
                file_meta.schema_descr().root_schema().get_fields().iter().filter(|f| set.contains(f.name())).cloned().collect();
            let projected = Type::group_type_builder(file_meta.schema_descr().root_schema().name())
                .with_fields(fields)
                .build()
                .map_err(|e| format!("{}: {e}", path.display()))?;
            Some(projected)
        }
        None => None,
    };

    let iter = reader.get_row_iter(projection).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut out = Vec::with_capacity(file_meta.num_rows().max(0) as usize);
    for (idx, record) in iter.enumerate() {
        let record = record.map_err(|e| format!("{}: row {}: {e}", path.display(), idx + 1))?;
        let mut row = Row::new();
        for (name, field) in record.get_column_iter() {
            let val = if json_cols.contains(name) {
                match field {
                    Field::Null => Value::Null,
                    Field::Str(s) => serde_json::from_str(s)
                        .map_err(|e| format!("{}: row {} column \"{name}\": invalid JSON: {e}", path.display(), idx + 1))?,
                    other => field_to_value(other),
                }
            } else {
                field_to_value(field)
            };
            row.insert(name.clone(), val);
        }
        out.push(row);
    }
    Ok(out)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ColKind {
    Bool,
    Int64,
    Double,
    Utf8,
    Json,
}

fn infer_kind(rows: &[Row], col: &str) -> ColKind {
    let mut has_bool = false;
    let mut has_int = false;
    let mut has_float = false;
    let mut has_str = false;
    let mut needs_json = false;

    for r in rows {
        let Some(v) = r.get(col) else { continue };
        match v {
            Value::Null => {}
            Value::Bool(_) => has_bool = true,
            Value::String(_) => has_str = true,
            Value::Number(n) => {
                if n.as_i64().is_some() {
                    has_int = true;
                } else if let Some(f) = n.as_f64()
                    && f.is_finite()
                    && exact(v) == exact(&json!(f))
                {
                    has_float = true;
                } else {
                    needs_json = true;
                }
            }
            Value::Array(_) | Value::Object(_) => needs_json = true,
        }
    }

    if needs_json {
        return ColKind::Json;
    }
    let classes = usize::from(has_bool) + usize::from(has_int || has_float) + usize::from(has_str);
    if classes > 1 {
        return ColKind::Json;
    }
    if has_bool {
        ColKind::Bool
    } else if has_float {
        // Verify every integer in the same column also round-trips through f64 without losing exact value.
        let all_exact = rows.iter().filter_map(|r| r.get(col)).all(|v| match v {
            Value::Null => true,
            Value::Number(n) => n.as_f64().is_some_and(|f| f.is_finite() && exact(v) == exact(&json!(f))),
            _ => false,
        });
        if all_exact { ColKind::Double } else { ColKind::Json }
    } else if has_int {
        ColKind::Int64
    } else {
        ColKind::Utf8
    }
}

/// Write frozen rows to a Zstd-compressed Apache Parquet file with dictionary encoding and `psefo:*` footer metadata.
/// Returns the `rows_sha256` print of the written rows (identical to `prints::rows(rows)`).
pub fn write_file(path: &Path, dataset: &str, rows: &[Row]) -> Result<String, String> {
    let mut cols: IndexSet<String> = IndexSet::new();
    for r in rows {
        for k in r.keys() {
            cols.insert(k.clone());
        }
    }
    if cols.is_empty() {
        return Err(format!("cannot write Parquet for dataset \"{dataset}\": no columns"));
    }

    let col_specs: Vec<(String, ColKind)> = cols
        .into_iter()
        .map(|c| {
            let kind = infer_kind(rows, &c);
            (c, kind)
        })
        .collect();

    let fields: Vec<Arc<Type>> = col_specs
        .iter()
        .map(|(name, kind)| {
            let b = match kind {
                ColKind::Bool => Type::primitive_type_builder(name, PhysicalType::BOOLEAN),
                ColKind::Int64 => Type::primitive_type_builder(name, PhysicalType::INT64),
                ColKind::Double => Type::primitive_type_builder(name, PhysicalType::DOUBLE),
                ColKind::Utf8 | ColKind::Json => {
                    Type::primitive_type_builder(name, PhysicalType::BYTE_ARRAY).with_logical_type(Some(LogicalType::String))
                }
            };
            b.with_repetition(Repetition::OPTIONAL).build().map(Arc::new).map_err(|e| format!("{}: {e}", path.display()))
        })
        .collect::<Result<_, _>>()?;

    let schema = Arc::new(
        Type::group_type_builder("psefo_dataset").with_fields(fields).build().map_err(|e| format!("{}: {e}", path.display()))?,
    );

    let rows_sha = prints::rows(rows);
    let mut metadata = vec![
        KeyValue::new(FORMAT_KEY.into(), Some(FORMAT_VAL.into())),
        KeyValue::new(DATASET_KEY.into(), Some(dataset.into())),
        KeyValue::new(ROWS_KEY.into(), Some(rows.len().to_string())),
        KeyValue::new(ROWS_SHA_KEY.into(), Some(rows_sha.clone())),
    ];
    let json_cols: Vec<&str> = col_specs.iter().filter(|(_, k)| *k == ColKind::Json).map(|(c, _)| c.as_str()).collect();
    if !json_cols.is_empty() {
        metadata.push(KeyValue::new(JSON_COLS_KEY.into(), Some(json_cols.join(","))));
    }

    let props = Arc::new(
        WriterProperties::builder()
            .set_compression(Compression::ZSTD(ZstdLevel::default()))
            .set_dictionary_enabled(true)
            .set_key_value_metadata(Some(metadata))
            .build(),
    );

    let file = File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut writer = SerializedFileWriter::new(file, schema, props).map_err(|e| format!("{}: {e}", path.display()))?;

    // Write in row groups of up to 32,768 rows for good compression and partial-read granularity.
    const GROUP_SIZE: usize = 32_768;
    for chunk in rows.chunks(GROUP_SIZE.max(1)) {
        let mut rg = writer.next_row_group().map_err(|e| format!("{}: {e}", path.display()))?;
        for (col_name, kind) in &col_specs {
            let Some(mut cw) = rg.next_column().map_err(|e| format!("{}: {e}", path.display()))? else {
                break;
            };
            let mut def_levels = Vec::with_capacity(chunk.len());
            match kind {
                ColKind::Bool => {
                    let mut vals = Vec::new();
                    for r in chunk {
                        match r.get(col_name) {
                            Some(Value::Bool(b)) => {
                                def_levels.push(1i16);
                                vals.push(*b);
                            }
                            _ => def_levels.push(0i16),
                        }
                    }
                    if let ColumnWriter::BoolColumnWriter(w) = cw.untyped() {
                        w.write_batch(&vals, Some(&def_levels), None).map_err(|e| format!("{}: {e}", path.display()))?;
                    }
                }
                ColKind::Int64 => {
                    let mut vals = Vec::new();
                    for r in chunk {
                        match r.get(col_name).and_then(Value::as_i64) {
                            Some(n) => {
                                def_levels.push(1i16);
                                vals.push(n);
                            }
                            None => def_levels.push(0i16),
                        }
                    }
                    if let ColumnWriter::Int64ColumnWriter(w) = cw.untyped() {
                        w.write_batch(&vals, Some(&def_levels), None).map_err(|e| format!("{}: {e}", path.display()))?;
                    }
                }
                ColKind::Double => {
                    let mut vals = Vec::new();
                    for r in chunk {
                        match r.get(col_name).and_then(Value::as_f64) {
                            Some(f) => {
                                def_levels.push(1i16);
                                vals.push(f);
                            }
                            None => def_levels.push(0i16),
                        }
                    }
                    if let ColumnWriter::DoubleColumnWriter(w) = cw.untyped() {
                        w.write_batch(&vals, Some(&def_levels), None).map_err(|e| format!("{}: {e}", path.display()))?;
                    }
                }
                ColKind::Utf8 => {
                    let mut vals = Vec::new();
                    for r in chunk {
                        match r.get(col_name) {
                            Some(Value::String(s)) => {
                                def_levels.push(1i16);
                                vals.push(ByteArray::from(s.as_str()));
                            }
                            _ => def_levels.push(0i16),
                        }
                    }
                    if let ColumnWriter::ByteArrayColumnWriter(w) = cw.untyped() {
                        w.write_batch(&vals, Some(&def_levels), None).map_err(|e| format!("{}: {e}", path.display()))?;
                    }
                }
                ColKind::Json => {
                    let mut vals = Vec::new();
                    for r in chunk {
                        match r.get(col_name) {
                            Some(v) if !v.is_null() => {
                                def_levels.push(1i16);
                                vals.push(ByteArray::from(v.to_string().as_str()));
                            }
                            _ => def_levels.push(0i16),
                        }
                    }
                    if let ColumnWriter::ByteArrayColumnWriter(w) = cw.untyped() {
                        w.write_batch(&vals, Some(&def_levels), None).map_err(|e| format!("{}: {e}", path.display()))?;
                    }
                }
            }
            cw.close().map_err(|e| format!("{}: {e}", path.display()))?;
        }
        rg.close().map_err(|e| format!("{}: {e}", path.display()))?;
    }
    writer.close().map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(rows_sha)
}

fn kv_map(kv: Option<&Vec<KeyValue>>) -> HashMap<String, String> {
    kv.into_iter().flatten().filter_map(|p| p.value.as_ref().map(|v| (p.key.clone(), v.clone()))).collect()
}

fn days_to_iso(days: i32) -> String {
    let z = i64::from(days) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

fn field_to_value(field: &Field) -> Value {
    match field {
        Field::Null => Value::Null,
        Field::Bool(b) => Value::Bool(*b),
        Field::Byte(n) => Value::from(*n),
        Field::Short(n) => Value::from(*n),
        Field::Int(n) => Value::from(*n),
        Field::Long(n) => Value::from(*n),
        Field::UByte(n) => Value::from(*n),
        Field::UShort(n) => Value::from(*n),
        Field::UInt(n) => Value::from(*n),
        Field::ULong(n) => Value::from(*n),
        Field::Float16(f) => Number::from_f64(f64::from(f.to_f32())).map_or(Value::Null, Value::Number),
        Field::Float(f) => Number::from_f64(f64::from(*f)).map_or(Value::Null, Value::Number),
        Field::Double(f) => Number::from_f64(*f).map_or(Value::Null, Value::Number),
        Field::Decimal(_) => {
            let s = field.to_string();
            serde_json::from_str::<Number>(&s).map_or(Value::String(s), Value::Number)
        }
        Field::Str(s) => Value::String(s.clone()),
        Field::Bytes(b) => match std::str::from_utf8(b.data()) {
            Ok(s) => Value::String(s.to_owned()),
            Err(_) => Value::String(b.data().iter().map(|x| format!("{x:02x}")).collect()),
        },
        Field::Date(d) => Value::String(days_to_iso(*d)),
        Field::TimeMillis(ms) => {
            let secs = ms.div_euclid(1000);
            format!("{:02}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60).into()
        }
        Field::TimeMicros(us) => {
            let secs = us.div_euclid(1_000_000);
            format!("{:02}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60).into()
        }
        Field::TimestampMillis(ms) => {
            let secs = ms.div_euclid(1000);
            let days = secs.div_euclid(86_400) as i32;
            let rem = secs.rem_euclid(86_400);
            format!("{}T{:02}:{:02}:{:02}Z", days_to_iso(days), rem / 3600, rem / 60 % 60, rem % 60).into()
        }
        Field::TimestampMicros(us) => {
            let secs = us.div_euclid(1_000_000);
            let days = secs.div_euclid(86_400) as i32;
            let rem = secs.rem_euclid(86_400);
            format!("{}T{:02}:{:02}:{:02}Z", days_to_iso(days), rem / 3600, rem / 60 % 60, rem % 60).into()
        }
        Field::ListInternal(list) => Value::Array(list.elements().iter().map(field_to_value).collect()),
        Field::MapInternal(map) => {
            let mut obj = serde_json::Map::new();
            for (k, v) in map.entries() {
                let key = match k {
                    Field::Str(s) => s.clone(),
                    other => field_to_value(other).to_string(),
                };
                obj.insert(key, field_to_value(v));
            }
            Value::Object(obj)
        }
        Field::Group(row) => {
            let mut obj = serde_json::Map::new();
            for (k, v) in row.get_column_iter() {
                obj.insert(k.clone(), field_to_value(v));
            }
            Value::Object(obj)
        }
    }
}
