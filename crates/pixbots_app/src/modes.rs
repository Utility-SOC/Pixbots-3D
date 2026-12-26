//! Game modes from `plugins/pixbots_modes`, played solo against CPU bots (`--mode SLUG`, or GAME MODES on the title). As with LAN, the
//! match has a world of its own that the single-player game never touches.

use pixbots_modes::cpu_bots::solo_seats_for;
use pixbots_modes::runner::ModeRunner;
use pixbots_modes::BotSkill;
use pixbots_sim::command::PlayerCommand;
use pixbots_sim::zones::{BuffKind, Zone, ZoneOwner};
use pixbots_sim::Snapshot;

pub struct ModePlay {
    pub runner: ModeRunner,
    /// The view model of each bot, by its index in the match (0 is the player's own build).
    pub kinds: Vec<u16>,
    said: usize,
    over_told: bool,
}

/// What a tick has to tell the player.
pub struct Told {
    pub snap: Snapshot,
    pub toasts: Vec<String>,
    pub banner: String,
}

/// (slug, name, one line) for the title menu: the built-in modes, then the player's own and any mod's.
pub fn list() -> Vec<(String, String, String)> {
    let built_in = pixbots_modes::all_metadata().into_iter().map(|m| (m.id.slug().to_string(), m.name.to_string(), m.summary.to_string()));
    built_in.chain(pixbots_build::custommode::all().into_iter().map(|(slug, d)| (slug, d.name, d.summary))).collect()
}

impl ModePlay {
    pub fn new(slug: &str, build: pixbots_build::Build, seed: u64) -> Option<Self> {
        let (rules, problem) = pixbots_build::moderules::load(slug);
        let custom = slug.starts_with(pixbots_build::custommode::PREFIX);
        if let (Some(p), false) = (problem, custom) {
            eprintln!("[mode] {p}");
        }
        let (plugin, rules) = pixbots_modes::plugin_for(slug, "", &rules.changes(slug)).map_err(|e| eprintln!("[mode] {e}")).ok()?;
        let seats = solo_seats_for(plugin.as_ref(), Some(build), BotSkill::Normal);
        Some(Self { runner: ModeRunner::with_rules(plugin, seats, seed, rules), kinds: Vec::new(), said: 0, over_told: false })
    }

    /// One tick: the player's command in, what to draw and say out. New bots' builds join `roster` so they can be drawn.
    pub fn step(&mut self, cmd: PlayerCommand, roster: &mut Vec<pixbots_build::Build>) -> Told {
        self.runner.step(&[PlayerCommand { player: 0, ..cmd }]);
        while self.kinds.len() < self.runner.builds.len() {
            let i = self.kinds.len();
            if i == 0 {
                self.kinds.push(0);
            } else {
                roster.push(self.runner.builds[i].clone());
                self.kinds.push(roster.len() as u16);
            }
        }
        let mut snap = self.runner.world.snapshot();
        let my_team = snap.mechs.first().map_or(0, |m| m.team);
        crate::lan::view(&mut snap, 0, &self.kinds);
        snap.game.enemies_left = snap.mechs.iter().filter(|m| m.team != my_team && !m.dead).count() as u32;
        // the objectives are drawn as the table's capture rings
        let ctx_zones = self.runner.objectives();
        snap.zones = ctx_zones
            .iter()
            .map(|o| Zone {
                centre: [o.pos[0], o.pos[2]],
                radius: o.radius,
                buff: BuffKind::Armor,
                progress: o.progress,
                owner: if o.team.is_some_and(|t| t != my_team) { ZoneOwner::Enemy } else { ZoneOwner::Neutral },
                enemy_progress: 0.0,
            })
            .collect();
        let mut toasts: Vec<String> = self.runner.announcements.iter().skip(self.said).map(|a| a.1.to_uppercase()).collect();
        self.said = self.runner.announcements.len();
        if let (Some(o), false) = (&self.runner.outcome, self.over_told) {
            self.over_told = true;
            toasts.push(format!("{} - ESC FOR THE MENU", o.reason.to_uppercase()));
        }
        Told { snap, toasts, banner: self.runner.status(0).to_uppercase() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_mode_starts_from_the_menu_and_runs_with_the_players_bot() {
        assert!(list().len() >= 11);
        for (slug, name, _) in list() {
            let mut m = ModePlay::new(&slug, pixbots_modes::starter_build(), 7).unwrap_or_else(|| panic!("{name}"));
            let mut roster = Vec::new();
            for _ in 0..600 {
                m.step(PlayerCommand::default(), &mut roster);
            }
            let n = m.runner.world.mechs().len();
            assert_eq!(m.kinds.len(), n, "{name}: every bot has a model");
            assert_eq!(roster.len(), n - 1, "{name}");
        }
    }
}
