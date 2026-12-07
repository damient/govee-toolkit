use super::{ArgBound, ArgRole, Command, Device, Mode, Role};

impl Role {
    /// The argument that picks one of several entries that claim the role.
    /// `None` for a role that one entry at most claims.
    #[must_use]
    pub fn selector(self) -> Option<ArgRole> {
        match self {
            Self::Scene => Some(ArgRole::SceneType),
            _ => None,
        }
    }
}

impl Command {
    /// The inclusive range of the `int` argument declared with `role`, or
    /// `None` without such an argument or a range.
    #[must_use]
    pub fn range_of(&self, role: ArgRole) -> Option<[i64; 2]> {
        match self.args.get(self.arg_for(role)?)?.bound() {
            ArgBound::Range(pair) => Some(pair),
            ArgBound::Zones(_) | ArgBound::MaxLen(_) | ArgBound::None => None,
        }
    }

    /// The `reply:` of a report that the device sends unasked: an entry with
    /// a `reply:` and no `frame:` or `frames:`. Such an entry sends nothing.
    #[must_use]
    pub fn notice(&self) -> Option<&str> {
        if self.frame.is_some() || !self.frames.is_empty() {
            return None;
        }
        self.reply.as_deref()
    }
}

impl Device {
    /// Every entry in `commands.<mode>` that claims `role`. More than one
    /// only for a role with a [`Role::selector`].
    pub fn entries_for(&self, mode: Mode, role: Role) -> impl Iterator<Item = (&str, &Command)> {
        self.commands
            .get(mode)
            .iter()
            .filter(move |(_, command)| command.role == Some(role))
            .map(|(name, command)| (name.as_str(), command))
    }

    /// The entry that claims `role` and whose [`Role::selector`] range holds
    /// `value`. Without one, the first entry that claims `role`: its encoder
    /// then refuses `value` as out of range.
    #[must_use]
    pub fn entry_by(&self, mode: Mode, role: Role, value: i64) -> Option<(&str, &Command)> {
        let holds = |command: &Command| {
            role.selector()
                .and_then(|selector| command.range_of(selector))
                .is_some_and(|[low, high]| (low..=high).contains(&value))
        };
        self.entries_for(mode, role)
            .find(|(_, command)| holds(command))
            .or_else(|| self.entry_for(mode, role))
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use crate::codec::{Catalog, validate};

    fn scenes(first: [i64; 2], second: [i64; 2]) -> Catalog {
        let entry = |name: &str, [low, high]: [i64; 2]| {
            format!(
                "    {name}:\n      cmd: ptReal\n      role: scene\n      args:\n\
                 \n        code: {{ type: int, range: [0, 65535], role: scene_code }}\n\
                 \n        param: {{ type: bytes, max_len: 64, role: scene_param }}\n\
                 \n        scene_type: {{ type: int, range: [{low}, {high}], role: scene_type }}\n"
            )
        };
        let text = format!(
            "schema_version: 1\nsku: HTEST\nfamily: test\nname: Test\n\
             capabilities: {{}}\ncommands:\n  lan:\n{}{}",
            entry("plain", first),
            entry("drawing", second)
        );
        Catalog::from_sources([("HTEST.yaml", text.as_str())]).expect("the device file parses")
    }

    #[test]
    fn the_range_of_the_scene_type_picks_the_entry() {
        let catalog = scenes([1, 2], [5, 5]);
        let device = catalog.device("HTEST").expect("the SKU resolves");
        assert_eq!(validate::device(device), []);
        let pick = |value| {
            device
                .entry_by(Mode::Lan, Role::Scene, value)
                .map(|(name, _)| name)
        };
        assert_eq!(pick(2), Some("plain"));
        assert_eq!(pick(5), Some("drawing"));
        assert!(pick(3).is_some());
    }

    #[test]
    fn two_ranges_that_overlap_leave_nothing_to_pick() {
        let catalog = scenes([1, 5], [5, 5]);
        let device = catalog.device("HTEST").expect("the SKU resolves");
        let problems = validate::device(device);
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems[0].message.contains("role: scene"));
    }
}
