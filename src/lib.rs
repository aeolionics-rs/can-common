// SPDX-FileCopyrightText: 2026-2026. Aeolionics, LLC
//
// SPDX-License-Identifier: MIT OR Apache-2.0

//! What CAN controller drivers share, whatever traits they implement
//! (can-hal's, embedded-can's) and whatever controller they drive:
//!
//! - [`ordering`]: transmissions outstanding in the controller, reported in
//!   the order they were handed over whatever order they finish in;
//! - [`queue`]: a bounded first-in, first-out queue, `const`-constructible,
//!   for the events an interrupt handler leaves for the channel;
//! - [`timing`]: the bit-timing solver, for any controller's field ranges;
//! - [`Clock`]: the source of timestamps and timeouts a driver is given;
//! - [`Warning`]: whether an error counter is at the warning level, and who
//!   waits for it to change;
//! - [`Counts`]: running counts of frames and failures, for statistics.
//!
//! It uses no CAN trait crate's types: a driver maps [`ordering::Done`] and
//! [`timing::Segments`] to those of the traits it implements.

#![no_std]

#[cfg(test)]
extern crate std;

pub mod ordering;
pub mod queue;
pub mod timing;

mod warning;

pub use warning::Warning;

use core::time::Duration;

/// A source of time for timestamps and timeouts.
///
/// Its [`now`](Self::now) is read in the interrupt handler, to stamp the
/// frames received and the transmissions sent.
pub trait Clock {
    /// A point in time.
    type Instant: Clone + Send + 'static;
    /// The time now.
    fn now() -> Self::Instant;
    /// The time `timeout` from now.
    fn deadline(timeout: Duration) -> Self::Instant;
    /// Whether `deadline` has passed.
    fn has_passed(deadline: &Self::Instant) -> bool;
}

/// Running counts of what a channel received, sent, dropped and failed.
///
/// The counts are `u64`, as can-hal's statistics are, so none reaches its
/// limit in practice: at 20,000 frames a second, a count takes about 29
/// million years to pass [`u64::MAX`]. A driver adds to them with the methods
/// below, which wrap, so that no count can panic in an interrupt handler.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Counts {
    /// Frames received.
    pub rx_frames: u64,
    /// Frames sent.
    pub tx_frames: u64,
    /// Frames received but lost before the caller took them: no room left
    /// for them, or the controller's receive FIFO overrunning.
    pub rx_dropped: u64,
    /// Of those, the ones the controller's receive FIFO lost, full.
    pub rx_overruns: u64,
    /// Transmissions that failed.
    pub tx_failed: u64,
    /// Bus errors seen.
    pub bus_errors: u64,
}

impl Counts {
    /// All zero.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            rx_frames: 0,
            tx_frames: 0,
            rx_dropped: 0,
            rx_overruns: 0,
            tx_failed: 0,
            bus_errors: 0,
        }
    }

    /// Counts a frame received.
    pub const fn received(&mut self) {
        self.rx_frames = self.rx_frames.wrapping_add(1);
    }

    /// Counts a frame sent.
    pub const fn sent(&mut self) {
        self.tx_frames = self.tx_frames.wrapping_add(1);
    }

    /// Counts a frame received with no room left for it.
    pub const fn dropped(&mut self) {
        self.rx_dropped = self.rx_dropped.wrapping_add(1);
    }

    /// Counts a frame the controller's receive FIFO lost: as dropped, and
    /// among those as an overrun, as can-hal's statistics count it.
    pub const fn overrun(&mut self) {
        self.rx_dropped = self.rx_dropped.wrapping_add(1);
        self.rx_overruns = self.rx_overruns.wrapping_add(1);
    }

    /// Counts a transmission that failed.
    pub const fn failed(&mut self) {
        self.tx_failed = self.tx_failed.wrapping_add(1);
    }

    /// Counts a bus error.
    pub const fn bus_error(&mut self) {
        self.bus_errors = self.bus_errors.wrapping_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_method_counts_its_fields() {
        let mut counts = Counts::new();
        counts.received();
        counts.sent();
        counts.sent();
        counts.dropped();
        counts.dropped();
        counts.dropped();
        counts.overrun();
        counts.failed();
        counts.bus_error();
        counts.bus_error();
        assert_eq!(
            counts,
            Counts {
                rx_frames: 1,
                tx_frames: 2,
                // Three dropped, and the overrun.
                rx_dropped: 4,
                rx_overruns: 1,
                tx_failed: 1,
                bus_errors: 2,
            }
        );
    }

    #[test]
    fn counts_wrap() {
        let mut counts = Counts {
            rx_frames: u64::MAX,
            tx_frames: u64::MAX,
            // dropped() and overrun() both add to it.
            rx_dropped: u64::MAX - 1,
            rx_overruns: u64::MAX,
            tx_failed: u64::MAX,
            bus_errors: u64::MAX,
        };
        counts.received();
        counts.sent();
        counts.dropped();
        counts.overrun();
        counts.failed();
        counts.bus_error();
        assert_eq!(counts, Counts::new());
    }
}
