//! A shared value whose allocation may be refused. Stable Rust has no `Arc::try_new`.

use core::marker::PhantomData;
use core::ops::Deref;
use core::ptr::NonNull;
use core::sync::atomic::{AtomicUsize, Ordering, fence};

struct Inner<T> {
    count: AtomicUsize,
    value: T,
}

/// What the encoder needs of `Arc`: clones, and the value.
pub(crate) struct Shared<T> {
    inner: NonNull<Inner<T>>,
    owns: PhantomData<Inner<T>>,
}

// SAFETY: as for `Arc`. The value is shared between threads and dropped on any of them.
unsafe impl<T: Send + Sync> Send for Shared<T> {}
// SAFETY: as above.
unsafe impl<T: Send + Sync> Sync for Shared<T> {}

impl<T> Shared<T> {
    /// `None` if the allocator refuses.
    pub(crate) fn try_new(value: T) -> Option<Self> {
        let storage = crate::try_new_uninit::<Inner<T>>()?;
        let inner = Box::write(
            storage,
            Inner {
                count: AtomicUsize::new(1),
                value,
            },
        );
        // `Drop` gives the allocation back to a `Box`.
        let inner = NonNull::new(Box::into_raw(inner))?;
        Some(Self {
            inner,
            owns: PhantomData,
        })
    }

    fn inner(&self) -> &Inner<T> {
        // SAFETY: the allocation lives as long as a handle to it does.
        unsafe { self.inner.as_ref() }
    }
}

impl<T> Clone for Shared<T> {
    fn clone(&self) -> Self {
        // As `Arc` does: so many handles can only come from leaking them.
        if self.inner().count.fetch_add(1, Ordering::Relaxed) > isize::MAX as usize {
            std::process::abort();
        }
        Self {
            inner: self.inner,
            owns: PhantomData,
        }
    }
}

impl<T> Drop for Shared<T> {
    fn drop(&mut self) {
        if self.inner().count.fetch_sub(1, Ordering::Release) != 1 {
            return;
        }
        // What the other handles did to the value happens before it is dropped.
        fence(Ordering::Acquire);
        // SAFETY: this is the last handle, and the allocation came from a `Box`.
        drop(unsafe { Box::from_raw(self.inner.as_ptr()) });
    }
}

impl<T> Deref for Shared<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.inner().value
    }
}
