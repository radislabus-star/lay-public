//! Little-endian tree ensemble for the isolated Q73 experiment.

const MAGIC: &[u8; 8] = b"Q73TREE1";
const LEAF: u16 = u16::MAX;
const NODE_BYTES: usize = 14;

#[derive(Debug)]
struct Node {
    value: f64,
    feature: u16,
    left: u16,
    right: u16,
}

#[derive(Debug)]
pub struct Forest {
    width: usize,
    trees: Vec<Vec<Node>>,
}

impl Forest {
    /// Decodes and validates one complete Q73TREE1 forest.
    pub fn from_bytes(b: &[u8]) -> Result<Self, String> {
        let mut input = b
            .strip_prefix(MAGIC)
            .ok_or_else(|| "invalid forest magic".to_owned())?;
        let width = read_count(&mut input, 512, "feature width")?;
        let tree_count = read_count(&mut input, 1024, "tree count")?;

        let mut trees = Vec::with_capacity(tree_count);
        for index in 0..tree_count {
            let tree =
                read_tree(&mut input, width).map_err(|error| format!("tree {index}: {error}"))?;
            trees.push(tree);
        }
        if !input.is_empty() {
            return Err("trailing bytes after last tree".to_owned());
        }
        Ok(Self { width, trees })
    }

    pub fn width(&self) -> usize {
        self.width
    }

    /// Traverses each tree and sums its leaf contribution in file order.
    pub fn predict(&self, x: &[f32]) -> Result<f64, String> {
        if x.len() != self.width {
            return Err(format!("expected {} features, got {}", self.width, x.len()));
        }
        if let Some(index) = x.iter().position(|value| !value.is_finite()) {
            return Err(format!("non-finite feature at index {index}"));
        }

        let mut total = 0.0_f64;
        for tree in &self.trees {
            let mut index = 0;
            loop {
                let node = &tree[index];
                if node.feature == LEAF {
                    total += node.value;
                    break;
                }
                let value = f64::from(x[usize::from(node.feature)]);
                let child = if value <= node.value {
                    node.left
                } else {
                    node.right
                };
                index = usize::from(child);
            }
        }
        if !total.is_finite() {
            return Err("non-finite sum of tree contributions".to_owned());
        }
        Ok(total)
    }

    /// Scales the prediction by one million and rounds to the nearest integer,
    /// with ties going to the even integer.
    pub fn score(&self, x: &[f32]) -> Result<i32, String> {
        let rounded = (self.predict(x)? * 1_000_000.0).round_ties_even();
        if !(f64::from(i32::MIN)..=f64::from(i32::MAX)).contains(&rounded) {
            return Err("rounded forest score is outside i32".to_owned());
        }
        Ok(rounded as i32)
    }
}

fn read_tree(input: &mut &[u8], width: usize) -> Result<Vec<Node>, String> {
    let node_count = read_count(input, 8191, "node count")?;
    if node_count > input.len() / NODE_BYTES {
        return Err("truncated tree records".to_owned());
    }

    let mut nodes = Vec::with_capacity(node_count);
    let mut pending = vec![0_usize];
    for index in 0..node_count {
        // After the root, each record must satisfy exactly one pending child
        // link. Pushing right before left visits the left subtree first.
        if pending.pop() != Some(index) {
            return Err(format!("node {index} is out of preorder"));
        }
        let feature = u16::from_le_bytes(read_bytes(input)?);
        let value = f64::from_le_bytes(read_bytes(input)?);
        let left = u16::from_le_bytes(read_bytes(input)?);
        let right = u16::from_le_bytes(read_bytes(input)?);
        if !value.is_finite() {
            return Err(format!("non-finite value at node {index}"));
        }
        if feature == LEAF {
            if left != 0 || right != 0 {
                return Err(format!("leaf {index} has child links"));
            }
        } else {
            if usize::from(feature) >= width {
                return Err(format!("feature at node {index} exceeds feature width"));
            }
            if usize::from(left) != index + 1 || right <= left || usize::from(right) >= node_count {
                return Err(format!("invalid child links at node {index}"));
            }
            pending.push(usize::from(right));
            pending.push(usize::from(left));
        }
        nodes.push(Node {
            value,
            feature,
            left,
            right,
        });
    }
    if !pending.is_empty() {
        return Err("tree contains unfulfilled child links".to_owned());
    }
    Ok(nodes)
}

fn read_count(input: &mut &[u8], max: u32, field: &str) -> Result<usize, String> {
    let value = u32::from_le_bytes(read_bytes(input)?);
    if !(1..=max).contains(&value) {
        return Err(format!("{field} {value} is outside 1..={max}"));
    }
    Ok(value as usize)
}

fn read_bytes<const N: usize>(input: &mut &[u8]) -> Result<[u8; N], String> {
    let (bytes, rest) = (*input)
        .split_first_chunk::<N>()
        .ok_or_else(|| "truncated forest".to_owned())?;
    *input = rest;
    Ok(*bytes)
}
