//! SIMD kernels and CPU dispatch helpers taken from Bun's `bun_highway` crate.
//!
//! Stable Rust has no function alignment attribute, so the dispatch helpers
//! below do not align their bodies to 64 bytes as upstream does.

pub mod unzstd;
pub mod zstd;
pub mod zstd_ladder;
pub mod zstd_stages;

pub use crate::with_bmi2;

/// Asks the CPU to bring the cache line of `item` into L1. Never faults, whatever the address.
#[inline(always)]
pub fn prefetch_read<T>(item: *const T) {
    cfg_select! {
        all(target_arch = "x86_64", not(miri)) => {
            // SAFETY: a prefetch is a hint; it does not dereference the pointer and cannot fault.
            unsafe {
                core::arch::x86_64::_mm_prefetch::<{ core::arch::x86_64::_MM_HINT_T0 }>(item.cast());
            }
        }
        all(target_arch = "aarch64", not(miri)) => {
            // SAFETY: as above. `core::arch::aarch64::_prefetch` is not stable yet.
            unsafe {
                core::arch::asm!(
                    "prfm pldl1keep, [{item}]",
                    item = in(reg) item,
                    options(nostack, preserves_flags, readonly),
                );
            }
        }
        _ => {
            let _ = item;
        }
    }
}

/// The same for a line that is going to be written: it comes in exclusive.
#[inline(always)]
pub fn prefetch_write<T>(item: *const T) {
    cfg_select! {
        all(target_arch = "x86_64", not(miri)) => {
            // SAFETY: as for `prefetch_read`.
            unsafe {
                core::arch::x86_64::_mm_prefetch::<{ core::arch::x86_64::_MM_HINT_ET0 }>(item.cast());
            }
        }
        all(target_arch = "aarch64", not(miri)) => {
            // SAFETY: as for `prefetch_read`.
            unsafe {
                core::arch::asm!(
                    "prfm pstl1keep, [{item}]",
                    item = in(reg) item,
                    options(nostack, preserves_flags, readonly),
                );
            }
        }
        _ => {
            let _ = item;
        }
    }
}

/// Compiles a function, and what is inlined into it, a second time for CPUs that have BMI2.
///
/// `|has_bmi2|` before the body names a `bool` that is constant in each of the two.
#[doc(hidden)]
#[macro_export]
macro_rules! with_bmi2 {
    (
        $(#[$meta:meta])*
        fn $name:ident$(<$lifetime:lifetime>)?($($arg:ident: $type:ty),* $(,)?) $(-> $result:ty)? $body:block
    ) => {
        $crate::with_bmi2! {
            $(#[$meta])*
            fn $name$(<$lifetime>)?($($arg: $type),*) $(-> $result)? |_has_bmi2| $body
        }
    };
    (
        $(#[$meta:meta])*
        fn $name:ident$(<$lifetime:lifetime>)?($($arg:ident: $type:ty),* $(,)?) $(-> $result:ty)?
        |$has_bmi2:ident| $body:block
    ) => {
        $(#[$meta])*
        #[inline(always)]
        fn $name$(<$lifetime>)?($($arg: $type),*) $(-> $result)? {
            #[inline(always)]
            fn body$(<$lifetime>)?($has_bmi2: bool, $($arg: $type),*) $(-> $result)? $body

            #[inline(never)]
            fn baseline$(<$lifetime>)?($($arg: $type),*) $(-> $result)? {
                body(false, $($arg),*)
            }

            #[cfg(all(target_arch = "x86_64", not(miri)))]
            if ::std::is_x86_feature_detected!("bmi2") {
                #[target_feature(enable = "bmi2")]
                #[inline(never)]
                fn bmi2$(<$lifetime>)?($($arg: $type),*) $(-> $result)? {
                    body(true, $($arg),*)
                }
                // SAFETY: the CPU has BMI2.
                return unsafe { bmi2($($arg),*) };
            }
            baseline($($arg),*)
        }
    };
}

/// The same for generic code, with BMI1 and LZCNT too. `run` and what it calls have to be `#[inline(always)]`.
#[inline(always)]
pub fn with_bmi2<R>(run: impl FnOnce() -> R) -> R {
    #[cfg(all(target_arch = "x86_64", not(miri)))]
    if is_x86_feature_detected!("bmi1")
        && is_x86_feature_detected!("bmi2")
        && is_x86_feature_detected!("lzcnt")
    {
        #[target_feature(enable = "bmi1,bmi2,lzcnt")]
        fn bmi2<R>(run: impl FnOnce() -> R) -> R {
            run()
        }
        // SAFETY: the CPU has the three features.
        return unsafe { bmi2(run) };
    }
    out_of_line(run)
}

/// The same with AVX2 too, for kernels that get inlined, and for wider stores to tables.
#[inline(always)]
pub fn with_avx2<R>(run: impl FnOnce() -> R) -> R {
    #[cfg(all(target_arch = "x86_64", not(miri)))]
    if is_x86_feature_detected!("avx2")
        && is_x86_feature_detected!("bmi1")
        && is_x86_feature_detected!("bmi2")
        && is_x86_feature_detected!("lzcnt")
    {
        #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt")]
        fn avx2<R>(run: impl FnOnce() -> R) -> R {
            run()
        }
        // SAFETY: the CPU has the four features.
        return unsafe { avx2(run) };
    }
    out_of_line(run)
}

/// In a function of its own, which is aligned: the speed of its loops does not depend on what is linked before it.
#[inline(never)]
pub fn out_of_line<R>(run: impl FnOnce() -> R) -> R {
    run()
}
