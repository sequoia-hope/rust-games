//! Lock-free single-producer single-consumer (SPSC) ring buffer.
//!
//! Uses only `AtomicUsize` indices and an `UnsafeCell<[MaybeUninit<T>; N]>`
//! slot array: zero mutexes and zero heap allocations on `push` / `pop`.

use std::cell::UnsafeCell;
use std::marker::PhantomData;
use std::mem::MaybeUninit;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

struct RingInner<T, const N: usize> {
    /// Consumer read cursor in `0..(2 * N)`.
    head: AtomicUsize,
    /// Producer write cursor in `0..(2 * N)`.
    tail: AtomicUsize,
    buf: UnsafeCell<[MaybeUninit<T>; N]>,
}

impl<T, const N: usize> Drop for RingInner<T, N> {
    fn drop(&mut self) {
        // Exclusive access guaranteed because the final Arc dropped.
        let mut head = *self.head.get_mut();
        let tail = *self.tail.get_mut();
        let buf = self.buf.get_mut();
        let modulus = 2 * N;
        while head != tail {
            let slot = if head >= N { head - N } else { head };
            // SAFETY: Every slot in `[head, tail)` (mod 2*N) was initialized by
            // `RingProducer::push` and has not been popped by `RingConsumer::pop`.
            unsafe {
                buf[slot].assume_init_drop();
            }
            head += 1;
            if head == modulus {
                head = 0;
            }
        }
    }
}

/// Producer half of a lock-free SPSC ring buffer.
pub struct RingProducer<T, const N: usize> {
    inner: Arc<RingInner<T, N>>,
    /// Make `!Sync` so only one thread owns the producer handle at a time.
    _not_sync: PhantomData<*mut T>,
}

/// Consumer half of a lock-free SPSC ring buffer.
pub struct RingConsumer<T, const N: usize> {
    inner: Arc<RingInner<T, N>>,
    /// Make `!Sync` so only one thread owns the consumer handle at a time.
    _not_sync: PhantomData<*mut T>,
}

// SAFETY: Ownership of the single producer or single consumer handle can move
// across threads whenever `T: Send`. Concurrent access is partitioned strictly
// between the producer (`tail` writes, slot writes) and consumer (`head` writes,
// slot reads) synchronized via Release/Acquire atomics on `head` and `tail`.
unsafe impl<T: Send, const N: usize> Send for RingProducer<T, N> {}
unsafe impl<T: Send, const N: usize> Send for RingConsumer<T, N> {}

/// Creates a lock-free SPSC ring buffer with exact capacity `N`.
///
/// Panics if `N == 0` or `N > usize::MAX / 2`.
pub fn ring_buffer<T, const N: usize>() -> (RingProducer<T, N>, RingConsumer<T, N>) {
    assert!(
        N > 0 && N <= usize::MAX / 2,
        "ring capacity N must be in 1..=usize::MAX/2"
    );
    let inner = Arc::new(RingInner {
        head: AtomicUsize::new(0),
        tail: AtomicUsize::new(0),
        buf: UnsafeCell::new([const { MaybeUninit::uninit() }; N]),
    });
    (
        RingProducer {
            inner: Arc::clone(&inner),
            _not_sync: PhantomData,
        },
        RingConsumer {
            inner,
            _not_sync: PhantomData,
        },
    )
}

#[inline]
fn distance<const N: usize>(head: usize, tail: usize) -> usize {
    if tail >= head {
        tail - head
    } else {
        (2 * N) - head + tail
    }
}

#[inline]
fn slot_index<const N: usize>(cursor: usize) -> usize {
    if cursor >= N { cursor - N } else { cursor }
}

#[inline]
fn advance<const N: usize>(cursor: usize) -> usize {
    let next = cursor + 1;
    if next == 2 * N { 0 } else { next }
}

impl<T, const N: usize> RingProducer<T, N> {
    /// Pushes `value` into the ring buffer without blocking or allocating.
    /// Returns `Err(value)` if the buffer is currently full.
    #[inline]
    pub fn push(&mut self, value: T) -> Result<(), T> {
        let tail = self.inner.tail.load(Ordering::Relaxed);
        let head = self.inner.head.load(Ordering::Acquire);
        if distance::<N>(head, tail) == N {
            return Err(value);
        }
        let idx = slot_index::<N>(tail);
        // SAFETY: Because `distance(head, tail) < N`, slot `idx` is outside the
        // consumer's `[head, tail)` readable range, and `&mut self` guarantees
        // exclusive producer access without creating a whole-array reference.
        unsafe {
            let slot_ptr = self.inner.buf.get().cast::<MaybeUninit<T>>().add(idx);
            slot_ptr.write(MaybeUninit::new(value));
        }
        self.inner.tail.store(advance::<N>(tail), Ordering::Release);
        Ok(())
    }

    /// Number of items currently queued (approximate if consumer runs concurrently).
    #[inline]
    pub fn len(&self) -> usize {
        let tail = self.inner.tail.load(Ordering::Relaxed);
        let head = self.inner.head.load(Ordering::Acquire);
        distance::<N>(head, tail)
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    #[inline]
    pub fn is_full(&self) -> bool {
        self.len() == N
    }

    #[inline]
    pub const fn capacity(&self) -> usize {
        N
    }
}

impl<T, const N: usize> RingConsumer<T, N> {
    /// Pops the oldest queued item without blocking or allocating.
    #[inline]
    pub fn pop(&mut self) -> Option<T> {
        let head = self.inner.head.load(Ordering::Relaxed);
        let tail = self.inner.tail.load(Ordering::Acquire);
        if head == tail {
            return None;
        }
        let idx = slot_index::<N>(head);
        // SAFETY: Because `head != tail` observed with Acquire on `tail`, slot
        // `idx` was initialized by the producer before its Release store, and
        // `&mut self` guarantees exclusive consumer access without creating a
        // whole-array reference.
        let value = unsafe {
            let slot_ptr = self.inner.buf.get().cast::<MaybeUninit<T>>().add(idx);
            slot_ptr.read().assume_init()
        };
        self.inner.head.store(advance::<N>(head), Ordering::Release);
        Some(value)
    }

    /// Number of items currently available to pop.
    #[inline]
    pub fn len(&self) -> usize {
        let head = self.inner.head.load(Ordering::Relaxed);
        let tail = self.inner.tail.load(Ordering::Acquire);
        distance::<N>(head, tail)
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    #[inline]
    pub const fn capacity(&self) -> usize {
        N
    }
}
