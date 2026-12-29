//! The replies whose octets generated code reads in place, and when they go
//! (ADR 0018 section 3).

/// What a reply counts for beside its octets, so that many short ones count too.
const REPLY_CHARGE: u64 = 64;

/// Replies whose octets generated code reads in place (ADR 0018 section 3).
/// Generated code reads `held` through a pointer in the activation's services.
#[repr(C)]
#[derive(Default)]
pub struct ReplyArenaV1 {
    /// What the replies held now count for: their octets, and a fixed charge each.
    held: u64,
    replies: Vec<Box<[u8]>>,
}

impl ReplyArenaV1 {
    /// Where generated code reads [`Self::held`].
    pub const HELD: i32 = std::mem::offset_of!(ReplyArenaV1, held) as i32;

    fn charge(reply: &[u8]) -> u64 {
        reply.len() as u64 + REPLY_CHARGE
    }

    /// The only way in. The octets do not move until they are released.
    pub fn push(&mut self, bytes: Vec<u8>) -> &[u8] {
        self.held += Self::charge(&bytes);
        self.replies.push(bytes.into_boxed_slice());
        self.replies.last().expect("the reply just stored")
    }

    pub fn held(&self) -> u64 {
        self.held
    }

    pub fn count(&self) -> u64 {
        self.replies.len() as u64
    }

    /// Release every reply after the first `count`. The caller knows that no
    /// activation that received one of them is still running.
    pub fn release_above(&mut self, count: u64) {
        let from = self.replies.len().min(count as usize);
        for reply in self.replies.drain(from..) {
            self.held -= Self::charge(&reply);
        }
    }

    /// Under stress a release keeps the memory and spoils the octets, so an
    /// address that some place still holds reads what no program wrote.
    #[cfg(feature = "loop-release-stress")]
    pub fn poison_above(&mut self, count: u64) {
        for reply in self.replies.iter_mut().skip(count as usize) {
            reply.fill(0xff);
        }
    }

    #[cfg(test)]
    pub(super) fn last(&self) -> Option<&[u8]> {
        self.replies.last().map(AsRef::as_ref)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Promise class: durable invariant. A release takes back exactly what the
    /// released replies added, an empty one included, and an older reply keeps
    /// its place and its octets.
    #[test]
    fn a_release_takes_back_what_the_newer_replies_count_for() {
        let mut arena = ReplyArenaV1::default();
        let older = arena.push(b"older".to_vec()).as_ptr();
        let (held, count) = (arena.held(), arena.count());
        for reply in [&b""[..], b"newer", &[7; 5000]] {
            let before = arena.held();
            arena.push(reply.to_vec());
            assert!(arena.held() > before, "a reply of {} octets", reply.len());
        }
        arena.release_above(count + 1);
        assert_eq!(arena.count(), count + 1);
        arena.release_above(count);
        assert_eq!((arena.held(), arena.count()), (held, count));
        assert_eq!(arena.last(), Some(&b"older"[..]));
        assert_eq!(arena.last().map(<[u8]>::as_ptr), Some(older));
        // More than there are releases none.
        arena.release_above(count + 9);
        assert_eq!((arena.held(), arena.count()), (held, count));
        arena.release_above(0);
        assert_eq!((arena.held(), arena.count()), (0, 0));
    }
}
