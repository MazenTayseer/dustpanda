//! Something read again every so often on another thread, so reading it never holds up a
//! frame: the disk's free space, the apps that are open.

use egui::Context;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

pub struct Watch<T> {
    latest: Option<T>,
    /// When the latest reading came in.
    read_at: Option<Instant>,
    reading: Option<Receiver<T>>,
}

impl<T> Default for Watch<T> {
    fn default() -> Self {
        Watch {
            latest: None,
            read_at: None,
            reading: None,
        }
    }
}

impl<T: Send + 'static> Watch<T> {
    /// The latest reading, None before the first. Starts another with `read` when the
    /// latest is older than `every`. Call it each frame.
    pub fn poll(
        &mut self,
        ctx: &Context,
        every: Duration,
        read: impl FnOnce() -> T + Send + 'static,
    ) -> Option<&T> {
        if let Some(reading) = &self.reading {
            match reading.try_recv() {
                Ok(value) => {
                    self.latest = Some(value);
                    self.read_at = Some(Instant::now());
                    self.reading = None;
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    // The reading failed: keep what is known, and try again next time round.
                    self.read_at = Some(Instant::now());
                    self.reading = None;
                }
            }
        }
        if self.reading.is_none() && self.read_at.is_none_or(|at| at.elapsed() >= every) {
            let (send, reading) = channel();
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let _ = send.send(read());
                ctx.request_repaint();
            });
            self.reading = Some(reading);
        }
        self.latest.as_ref()
    }

    /// Reads again at the next poll, without waiting for its time.
    pub fn read_again(&mut self) {
        self.read_at = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reading_never_waits_and_is_kept_until_the_next() {
        let ctx = Context::default();
        let mut watch = Watch::default();
        let hour = Duration::from_secs(3600);
        let slow = || {
            std::thread::sleep(Duration::from_millis(50));
            1
        };
        let asked = Instant::now();
        assert_eq!(watch.poll(&ctx, hour, slow), None);
        assert!(asked.elapsed() < Duration::from_millis(40), "it waited");
        let wait_for = |watch: &mut Watch<i32>, value: i32| {
            let deadline = Instant::now() + Duration::from_secs(5);
            while watch.poll(&ctx, hour, move || value) != Some(&value) {
                assert!(Instant::now() < deadline, "no reading came");
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        wait_for(&mut watch, 1);
        // Not due yet, so still the same; due at once when asked for.
        assert_eq!(watch.poll(&ctx, hour, || 2), Some(&1));
        watch.read_again();
        wait_for(&mut watch, 2);
    }
}
