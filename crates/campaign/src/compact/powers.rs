//! Who the neutral powers are.
use crate::types::WorldId;

pub(super) struct Power {
    pub name: &'static str,
    pub speaker: &'static str,
    pub about: &'static str,
    pub interest: &'static str,
    pub homes: [WorldId; 2],
    pub rival: usize,
    /// Standing with both sides at the start.
    pub standing: i32,
    /// Materiel per turn from a charter.
    pub charter: u32,
}

pub(super) const POWERS: [Power; 4] = [
    Power {
        name: "The Escrow",
        speaker: "The senior notary",
        about: "Clerks of Ledger and Quietus Bar, sworn to neither side. They keep every treaty.",
        interest: "Wants mercy for the beaten and promises kept. Broken treaties count double.",
        homes: [WorldId(14), WorldId(17)],
        rival: 2,
        standing: 10,
        charter: 1,
    },
    Power {
        name: "Lane Keepers",
        speaker: "The watch keeper",
        about: "Beacon and lane crews of Wick and Parley Crossing. Every ship passes their lamps.",
        interest: "Wants the crossing open. Two or more of your fleets on their worlds anger them.",
        homes: [WorldId(12), WorldId(13)],
        rival: 3,
        standing: 10,
        charter: 1,
    },
    Power {
        name: "Scale Breakers",
        speaker: "The weighmaster",
        about: "Salvage and fuel gangs of Midden and Saltern Nine. War is their best customer.",
        interest: "Want you solvent: 12 materiel pleases them, under 4 doesn't. They hate peace talks.",
        homes: [WorldId(15), WorldId(11)],
        rival: 0,
        standing: 5,
        charter: 2,
    },
    Power {
        name: "Marsh Holdouts",
        speaker: "The sluice warden",
        about: "Farmers and dredgers of Fen Carrow and Orewater Shelf who refused to leave.",
        interest: "Want the damage put right. Any badly damaged world of yours angers them.",
        homes: [WorldId(10), WorldId(16)],
        rival: 1,
        standing: 0,
        charter: 1,
    },
];

/// The power whose home this is.
pub(super) fn at(world: WorldId) -> Option<usize> {
    POWERS.iter().position(|p| p.homes.contains(&world))
}
