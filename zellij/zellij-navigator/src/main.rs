use std::collections::BTreeMap;
use std::time::Duration;

use zellij_tile::prelude::*;

#[derive(Default)]
struct State {
    wrap: bool,
    sync_tabs: bool,
    tab_count: usize,
    active_tab: Option<usize>,
}

register_plugin!(State);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Target {
    First,
    Previous,
    Next,
    Last,
}

impl Target {
    fn parse(s: &str) -> Option<Self> {
        match s {
            "first" => Some(Self::First),
            "previous" => Some(Self::Previous),
            "next" => Some(Self::Next),
            "last" => Some(Self::Last),
            _ => None,
        }
    }

    fn resolve(self, current: usize, len: usize, wrap: bool) -> Option<usize> {
        if len == 0 {
            return None;
        }
        let last = len - 1;
        Some(match self {
            Self::First => 0,
            Self::Last => last,
            Self::Previous if current == 0 => {
                if wrap {
                    last
                } else {
                    0
                }
            }
            Self::Previous => current - 1,
            Self::Next if current >= last => {
                if wrap {
                    0
                } else {
                    last
                }
            }
            Self::Next => current + 1,
        })
    }
}

fn order_sessions(mut sessions: Vec<(String, Duration)>) -> Vec<String> {
    // `creation_time` is the session age, so the oldest has the largest one.
    sessions.sort_by(|(a_name, a_age), (b_name, b_age)| b_age.cmp(a_age).then(a_name.cmp(b_name)));
    sessions.into_iter().map(|(name, _)| name).collect()
}

impl State {
    /// Fetched on demand because `SessionUpdate` only carries the current session.
    fn navigate_session(&self, target: Target) {
        let Ok(snapshot) = get_session_list() else {
            return;
        };
        let Some(current) = snapshot
            .live_sessions
            .iter()
            .find(|s| s.is_current_session)
            .map(|s| s.name.clone())
        else {
            return;
        };
        let sessions = order_sessions(
            snapshot
                .live_sessions
                .iter()
                .map(|s| (s.name.clone(), s.creation_time))
                .collect(),
        );
        let Some(idx) = sessions.iter().position(|s| *s == current) else {
            return;
        };
        if let Some(name) = target
            .resolve(idx, sessions.len(), self.wrap)
            .and_then(|i| sessions.get(i))
            .filter(|name| **name != current)
        {
            switch_session_with_focus(name, self.synced_tab(&snapshot.live_sessions, name), None);
        }
    }

    /// Current tab index, clamped to the target session tab count.
    fn synced_tab(&self, sessions: &[SessionInfo], target: &str) -> Option<usize> {
        if !self.sync_tabs {
            return None;
        }
        let idx = self.active_tab?;
        let count = sessions.iter().find(|s| s.name == target)?.tabs.len();
        count.checked_sub(1).map(|last| idx.min(last))
    }

    fn navigate_tab(&self, target: Target) {
        let Some(idx) = self.active_tab else {
            return;
        };
        if let Some(new) = target
            .resolve(idx, self.tab_count, self.wrap)
            .filter(|new| *new != idx)
        {
            switch_tab_to(new as u32 + 1);
        }
    }
}

impl ZellijPlugin for State {
    fn load(&mut self, configuration: BTreeMap<String, String>) {
        self.wrap = configuration.get("wrap").is_some_and(|v| v == "true");
        self.sync_tabs = configuration.get("sync_tabs").is_some_and(|v| v == "true");
        request_permission(&[
            PermissionType::ReadApplicationState,
            PermissionType::ChangeApplicationState,
        ]);
        subscribe(&[
            EventType::PermissionRequestResult,
            EventType::TabUpdate,
        ]);
    }

    fn update(&mut self, event: Event) -> bool {
        match event {
            // Unselectable panes cannot answer the permission prompt.
            Event::PermissionRequestResult(PermissionStatus::Granted) => {
                set_selectable(false);
                hide_self();
            }
            Event::TabUpdate(tabs) => {
                self.tab_count = tabs.len();
                self.active_tab = tabs.iter().find(|t| t.active).map(|t| t.position);
            }
            _ => {}
        }
        false
    }

    fn pipe(&mut self, message: PipeMessage) -> bool {
        let Some((target, kind)) = message.name.split_once('-') else {
            return false;
        };
        let Some(target) = Target::parse(target) else {
            return false;
        };
        match kind {
            "session" => self.navigate_session(target),
            "tab" => self.navigate_tab(target),
            _ => {}
        }
        false
    }

    fn render(&mut self, _rows: usize, _cols: usize) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_without_wrap_clamps() {
        assert_eq!(Target::Previous.resolve(0, 3, false), Some(0));
        assert_eq!(Target::Next.resolve(2, 3, false), Some(2));
        assert_eq!(Target::Next.resolve(0, 3, false), Some(1));
    }

    #[test]
    fn resolve_with_wrap_cycles() {
        assert_eq!(Target::Previous.resolve(0, 3, true), Some(2));
        assert_eq!(Target::Next.resolve(2, 3, true), Some(0));
    }

    #[test]
    fn resolve_ends() {
        assert_eq!(Target::First.resolve(1, 3, false), Some(0));
        assert_eq!(Target::Last.resolve(1, 3, false), Some(2));
        assert_eq!(Target::Last.resolve(0, 0, false), None);
    }

    #[test]
    fn sessions_oldest_first() {
        let sessions = vec![
            ("b".to_string(), Duration::from_secs(10)),
            ("a".to_string(), Duration::from_secs(100)),
            ("c".to_string(), Duration::from_secs(10)),
        ];
        assert_eq!(order_sessions(sessions), ["a", "b", "c"]);
    }
}
