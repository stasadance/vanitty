//! Writes files off the UI thread, in the order they were handed over.

use std::sync::mpsc::{Sender, channel};
use std::thread;

type Job = Box<dyn FnOnce() + Send>;

/// A thread that runs one job after the other.
pub struct Writer(Sender<Job>);

impl Writer {
    pub fn start() -> Self {
        let (sender, jobs) = channel::<Job>();
        thread::spawn(move || {
            for job in jobs {
                job();
            }
        });
        Self(sender)
    }

    pub fn run(&self, job: impl FnOnce() + Send + 'static) {
        // Fails only when an earlier job panicked and took the thread along.
        if self.0.send(Box::new(job)).is_err() {
            log::error!("nothing can be saved anymore");
        }
    }

    /// Waits until all jobs so far are done, as before quitting.
    pub fn finish(&self) {
        let (sender, done) = channel();
        self.run(move || {
            let _ = sender.send(());
        });
        // An error means the thread is gone, so there's nothing to wait for.
        let _ = done.recv();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use super::*;

    #[test]
    fn jobs_run_in_order() {
        let writer = Writer::start();
        let done = Arc::new(Mutex::new(Vec::new()));
        for number in 0..5 {
            let done = done.clone();
            writer.run(move || {
                thread::sleep(Duration::from_millis(5 - number));
                done.lock().unwrap().push(number);
            });
        }
        writer.finish();
        assert_eq!(*done.lock().unwrap(), [0, 1, 2, 3, 4]);
    }
}
