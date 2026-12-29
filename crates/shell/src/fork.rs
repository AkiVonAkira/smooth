//! What makes this build ours and not upstream's.

/// The releases of upstream lack what is in FORK.md, so none of them may take the place of this program.
pub const UPDATES: bool = false;

#[cfg(test)]
mod tests {
    use crate::jobs::{Link, Msg};
    use crate::update::{look, Answer};
    /// The answer is there at once, so nobody was asked for it.
    #[test]
    fn no_release_of_upstream_is_looked_for() {
        let (link, answers) = Link::new(0);
        look(&link);
        assert!(matches!(answers.try_recv(), Ok(Msg::Release(Answer::Nothing))));
    }
}
