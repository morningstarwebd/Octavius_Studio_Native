//! Injectable exponential backoff (source `caption_engine/retry.py`).
//! Uses a sleeper function so tests never wait.

use std::time::Duration;

pub fn default_sleeper(d: Duration) {
    if !d.is_zero() {
        std::thread::sleep(d);
    }
}

/// Retry until `max_retries` attempts have been made (source semantics:
/// `retries >= max_retries` re-raises, so `max_retries` is the attempt count).
pub fn retry_with_backoff<T, E, F, S>(
    max_retries: usize,
    base_delay: Duration,
    factor: f64,
    mut op: F,
    sleep: &S,
) -> Result<T, E>
where
    F: FnMut() -> Result<T, E>,
    S: Fn(Duration),
{
    let mut attempts = 0usize;
    let mut delay = base_delay.as_secs_f64();
    loop {
        match op() {
            Ok(v) => return Ok(v),
            Err(e) => {
                attempts += 1;
                if attempts >= max_retries.max(1) {
                    return Err(e);
                }
                let d = Duration::from_secs_f64(delay.max(0.0));
                sleep(d);
                delay *= factor;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn t074_retry_success_first() {
        let calls = RefCell::new(0);
        let delays = RefCell::new(Vec::new());
        let sleeper = |d: Duration| delays.borrow_mut().push(d);
        let r: Result<u8, ()> = retry_with_backoff(3, Duration::from_secs(1), 2.0, || {
            *calls.borrow_mut() += 1;
            Ok(7)
        }, &sleeper);
        assert_eq!(r, Ok(7));
        assert_eq!(*calls.borrow(), 1);
        assert!(delays.borrow().is_empty());
    }

    #[test]
    fn t075_retry_success_second() {
        let calls = RefCell::new(0);
        let sleeper = |_: Duration| {};
        let r: Result<u8, u8> = retry_with_backoff(3, Duration::ZERO, 2.0, || {
            let n = { *calls.borrow_mut() += 1; *calls.borrow() };
            if n < 2 { Err(1) } else { Ok(9) }
        }, &sleeper);
        assert_eq!(r, Ok(9));
        assert_eq!(*calls.borrow(), 2);
    }

    #[test]
    fn t076_retry_exhausted_reraises() {
        let calls = RefCell::new(0);
        let sleeper = |_: Duration| {};
        let r: Result<(), &str> = retry_with_backoff(3, Duration::ZERO, 2.0, || {
            *calls.borrow_mut() += 1;
            Err("last")
        }, &sleeper);
        assert_eq!(r, Err("last"));
        assert_eq!(*calls.borrow(), 3);
    }

    #[test]
    fn t077_retry_backoff_sequence() {
        let delays = RefCell::new(Vec::new());
        let sleeper = |d: Duration| delays.borrow_mut().push(d.as_secs_f64());
        let r: Result<(), u8> = retry_with_backoff(4, Duration::from_secs(1), 2.0, || Err(0), &sleeper);
        assert!(r.is_err());
        assert_eq!(*delays.borrow(), vec![1.0, 2.0, 4.0]);
    }
}
