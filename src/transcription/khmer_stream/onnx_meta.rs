//! Minimal zero-copy protobuf reader and ONNX `ModelProto` header inspector.
//! Reads `metadata_props` (for example `T` and `decode_chunk_len`) plus graph
//! input/output names, element types, and shapes while skipping weight payloads.

use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Dim {
    Value(i64),
    Param(String),
    Unknown,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ValueInfo {
    pub(crate) name: String,
    pub(crate) elem_type: String,
    pub(crate) shape: Vec<Dim>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct OnnxInfo {
    pub(crate) metadata: HashMap<String, String>,
    pub(crate) inputs: Vec<ValueInfo>,
    pub(crate) outputs: Vec<ValueInfo>,
}

pub(crate) struct ProtoField<'a> {
    pub(crate) num: u64,
    pub(crate) wire: u8,
    pub(crate) value: u64,
    pub(crate) bytes: &'a [u8],
}

fn read_varint(buf: &[u8], pos: &mut usize, end: usize) -> Result<u64, String> {
    let mut value = 0_u64;
    let mut shift = 0_u32;
    loop {
        if *pos >= end {
            return Err("protobuf: truncated varint".into());
        }
        let b = buf[*pos];
        *pos += 1;
        value |= u64::from(b & 0x7f) << shift;
        if b & 0x80 == 0 {
            return Ok(value);
        }
        shift += 7;
        if shift >= 64 {
            return Err("protobuf: varint overflow".into());
        }
    }
}

pub(crate) fn each_field<'a>(
    buf: &'a [u8],
    start: usize,
    end: usize,
    mut visit: impl FnMut(ProtoField<'a>) -> Result<(), String>,
) -> Result<(), String> {
    let mut pos = start;
    while pos < end {
        let key = read_varint(buf, &mut pos, end)?;
        let num = key >> 3;
        let wire = (key & 7) as u8;
        let field = match wire {
            0 => ProtoField {
                num,
                wire,
                value: read_varint(buf, &mut pos, end)?,
                bytes: &[],
            },
            1 => {
                let s = pos;
                pos = pos
                    .checked_add(8)
                    .filter(|&e| e <= end)
                    .ok_or("protobuf: truncated fixed64")?;
                ProtoField {
                    num,
                    wire,
                    value: 0,
                    bytes: &buf[s..pos],
                }
            }
            2 => {
                let len = read_varint(buf, &mut pos, end)? as usize;
                let s = pos;
                pos = pos
                    .checked_add(len)
                    .filter(|&e| e <= end)
                    .ok_or("protobuf: field runs past end")?;
                ProtoField {
                    num,
                    wire,
                    value: 0,
                    bytes: &buf[s..pos],
                }
            }
            5 => {
                let s = pos;
                pos = pos
                    .checked_add(4)
                    .filter(|&e| e <= end)
                    .ok_or("protobuf: truncated fixed32")?;
                ProtoField {
                    num,
                    wire,
                    value: 0,
                    bytes: &buf[s..pos],
                }
            }
            other => return Err(format!("protobuf: unsupported wire type {other}")),
        };
        visit(field)?;
    }
    Ok(())
}

fn elem_type_name(code: u64) -> String {
    match code {
        1 => "float32",
        2 => "uint8",
        3 => "int8",
        4 => "uint16",
        5 => "int16",
        6 => "int32",
        7 => "int64",
        8 => "string",
        9 => "bool",
        10 => "float16",
        11 => "float64",
        12 => "uint32",
        13 => "uint64",
        other => return format!("type{other}"),
    }
    .to_owned()
}

fn parse_value_info(bytes: &[u8]) -> Result<ValueInfo, String> {
    let mut info = ValueInfo {
        name: String::new(),
        elem_type: String::new(),
        shape: Vec::new(),
    };
    each_field(bytes, 0, bytes.len(), |f| {
        if f.num == 1 && f.wire == 2 {
            info.name = std::str::from_utf8(f.bytes)
                .map_err(|e| e.to_string())?
                .to_owned();
        } else if f.num == 2 && f.wire == 2 {
            each_field(f.bytes, 0, f.bytes.len(), |t| {
                if t.num != 1 || t.wire != 2 {
                    return Ok(());
                }
                each_field(t.bytes, 0, t.bytes.len(), |tt| {
                    if tt.num == 1 && tt.wire == 0 {
                        info.elem_type = elem_type_name(tt.value);
                    } else if tt.num == 2 && tt.wire == 2 {
                        each_field(tt.bytes, 0, tt.bytes.len(), |d| {
                            if d.num != 1 || d.wire != 2 {
                                return Ok(());
                            }
                            let mut dim = Dim::Unknown;
                            each_field(d.bytes, 0, d.bytes.len(), |dd| {
                                if dd.num == 1 && dd.wire == 0 {
                                    dim = Dim::Value(dd.value as i64);
                                } else if dd.num == 2 && dd.wire == 2 {
                                    dim = Dim::Param(
                                        std::str::from_utf8(dd.bytes)
                                            .map_err(|e| e.to_string())?
                                            .to_owned(),
                                    );
                                }
                                Ok(())
                            })?;
                            info.shape.push(dim);
                            Ok(())
                        })?;
                    }
                    Ok(())
                })?;
                Ok(())
            })?;
        }
        Ok(())
    })?;
    Ok(info)
}

/// Reads metadata and graph I/O specs from raw ONNX protobuf bytes without
/// copying initializer weight tensors.
pub(crate) fn read_onnx_info(bytes: &[u8]) -> Result<OnnxInfo, String> {
    let mut metadata = HashMap::new();
    let mut inputs = Vec::new();
    let mut outputs = Vec::new();
    let mut weights = HashSet::new();
    let mut saw_graph = false;

    each_field(bytes, 0, bytes.len(), |f| {
        if f.wire != 2 {
            return Ok(());
        }
        if f.num == 14 {
            let mut key = String::new();
            let mut val = String::new();
            each_field(f.bytes, 0, f.bytes.len(), |m| {
                if m.num == 1 && m.wire == 2 {
                    key = std::str::from_utf8(m.bytes)
                        .map_err(|e| e.to_string())?
                        .to_owned();
                } else if m.num == 2 && m.wire == 2 {
                    val = std::str::from_utf8(m.bytes)
                        .map_err(|e| e.to_string())?
                        .to_owned();
                }
                Ok(())
            })?;
            metadata.insert(key, val);
        } else if f.num == 7 {
            saw_graph = true;
            each_field(f.bytes, 0, f.bytes.len(), |g| {
                if g.wire != 2 {
                    return Ok(());
                }
                match g.num {
                    11 => inputs.push(parse_value_info(g.bytes)?),
                    12 => outputs.push(parse_value_info(g.bytes)?),
                    5 => each_field(g.bytes, 0, g.bytes.len(), |t| {
                        if t.num == 8 && t.wire == 2 {
                            weights.insert(
                                std::str::from_utf8(t.bytes)
                                    .map_err(|e| e.to_string())?
                                    .to_owned(),
                            );
                        }
                        Ok(())
                    })?,
                    _ => {}
                }
                Ok(())
            })?;
        }
        Ok(())
    })?;

    if !saw_graph {
        return Err("not an ONNX model file (no graph found)".into());
    }
    inputs.retain(|i| !weights.contains(&i.name));
    Ok(OnnxInfo {
        metadata,
        inputs,
        outputs,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn rejects_non_onnx_payload() {
        assert!(read_onnx_info(b"").is_err());
        assert!(read_onnx_info(b"\x08\x01").is_err());
    }

    #[test]
    fn parses_streaming_encoder_metadata_when_model_present() {
        let path = Path::new(".agents/scratch/soor-asr-bench/model-int8/encoder.int8.onnx");
        if !path.is_file() {
            return;
        }
        let bytes = std::fs::read(path).unwrap();
        let info = read_onnx_info(&bytes).unwrap();
        assert!(info.metadata.contains_key("T"));
        assert!(info.metadata.contains_key("decode_chunk_len"));
        assert!(info.inputs.iter().any(|i| i.name == "x"));
        assert!(!info.outputs.is_empty());
    }
}
