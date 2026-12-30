//! Council copy. Replies are in Wards, Yards, Fleet order.

/// The two flags record adoption of the shore roll and publication of the contract ledgers.
pub(crate) fn debate(
    index: usize,
    enfranchised: bool,
    published: bool,
) -> (&'static str, &'static str, [&'static str; 3]) {
    match index {
        0 => (
            "The Shore Roll",
            "The roll arrives damp. Displaced wards ask for seats, yard foremen bring charters, and captains bring muster lists. Whose names go in?",
            ["Seat the displaced wards", "Seat the chartered yards", "Seat the fleet delegates"],
        ),
        1 => (
            "The Contract Ledgers",
            if enfranchised {
                "New ward delegates wait at the clerk's rail. They want the freight books open; yards want sealed credit and captains want the cargo."
            } else {
                "The clerk sets a lead seal beside the freight books. Wards want the rents named, yards want sealed credit, and captains want the cargo."
            },
            [
                "Publish contracts and fund the wards",
                "Seal the books for yard credit",
                "Send contract freight to the Fleet",
            ],
        ),
        2 => (
            "The Cauterhal Crews",
            if published {
                "The open books list empty return berths. Cauterhal asks for passage. Yards want first claim on returning hands; the Fleet wants the space for stores."
            } else {
                "A name strip from Cauterhal still smells of machine oil. The wards ask for passage, the yards for labour contracts, and the Fleet for cargo space."
            },
            ["Fund passage for the stranded crews", "Reserve crews for the yards", "Load stores before passengers"],
        ),
        3 => (
            "The Occupation Roll",
            if enfranchised {
                "The ward delegates set out a chair for people under occupation. The yards want a levy before any hearing; the Fleet wants the keys to the port stores."
            } else {
                "The clerk leaves a blank for any port we occupy. The wards ask to hear its people, the yards want a levy, and the Fleet wants a storehouse."
            },
            [
                "Fund hearings before taking levies",
                "Collect a levy for the yards",
                "Put port stores under Fleet control",
            ],
        ),
        4 => (
            "The Last Muster",
            if published {
                "The published books still carry a line for every kit bag. The wards want discharge pay, the yards want skilled hands, and captains want a reserve."
            } else {
                "A clerk ties the demobilisation roll with fresh cord. The wards want discharge pay, the yards want skilled hands, and the Fleet wants the roll kept open."
            },
            ["Pay for civilian resettlement", "Send returning crews to the yards", "Provision a retained reserve"],
        ),
        5 => (
            "Terms at Slack Water",
            match (enfranchised, published) {
                (true, true) => {
                    "Ward delegates bring the open books to the tide bell. They want a civic guarantee; the yards want their debts secured and the Fleet a supply corridor."
                }
                (true, false) => {
                    "Ward delegates lay the worn shore roll beside the draft. The yards demand their debts; the Fleet wants a corridor. What must peace protect?"
                }
                (false, true) => {
                    "The debt columns are public now. The wards ask for a pledge before the yards ring-fence their claims and captains draw a supply corridor."
                }
                (false, false) => {
                    "Under the slack bell, three seals wait on an unsigned draft: wards want legal standing, yards want their debts, and the Fleet wants a corridor."
                }
            },
            [
                "Write ward guarantees into the terms",
                "Put yard debts first in the draft",
                "Demand a fleet supply corridor",
            ],
        ),
        _ => unreachable!("council motion index is outside the six acts"),
    }
}
