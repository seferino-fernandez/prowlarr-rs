//! Defines how [`Commands::wait`](super::Commands::wait) polls a command.

use std::future::Future;
use std::time::Duration;

use tokio::time::Instant;

use crate::models::{Command, CommandStatus};
use crate::{Error, Result};

/// How often, and for how long, to read a command while waiting for it.
///
/// Built only by [`CommandWaitOptions::new`], so the poll interval is never
/// zero and never longer than the timeout.
///
/// # Examples
///
/// ```
/// use std::time::Duration;
///
/// use prowlarr_core::CommandWaitOptions;
///
/// let options = CommandWaitOptions::new(Duration::from_secs(1), Duration::from_secs(60))?;
/// assert_eq!(options.poll_interval(), Duration::from_secs(1));
/// assert_eq!(options.timeout(), Duration::from_secs(60));
/// assert!(CommandWaitOptions::new(Duration::ZERO, Duration::from_secs(1)).is_err());
/// # Ok::<(), prowlarr_core::Error>(())
/// ```
///
/// ```compile_fail
/// use std::time::Duration;
///
/// let options = prowlarr_core::CommandWaitOptions {
///     poll_interval: Duration::ZERO,
///     timeout: Duration::ZERO,
/// };
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CommandWaitOptions {
    poll_interval: Duration,
    timeout: Duration,
}

impl CommandWaitOptions {
    /// Validates a poll interval and a timeout.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] when `poll_interval` is zero or longer
    /// than `timeout`.
    pub fn new(poll_interval: Duration, timeout: Duration) -> Result<Self> {
        if poll_interval.is_zero() {
            return Err(Error::InvalidInput {
                field: "poll_interval",
                message: "must be greater than zero".to_string(),
            });
        }
        if poll_interval > timeout {
            return Err(Error::InvalidInput {
                field: "poll_interval",
                message: "must not be longer than the timeout".to_string(),
            });
        }
        Ok(Self {
            poll_interval,
            timeout,
        })
    }

    /// Returns the time between status reads.
    #[must_use]
    pub const fn poll_interval(self) -> Duration {
        self.poll_interval
    }

    /// Returns how long to wait for the command to finish.
    #[must_use]
    pub const fn timeout(self) -> Duration {
        self.timeout
    }
}

/// Reads a command with `read` until it finishes or `options.timeout`
/// elapses, and returns the last record read.
///
/// The first read always completes, so there is a record to return even when
/// that read alone outlasts the timeout.
pub(super) async fn poll_until_finished<R, F>(
    options: CommandWaitOptions,
    mut read: R,
) -> Result<Command>
where
    R: FnMut() -> F,
    F: Future<Output = Result<Command>>,
{
    let started = Instant::now();
    let mut last = read().await?;
    if is_finished(&last) {
        return Ok(last);
    }
    let remaining = options.timeout.saturating_sub(started.elapsed());
    let polling = async {
        loop {
            tokio::time::sleep(options.poll_interval).await;
            last = read().await?;
            if is_finished(&last) {
                return Ok(());
            }
        }
    };
    match tokio::time::timeout(remaining, polling).await {
        Ok(Err(error)) => Err(error),
        Ok(Ok(())) | Err(_) => Ok(last),
    }
}

fn is_finished(command: &Command) -> bool {
    command
        .status
        .as_ref()
        .is_some_and(CommandStatus::is_finished)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::CommandWaitOptions;
    use crate::Error;

    #[test]
    fn a_zero_poll_interval_is_invalid_input() {
        assert!(matches!(
            CommandWaitOptions::new(Duration::ZERO, Duration::from_secs(1)),
            Err(Error::InvalidInput {
                field: "poll_interval",
                ..
            })
        ));
    }

    #[test]
    fn a_poll_interval_longer_than_the_timeout_is_invalid_input() {
        assert!(matches!(
            CommandWaitOptions::new(Duration::from_secs(2), Duration::from_secs(1)),
            Err(Error::InvalidInput {
                field: "poll_interval",
                ..
            })
        ));
    }
}
