//! Who may see a channel, worked out as Discord does.

const ADMINISTRATOR: u64 = 1 << 3;
const VIEW_CHANNEL: u64 = 1 << 10;

/// What a channel changes for a role or a person.
pub struct Overwrite {
    pub id: u64,
    pub allow: u64,
    pub deny: u64,
}

/// Whether a member with `mine` of the server's `roles` (each an id and its permissions) sees a
/// channel with `overwrites`.
pub fn sees(guild: u64, me: u64, mine: &[u64], roles: &[(u64, u64)], overwrites: &[Overwrite]) -> bool {
    // Everyone has the role with the server's own id.
    let has = |role: u64| role == guild || mine.contains(&role);
    let base = roles.iter().filter(|(role, _)| has(*role)).fold(0, |all, (_, bits)| all | bits);
    if base & ADMINISTRATOR != 0 {
        return true;
    }
    let change = |bits: u64, of: &dyn Fn(u64) -> bool| {
        let (allow, deny) = overwrites.iter().filter(|over| of(over.id)).fold((0, 0), |(allow, deny), over| (allow | over.allow, deny | over.deny));
        bits & !deny | allow
    };
    let bits = change(base, &|id| id == guild);
    let bits = change(bits, &|id| id != guild && mine.contains(&id));
    change(bits, &|id| id == me) & VIEW_CHANNEL != 0
}

/// The roles, by id, and people a channel with `overwrites` lets in by name.
pub fn lets_in(overwrites: &[Overwrite]) -> Vec<u64> {
    overwrites.iter().filter(|over| over.allow & VIEW_CHANNEL != 0).map(|over| over.id).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_discords_order() {
        let over = |id, allow, deny| Overwrite { id, allow, deny };
        let roles = [(1, VIEW_CHANNEL), (2, 0), (3, ADMINISTRATOR)];
        assert!(sees(1, 9, &[], &roles, &[]));
        let locked = [over(1, 0, VIEW_CHANNEL)];
        assert!(!sees(1, 9, &[2], &roles, &locked));
        assert!(sees(1, 9, &[3], &roles, &locked));
        // One role letting in wins over another keeping out, and a person's own wins over both.
        let mixed = [over(1, 0, VIEW_CHANNEL), over(2, VIEW_CHANNEL, 0), over(4, 0, VIEW_CHANNEL)];
        assert!(sees(1, 9, &[2, 4], &roles, &mixed));
        assert_eq!(lets_in(&mixed), [2]);
        let own = [over(2, VIEW_CHANNEL, 0), over(9, 0, VIEW_CHANNEL)];
        assert!(!sees(1, 9, &[2], &roles, &own));
        assert!(!sees(1, 9, &[], &[(1, 0)], &[]));
    }
}
