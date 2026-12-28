//! Wakes the interface's task when the engine has news, or a time is up.

use std::future::Future;
use std::pin::Pin;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll, Waker};
use std::time::Instant;

#[derive(Default)]
pub struct Wake {
    due: AtomicBool,
    task: Mutex<Option<Waker>>,
}

impl Wake {
    /// From any thread, and before anyone waits.
    pub fn wake(&self) {
        self.due.store(true, Ordering::Release);
        let task = self.task.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(task) = task {
            task.wake();
        }
    }

    /// Until the next [`Self::wake`], or `until`.
    pub async fn wait(&self, until: Option<Instant>) {
        let sleep = until.map(|at| Box::pin(zgx::timer::sleep_until(at)));
        Waiting { wake: self, sleep }.await;
    }
}

struct Waiting<'a, S> {
    wake: &'a Wake,
    sleep: Option<Pin<Box<S>>>,
}

impl<S: Future<Output = ()>> Future for Waiting<'_, S> {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        // Kept before looking, so a wake in between is not lost.
        *self.wake.task.lock().unwrap_or_else(|e| e.into_inner()) = Some(cx.waker().clone());
        if self.wake.due.swap(false, Ordering::AcqRel) {
            return Poll::Ready(());
        }
        match &mut self.sleep {
            Some(sleep) => sleep.as_mut().poll(cx),
            None => Poll::Pending,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wake_before_anyone_waits_is_kept() {
        let wake = Wake::default();
        wake.wake();
        let mut cx = Context::from_waker(Waker::noop());
        let mut first = std::pin::pin!(wake.wait(None));
        assert_eq!(first.as_mut().poll(&mut cx), Poll::Ready(()));
        let mut second = std::pin::pin!(wake.wait(None));
        assert_eq!(second.as_mut().poll(&mut cx), Poll::Pending);
        wake.wake();
        assert_eq!(second.as_mut().poll(&mut cx), Poll::Ready(()));
    }
}
