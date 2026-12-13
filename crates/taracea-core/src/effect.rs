//! Effects the app asks the host to perform.
//!
//! Effects are requests, never direct access. The host decides whether the app
//! may perform them and returns asynchronous results as [`crate::Event::result`]
//! events, so the app's update loop stays a pure `event -> update` function.

/// A request from the app to its host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    /// Call an operation and deliver the result as a correlated event.
    Call {
        /// Correlation id, echoed by [`crate::Event::result`].
        id: u32,
        /// Operation name, such as `fs.list`.
        op: String,
        /// Operation parameters.
        params: String,
    },
    /// Navigate to a route owned by the host.
    Navigate {
        /// Destination route.
        route: String,
    },
    /// Show a transient notification.
    Notify {
        /// Message text.
        text: String,
    },
    /// Write text to the clipboard.
    Clipboard {
        /// Text to copy.
        text: String,
    },
    /// Open a host-owned dialog.
    Dialog {
        /// Dialog kind, such as `confirm` or `open-file`.
        kind: String,
        /// Dialog payload.
        payload: String,
    },
    /// Ask the host to deliver a tick event later.
    Schedule {
        /// Correlation id, echoed by the tick event.
        id: u32,
        /// Delay in milliseconds.
        after_ms: u64,
    },
}

/// An ordered list of effects produced by one update.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Effects(Vec<Effect>);

impl Effects {
    /// No effects.
    #[must_use]
    pub fn none() -> Self {
        Self(Vec::new())
    }

    /// A single call effect.
    #[must_use]
    pub fn call(id: u32, op: impl Into<String>, params: impl Into<String>) -> Self {
        Self(vec![Effect::Call {
            id,
            op: op.into(),
            params: params.into(),
        }])
    }

    /// A single navigation effect.
    #[must_use]
    pub fn navigate(route: impl Into<String>) -> Self {
        Self(vec![Effect::Navigate {
            route: route.into(),
        }])
    }

    /// Appends an effect.
    #[must_use]
    pub fn with(mut self, effect: Effect) -> Self {
        self.0.push(effect);
        self
    }

    /// Appends several effects.
    #[must_use]
    pub fn extend<I>(mut self, effects: I) -> Self
    where
        I: IntoIterator<Item = Effect>,
    {
        self.0.extend(effects);
        self
    }

    /// Returns the effects as a slice.
    #[must_use]
    pub fn as_slice(&self) -> &[Effect] {
        &self.0
    }

    /// Number of effects.
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether there are no effects.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Consumes the list and returns the effects.
    #[must_use]
    pub fn into_vec(self) -> Vec<Effect> {
        self.0
    }
}

impl From<Vec<Effect>> for Effects {
    fn from(effects: Vec<Effect>) -> Self {
        Self(effects)
    }
}

impl IntoIterator for Effects {
    type Item = Effect;
    type IntoIter = std::vec::IntoIter<Effect>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_a_call() {
        let effects = Effects::call(1, "fs.list", "/tmp");
        assert_eq!(effects.len(), 1);
        assert_eq!(
            effects.as_slice()[0],
            Effect::Call {
                id: 1,
                op: "fs.list".to_owned(),
                params: "/tmp".to_owned(),
            }
        );
    }

    #[test]
    fn chains_effects() {
        let effects = Effects::navigate("/files").with(Effect::Notify {
            text: "moved".to_owned(),
        });
        assert_eq!(effects.len(), 2);
    }
}
