//! Allocations that may be refused.

use crate::decoder::{Error, Result};
use bytemuck::{Zeroable, allocation::try_zeroed_slice_box};

use crate::encoder::bytes::put;

pub(crate) fn with_room<T>(capacity: usize) -> Result<Vec<T>> {
    let mut vec = Vec::new();
    vec.try_reserve_exact(capacity)?;
    Ok(vec)
}

pub(crate) fn zeroed<T: Zeroable>(len: usize) -> Result<Vec<T>> {
    // Zeroed memory from the allocator: pages that are new from the OS are not touched.
    try_zeroed_slice_box(len)
        .map(Vec::from)
        .map_err(|()| Error::MemoryAllocation)
}

/// Replaces what is at `position`, and appends the rest, for which there is room.
pub(crate) fn write_at(vec: &mut Vec<u8>, position: usize, mut bytes: &[u8]) {
    if let Some(used @ [_, ..]) = vec.get_mut(position..) {
        let replacing = bytes.split_off(..bytes.len().min(used.len()));
        put(used, replacing.unwrap_or_default());
    }
    if !bytes.is_empty() {
        vec.extend_from_slice(bytes);
    }
}

/// Drops `value` if there is no room for it, without allocating.
#[inline(always)]
pub(crate) fn push_within_capacity<T>(vec: &mut Vec<T>, value: T) {
    if vec.len() < vec.capacity() {
        vec.push(value);
    }
}

pub(crate) fn copied<T: Copy>(from: &[T]) -> Result<Vec<T>> {
    let mut vec = with_room(from.len())?;
    vec.extend_from_slice(from);
    Ok(vec)
}

pub(crate) fn make_room<T>(vec: &mut Vec<T>, capacity: usize) -> Result<()> {
    Ok(vec.try_reserve_exact(capacity.saturating_sub(vec.len()))?)
}

/// Empties `vec`, and makes room for `capacity` elements.
pub(crate) fn clear_for<T>(vec: &mut Vec<T>, capacity: usize) -> Result<()> {
    vec.clear();
    make_room(vec, capacity)
}

pub(crate) use crate::shared::Shared;

pub(crate) fn shared<T>(value: T) -> Result<Shared<T>> {
    Shared::try_new(value).ok_or(Error::MemoryAllocation)
}
