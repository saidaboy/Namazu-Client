//! Measures what the one-line readouts show: frames, clicks and the server's ticks.

use std::{collections::VecDeque, time::Duration};

use client_presentation::environment::TimeSync;

/// How long frames are counted before the FPS readout changes.
const FPS_WINDOW: Duration = Duration::from_millis(500);

/// Counts drawn frames over [`FPS_WINDOW`].
#[derive(Default)]
pub(super) struct FrameCounter {
    elapsed: Duration,
    frames: u32,
    shown: Option<u32>,
}

impl FrameCounter {
    pub(super) fn sample(&mut self, delta: Duration) -> Option<u32> {
        self.elapsed = self.elapsed.saturating_add(delta);
        self.frames = self.frames.saturating_add(1);
        if self.elapsed >= FPS_WINDOW {
            self.shown = Some((f64::from(self.frames) / self.elapsed.as_secs_f64()).round() as u32);
            self.elapsed = Duration::ZERO;
            self.frames = 0;
        }
        self.shown
    }
}

/// Counts presses over the last second.
#[derive(Default)]
pub(super) struct ClickCounter(VecDeque<Duration>);

impl ClickCounter {
    pub(super) fn sample(&mut self, now: Duration, presses: usize) -> u32 {
        self.0.extend(std::iter::repeat_n(now, presses));
        while self
            .0
            .front()
            .is_some_and(|at| now.saturating_sub(*at) >= Duration::from_secs(1))
        {
            self.0.pop_front();
        }
        self.0.len() as u32
    }
}

/// Full speed, which no estimate passes.
const FULL_TPS: f64 = 20.0;
/// How long a time packet counts towards the estimate.
const TPS_WINDOW_SECONDS: f64 = 10.0;
/// A server this much later than its usual packet has no known speed any more.
const SILENCE_SECONDS: f64 = 15.0;

/// Estimates the server's speed from its time packets, since Bedrock never sends one.
///
/// A running day advances by the ticks the server ran. A stopped day tells nothing, but servers
/// translated from Java still send the time every 20 ticks.
#[derive(Default)]
pub(super) struct TickMeter {
    session: u64,
    packets: VecDeque<TimeSync>,
}

impl TickMeter {
    /// Ticks each second times ten, once two packets allow an estimate.
    pub(super) fn sample(
        &mut self,
        session: u64,
        latest: Option<TimeSync>,
        now: f64,
    ) -> Option<u32> {
        if self.session != session {
            self.session = session;
            self.packets.clear();
        }
        let latest = latest?;
        match self.packets.back() {
            Some(last) if last.number == latest.number => {}
            Some(last) => {
                let ticks = f64::from(latest.ticks) - f64::from(last.ticks);
                let seconds = latest.received_seconds - last.received_seconds;
                // A time command or a slept night is a jump, not speed.
                if ticks < 0.0 || ticks > seconds * FULL_TPS + FULL_TPS * 2.0 {
                    self.packets.clear();
                }
                self.packets.push_back(latest);
            }
            None => self.packets.push_back(latest),
        }
        while self.packets.len() > 2 && self.packets[1].received_seconds < now - TPS_WINDOW_SECONDS
        {
            self.packets.pop_front();
        }
        self.estimate(now)
            .map(|tps| (tps.min(FULL_TPS) * 10.0).round() as u32)
    }

    fn estimate(&self, now: f64) -> Option<f64> {
        let (first, last) = (self.packets.front()?, self.packets.back()?);
        let intervals = self.packets.len() as f64 - 1.0;
        let seconds = last.received_seconds - first.received_seconds;
        if intervals < 1.0 || seconds < 0.5 {
            return None;
        }
        let advanced = f64::from(last.ticks) - f64::from(first.ticks);
        let ticks = if advanced > 0.0 {
            advanced
        } else {
            let shortest = self
                .packets
                .iter()
                .zip(self.packets.iter().skip(1))
                .map(|(one, next)| next.received_seconds - one.received_seconds)
                .fold(f64::INFINITY, f64::min);
            // Only a packet each second marks Java's 20-tick beat.
            if intervals < 2.0 || !(0.8..=1.5).contains(&shortest) {
                return None;
            }
            intervals * FULL_TPS
        };
        let silence = now - last.received_seconds;
        if silence > SILENCE_SECONDS.max(3.0 * seconds / intervals) {
            return None;
        }
        // A packet that is late already shows a slow server before it arrives.
        let overdue = (ticks + ticks / intervals) / (now - first.received_seconds - 0.25);
        Some(if silence > 0.5 {
            (ticks / seconds).min(overdue)
        } else {
            ticks / seconds
        })
    }
}
