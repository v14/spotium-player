//! Whether there is a network, for what waits for it: a picture that could
//! not be loaded is loaded once it is back.

use std::future::Future;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Poll, Waker};
use std::time::{Duration, Instant};

/// A picture that fails waits this long before its second go. By then a
/// network that just went is known to have gone.
const AGAIN: Duration = Duration::from_secs(2);

pub struct Line {
    on: AtomicBool,
    waiting: Mutex<Vec<Waker>>,
}

impl Default for Line {
    fn default() -> Self {
        Self {
            on: AtomicBool::new(true),
            waiting: Mutex::default(),
        }
    }
}

impl Line {
    pub fn is_on(&self) -> bool {
        self.on.load(Ordering::Acquire)
    }

    pub fn set(&self, on: bool) {
        self.on.store(on, Ordering::Release);
        if on {
            let mut waiting = self.waiting.lock().unwrap_or_else(|e| e.into_inner());
            for waker in std::mem::take(&mut *waiting) {
                waker.wake();
            }
        }
    }

    /// Until there is a network.
    pub async fn up(&self) {
        std::future::poll_fn(|cx| {
            let mut waiting = self.waiting.lock().unwrap_or_else(|e| e.into_inner());
            if self.is_on() {
                return Poll::Ready(());
            }
            if !waiting.iter().any(|waker| waker.will_wake(cx.waker())) {
                waiting.push(cx.waker().clone());
            }
            Poll::Pending
        })
        .await;
    }

    /// `load`, and once more after a moment and with a network if it fails.
    pub async fn twice<T, F>(&self, load: impl Fn() -> F) -> Result<T, String>
    where
        F: Future<Output = Result<T, String>>,
    {
        let first = load().await;
        if first.is_ok() {
            return first;
        }
        zgx::timer::sleep_until(Instant::now() + AGAIN).await;
        self.up().await;
        load().await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::task::Context;

    #[test]
    fn whoever_waits_for_the_network_goes_on_when_it_is_back() {
        let line = Line::default();
        let mut cx = Context::from_waker(Waker::noop());
        assert_eq!(
            std::pin::pin!(line.up()).as_mut().poll(&mut cx),
            Poll::Ready(())
        );
        line.set(false);
        let mut wait = std::pin::pin!(line.up());
        assert_eq!(wait.as_mut().poll(&mut cx), Poll::Pending);
        line.set(true);
        assert_eq!(wait.as_mut().poll(&mut cx), Poll::Ready(()));
    }

    #[test]
    fn a_picture_that_fails_is_loaded_again_after_the_network_is_back() {
        let line = Line::default();
        let goes = std::cell::Cell::new(0);
        let load = || {
            goes.set(goes.get() + 1);
            let answer = if line.is_on() {
                Ok(goes.get())
            } else {
                Err("no network".to_string())
            };
            async move { answer }
        };
        line.set(false);
        let mut cx = Context::from_waker(Waker::noop());
        let mut picture = std::pin::pin!(line.twice(load));
        assert_eq!(picture.as_mut().poll(&mut cx), Poll::Pending);
        std::thread::sleep(AGAIN + Duration::from_millis(100));
        assert_eq!(picture.as_mut().poll(&mut cx), Poll::Pending);
        assert_eq!(goes.get(), 1, "not while there is no network");
        line.set(true);
        assert_eq!(picture.as_mut().poll(&mut cx), Poll::Ready(Ok(2)));
    }
}
