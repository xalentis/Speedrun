//! The level list shown on the title screen, in play order.

use crate::theme::Theme;

#[derive(Clone, Copy, PartialEq)]
#[allow(dead_code)]
pub enum Status {
    Playable,
    ComingSoon,
}

pub struct LevelDef {
    pub number: usize,
    pub city: &'static str,
    pub country: &'static str,
    pub blurb: &'static str,
    pub status: Status,
    pub theme: fn() -> Theme,
}

pub fn all() -> Vec<LevelDef> {
    vec![
        LevelDef { number: 1, city: "MAHAVALLI", country: "Republic of Dhantara", blurb: "Cows, tuk tuks, crowds", status: Status::Playable, theme: crate::theme::mahavalli },
        LevelDef { number: 2, city: "DOMBALA", country: "Republic of Kasamia", blurb: "Taxis, zebra, rhino, barricades", status: Status::Playable, theme: crate::theme::dombala },
        LevelDef { number: 3, city: "HO LANH", country: "Vinh Tay Republic", blurb: "Scooter packs, buffalo, live wires", status: Status::Playable, theme: crate::theme::ho_lanh },
        LevelDef { number: 4, city: "SAN PILAR", country: "Republic of Isla Dorada", blurb: "Jeepneys that die, flooded streets", status: Status::Playable, theme: crate::theme::san_pilar },
        LevelDef { number: 5, city: "RIO VERDE", country: "Selva Alta", blurb: "Crocodiles, mud, rolling logs", status: Status::Playable, theme: crate::theme::rio_verde },
        LevelDef { number: 6, city: "KALTENBRUNN", country: "Hochtal Confederation", blurb: "Black ice, rockfalls, goats, bears", status: Status::Playable, theme: crate::theme::kaltenbrunn },
    ]
}
