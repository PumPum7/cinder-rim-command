//! One manual save slot. Replace the old file only after the new data is complete.
use super::{Desk, Page};
use campaign::Campaign;
use sim::Side;
use std::io;

impl Desk {
    pub fn save(&mut self) -> bool {
        self.page = Page::Inspect;
        let saved = crate::paths::save("campaign.txt", &self.game.save());
        match &saved {
            Ok(()) => self.report(format!("Turn {:02} saved", self.game.turn())),
            Err(e) => self.report(format!("Save failed: {e}")),
        }
        saved.is_ok()
    }

    pub fn load(&mut self) -> bool {
        self.page = Page::Inspect;
        let save = crate::paths::load("campaign.txt")
            .map_err(|e| match e.kind() {
                io::ErrorKind::NotFound => "No saved campaign".to_owned(),
                _ => e.to_string(),
            })
            .and_then(|s| {
                Campaign::load(&s).map_err(|e| {
                    if e.line == 1 {
                        e.problem
                    } else {
                        e.to_string()
                    }
                })
            });
        match save {
            Ok(game) if game.player() == Some(Side::League) => {
                self.game = game;
                self.tour = super::tour::Tour::Off;
                self.reviewed_turn = None;
                self.at = campaign::content::LEAGUE_CAPITAL;
                self.fleet = None;
                self.progress = 1.;
                self.log.clear();
                self.chronicle = super::chronicle::Chronicle::new(self.game.turn());
                self.collect();
                self.report(format!("Turn {:02} loaded", self.game.turn()));
                true
            }
            Ok(_) => {
                self.report("Not a League campaign");
                false
            }
            Err(e) => {
                self.report(format!("Load failed: {e}"));
                false
            }
        }
    }
}
