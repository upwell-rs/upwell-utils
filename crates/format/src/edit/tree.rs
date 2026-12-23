//! Setting and removing nodes of a [`Value`] tree by key path, for [`Rewrite`](super::Rewrite),
//! and the nested value a layout-keeping editor writes under a missing map.

use super::Value;

/// The first ancestor of `path` in `root` that is not a map, as the number of leading segments
/// that name it (`0` for the root), or `None` when every ancestor that exists is a map.
pub(crate) fn non_map_ancestor(root: &Value, path: &[&str]) -> Option<usize> {
    let mut current = root;

    for (depth, segment) in path.iter().enumerate() {
        let Value::Map(entries) = current else {
            return Some(depth);
        };

        if depth + 1 == path.len() {
            break;
        }

        current = entries
            .iter()
            .find(|(key, _)| key == segment)
            .map(|(_, item)| item)?;
    }

    None
}

/// Sets the node at the non-empty `path` to `value`, creating missing maps. On an ancestor that
/// is not a map, nothing changes and the error is its depth, as [`non_map_ancestor`] gives it.
pub(crate) fn set(root: &mut Value, path: &[&str], value: Value) -> Result<(), usize> {
    if let Some(depth) = non_map_ancestor(root, path) {
        return Err(depth);
    }

    let mut current = root;

    for (depth, segment) in path.iter().enumerate() {
        let Value::Map(entries) = current else {
            return Err(depth);
        };

        let index = match entries.iter().position(|(key, _)| key == segment) {
            Some(index) => index,
            None => {
                entries.push(((*segment).to_string(), Value::Map(Vec::new())));
                entries.len() - 1
            }
        };

        current = &mut entries[index].1;
    }

    *current = value;

    Ok(())
}

/// Removes the node at the non-empty `path`. `false` when `root` does not hold it.
pub(crate) fn remove(root: &mut Value, path: &[&str]) -> bool {
    let Some((last, parents)) = path.split_last() else {
        return false;
    };

    let parent = parents
        .iter()
        .try_fold(root, |current, segment| match current {
            Value::Map(entries) => entries
                .iter_mut()
                .find(|(key, _)| key == segment)
                .map(|(_, item)| item),
            _ => None,
        });
    let Some(Value::Map(entries)) = parent else {
        return false;
    };
    let before = entries.len();

    entries.retain(|(key, _)| key != last);

    entries.len() != before
}

/// `value` under the keys of `path`, outermost first: what setting `path` in an empty map writes
/// there.
#[allow(dead_code, reason = "only the layout-keeping editors use it")]
pub(crate) fn nest(path: &[&str], value: &Value) -> Value {
    path.iter().rev().fold(value.clone(), |inner, segment| {
        Value::Map(vec![((*segment).to_string(), inner)])
    })
}

#[cfg(test)]
mod tests;
