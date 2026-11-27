use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Link {
    Stopped,
    Disconnected,
    WaitingForAddress,
    Online,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    RestoreSavedStation,
    Associate,
    RestartDhcp,
}

pub(crate) struct Reconnect {
    link: Option<Link>,
    changed_at: Instant,
    last_attempt: Option<Instant>,
}

impl Reconnect {
    pub(crate) fn new(now: Instant) -> Self {
        Self {
            link: None,
            changed_at: now,
            last_attempt: None,
        }
    }

    pub(crate) fn observe(&mut self, link: Link, now: Instant) -> bool {
        if self.link == Some(link) {
            return false;
        }
        let was_waiting_for_address = self.link == Some(Link::WaitingForAddress);
        self.link = Some(link);
        self.changed_at = now;
        if was_waiting_for_address || matches!(link, Link::Online | Link::Stopped) {
            self.last_attempt = None;
        }
        true
    }

    pub(crate) fn retry(&mut self, now: Instant) -> Option<Action> {
        let link = self.link?;
        let retry_interval = if link == Link::WaitingForAddress {
            45
        } else {
            12
        };
        if self
            .last_attempt
            .is_some_and(|at| now.duration_since(at) < Duration::from_secs(retry_interval))
        {
            return None;
        }
        let age = now.duration_since(self.changed_at);
        let action = match link {
            Link::Stopped => Action::RestoreSavedStation,
            Link::Disconnected if age >= Duration::from_secs(2) => Action::Associate,
            Link::WaitingForAddress if age >= Duration::from_secs(45) => Action::RestartDhcp,
            _ => return None,
        };
        self.last_attempt = Some(now);
        Some(action)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allows_dhcp_to_finish_without_disrupting_the_link() {
        let now = Instant::now();
        let mut reconnect = Reconnect::new(now);
        reconnect.observe(Link::WaitingForAddress, now);
        assert_eq!(reconnect.retry(now + Duration::from_secs(15)), None);
        assert_eq!(reconnect.retry(now + Duration::from_secs(44)), None);
        assert_eq!(
            reconnect.retry(now + Duration::from_secs(45)),
            Some(Action::RestartDhcp)
        );
        assert_eq!(reconnect.retry(now + Duration::from_secs(89)), None);
        assert_eq!(
            reconnect.retry(now + Duration::from_secs(90)),
            Some(Action::RestartDhcp)
        );
        reconnect.observe(Link::Online, now + Duration::from_secs(91));
        assert_eq!(reconnect.retry(now + Duration::from_secs(140)), None);
    }

    #[test]
    fn a_link_loss_after_dhcp_retry_can_reassociate_promptly() {
        let now = Instant::now();
        let mut reconnect = Reconnect::new(now);
        reconnect.observe(Link::WaitingForAddress, now);
        assert_eq!(
            reconnect.retry(now + Duration::from_secs(45)),
            Some(Action::RestartDhcp)
        );
        reconnect.observe(Link::Disconnected, now + Duration::from_secs(46));
        assert_eq!(
            reconnect.retry(now + Duration::from_secs(48)),
            Some(Action::Associate)
        );
    }

    #[test]
    fn retries_association_without_restarting_a_running_station() {
        let now = Instant::now();
        let mut reconnect = Reconnect::new(now);
        reconnect.observe(Link::Stopped, now);
        assert_eq!(reconnect.retry(now), Some(Action::RestoreSavedStation));
        reconnect.observe(Link::Disconnected, now);
        assert_eq!(reconnect.retry(now + Duration::from_secs(11)), None);
        assert_eq!(
            reconnect.retry(now + Duration::from_secs(12)),
            Some(Action::Associate)
        );
        reconnect.observe(Link::Online, now + Duration::from_secs(13));
        reconnect.observe(Link::Disconnected, now + Duration::from_secs(90));
        assert_eq!(reconnect.retry(now + Duration::from_secs(91)), None);
        assert_eq!(
            reconnect.retry(now + Duration::from_secs(92)),
            Some(Action::Associate)
        );
    }
}
