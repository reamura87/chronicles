//! Reads the weights out of an ONNX file.
//!
//! Only what the four networks need is understood: the graph's constant
//! float tensors, and which tensor each node multiplies by. The structure of
//! the networks is written down in this crate, not read from the file.

use std::collections::HashMap;
use std::io::{Error, ErrorKind, Result};
use std::path::Path;

/// A constant tensor inside the file.
pub struct Tensor<'a> {
    pub shape: Vec<usize>,
    raw: &'a [u8],
}

impl Tensor<'_> {
    pub fn values(&self) -> Vec<f32> {
        self.raw
            .chunks_exact(4)
            .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            .collect()
    }
}

/// The constants of one network, by their own name and by the name of the
/// node that uses them.
pub struct Weights<'a> {
    tensors: HashMap<&'a str, Tensor<'a>>,
    uses: HashMap<&'a str, &'a str>,
}

/// One field of a protocol-buffer message.
enum Field<'a> {
    Number(u64),
    Bytes(&'a [u8]),
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn varint(&mut self) -> Option<u64> {
        let mut value = 0;
        for shift in (0..64).step_by(7) {
            let (&byte, rest) = self.0.split_first()?;
            self.0 = rest;
            value |= u64::from(byte & 0x7f) << shift;
            if byte < 0x80 {
                return Some(value);
            }
        }
        None
    }

    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        if count > self.0.len() {
            return None;
        }
        let (head, rest) = self.0.split_at(count);
        self.0 = rest;
        Some(head)
    }
}

impl<'a> Iterator for Reader<'a> {
    type Item = (u64, Field<'a>);

    fn next(&mut self) -> Option<Self::Item> {
        let key = self.varint()?;
        let field = match key & 7 {
            0 => Field::Number(self.varint()?),
            1 => Field::Bytes(self.take(8)?),
            2 => {
                let size = usize::try_from(self.varint()?).ok()?;
                Field::Bytes(self.take(size)?)
            }
            5 => Field::Bytes(self.take(4)?),
            _ => return None,
        };
        Some((key >> 3, field))
    }
}

fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).unwrap_or_default()
}

impl<'a> Weights<'a> {
    pub fn read(file: &'a [u8]) -> Result<Self> {
        let mut found = Self {
            tensors: HashMap::new(),
            uses: HashMap::new(),
        };
        for (id, field) in Reader(file) {
            if let (7, Field::Bytes(graph)) = (id, field) {
                found.graph(graph);
            }
        }
        if found.tensors.is_empty() {
            return Err(bad("no weights in the file"));
        }
        Ok(found)
    }

    fn graph(&mut self, graph: &'a [u8]) {
        for (id, field) in Reader(graph) {
            match (id, field) {
                (1, Field::Bytes(node)) => self.node(node),
                (5, Field::Bytes(tensor)) => self.tensor(tensor),
                _ => {}
            }
        }
    }

    fn node(&mut self, node: &'a [u8]) {
        let (mut inputs, mut name) = (Vec::new(), "");
        for (id, field) in Reader(node) {
            match (id, field) {
                (1, Field::Bytes(input)) => inputs.push(text(input)),
                (3, Field::Bytes(bytes)) => name = text(bytes),
                _ => {}
            }
        }
        if let Some(&weight) = inputs.get(1) {
            self.uses.insert(name, weight);
        }
    }

    fn tensor(&mut self, tensor: &'a [u8]) {
        let (mut shape, mut kind, mut name, mut raw) = (Vec::new(), 0, "", None);
        for (id, field) in Reader(tensor) {
            match (id, field) {
                (1, Field::Number(size)) => shape.push(size as usize),
                (1, Field::Bytes(packed)) => {
                    let mut sizes = Reader(packed);
                    while let Some(size) = sizes.varint() {
                        shape.push(size as usize);
                    }
                }
                (2, Field::Number(value)) => kind = value,
                // Floats are stored either raw or as a packed list; both are
                // the same little-endian bytes.
                (4 | 9, Field::Bytes(bytes)) => raw = Some(bytes),
                (8, Field::Bytes(bytes)) => name = text(bytes),
                _ => {}
            }
        }
        let size: usize = shape.iter().product();
        if let (1, Some(raw)) = (kind, raw) {
            if raw.len() == size * 4 {
                self.tensors.insert(name, Tensor { shape, raw });
            }
        }
    }

    /// The tensor called `name`, checked to hold `size` numbers.
    pub fn get(&self, name: &str, size: usize) -> Result<Vec<f32>> {
        let tensor = self
            .tensors
            .get(name)
            .ok_or_else(|| bad(&format!("missing weight {name}")))?;
        let values = tensor.values();
        if values.len() != size {
            return Err(bad(&format!("weight {name} has shape {:?}", tensor.shape)));
        }
        Ok(values)
    }

    /// The tensor that the node called `node` multiplies its input by.
    pub fn used_by(&self, node: &str, size: usize) -> Result<Vec<f32>> {
        let name = self
            .uses
            .get(node)
            .ok_or_else(|| bad(&format!("missing node {node}")))?;
        self.get(name, size)
    }
}

pub fn bad(reason: &str) -> Error {
    Error::new(ErrorKind::InvalidData, reason.to_owned())
}

pub fn read(path: &Path) -> Result<Vec<u8>> {
    std::fs::read(path).map_err(|e| Error::new(e.kind(), format!("{}: {e}", path.display())))
}
