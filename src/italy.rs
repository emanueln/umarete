//! What is known, or guessed, of the peoples in and around Italy in the days of the first kings of Rome: their gods, their
//! ways and what they had to sell, for worlds that begin there (see `starts`). It is to `names::ITALY` what the tables of
//! `levant` are to `names::LEVANT`, and as loose a sketch. The Latins', Umbrians' and Oscans' gods are known from prayers
//! and dedications of later centuries, the Gauls' from Romans, and those of the Nuragic people only from their sacred
//! wells and little bronzes, so those go by what the bronzes show. Draws no random numbers.

use crate::belief::Taboo::{BigGame, Grove, Plants, SmallGame};
use crate::culture::{ANCESTORS, DIVISION, FAITH, FEROCITY, HARSHNESS, HIERARCHY, INNOVATION, RICH_FOOD, SPARE_CHILDREN, SPARE_WOMEN, TABOO};
use crate::levant::{Cult, LITTLE, Lore, MUCH, cult, he, she};
use crate::luxury::Luxury;
use crate::names::{FAMILY_COUNT, GAULISH, PHOENICIAN};
use crate::roles::{Bond, Role::{Crafts, Dead, Grain, Healing, Love, Sea, Storm, Sun, War, Wild}};

/// Everything here, each in the order of the families.
pub(crate) static LORE: Lore = Lore {
    // Tin came by sea from the far west with the Phoenicians, and over the passes with the Gauls.
    tin_from: &[PHOENICIAN, GAULISH],
    wares: &WARES,
    leanings: &LEANINGS,
    cults: &CULTS,
    more: &MORE,
    tales: &TALES,
    asked: &ASKED,
};

const WARES: [&[Luxury]; FAMILY_COUNT] = [
    &[Luxury::Jewelry, Luxury::Wine],
    &[Luxury::Wine],
    &[Luxury::Furs],
    &[Luxury::Furs, Luxury::Wine],
    &[Luxury::Wine, Luxury::Jewelry],
    &[Luxury::Glass, Luxury::Incense, Luxury::Spices],
    &[Luxury::Jewelry],
    &[Luxury::Amber, Luxury::Furs],
    &[Luxury::Amber, Luxury::Wine],
];

const LEANINGS: [&[(usize, f32)]; FAMILY_COUNT] = [
    // Etruscan: painted tombs, and wives who dined beside their husbands.
    &[(ANCESTORS, 1.0), (RICH_FOOD, 1.0), (DIVISION, -1.0)],
    // Latin: fathers with power of life and death, and their masks along the hall.
    &[(HARSHNESS, 1.0), (ANCESTORS, 1.0)],
    // Umbrian: rites set down word by word, to be begun again at any slip.
    &[(TABOO, 1.0), (FAITH, 1.0)],
    // Oscan: hill peoples without kings, who went to war under chosen leaders.
    &[(FEROCITY, 1.0), (HIERARCHY, -1.0)],
    // Greek: settlers who drew lots for equal fields, and had just begun to write.
    &[(INNOVATION, 1.0), (HIERARCHY, -1.0)],
    // Phoenician: letters, glass and purple, and a temple at every landing.
    &[(INNOVATION, 1.0), (FAITH, 1.0)],
    // Nuragic: giants' tombs and stone towers, and bronze men in arms.
    &[(ANCESTORS, 1.0), (FEROCITY, 1.0)],
    // Gaulish: feasts, and the champion's portion.
    &[(FEROCITY, 1.0), (RICH_FOOD, 1.0)],
    // Messapic: tall stones carved in the likeness of the dead.
    &[(ANCESTORS, 1.0)],
];

const CULTS: [&[Cult]; FAMILY_COUNT] = [
    // Etruscan.
    &[
        cult("Tinia", &[Grove], &[(HIERARCHY, MUCH), (HARSHNESS, MUCH)], he(Storm, Some(Sun))),
        cult("Uni", &[SmallGame], &[(DIVISION, LITTLE), (SPARE_CHILDREN, MUCH)], she(Love, None)),
        cult("Menrva", &[BigGame], &[(INNOVATION, MUCH), (FEROCITY, MUCH)], she(War, Some(Crafts))),
    ],
    // Latin.
    &[
        cult("Jupiter", &[Grove], &[(HARSHNESS, MUCH), (HIERARCHY, MUCH)], he(Storm, Some(Sun))),
        cult("Mars", &[BigGame, Grove], &[(FEROCITY, MUCH), (ANCESTORS, MUCH)], he(War, Some(Grain))),
        cult("Juno", &[SmallGame], &[(SPARE_CHILDREN, MUCH), (DIVISION, MUCH)], she(Love, None)),
    ],
    // Umbrian: the gods of the bronze tables of Iguvium.
    &[
        cult("Jove Grabovius", &[Grove, BigGame], &[(TABOO, MUCH), (HIERARCHY, MUCH)], he(Storm, Some(War))),
        cult("Cerfus", &[Plants], &[(ANCESTORS, MUCH), (TABOO, MUCH)], he(Grain, Some(War))),
        cult("Cupra", &[SmallGame], &[(SPARE_WOMEN, MUCH), (RICH_FOOD, MUCH)], she(Love, Some(Grain))),
    ],
    // Oscan.
    &[
        cult("Mamers", &[BigGame], &[(FEROCITY, MUCH), (HARSHNESS, MUCH)], he(War, None)),
        cult("Mefitis", &[Grove, Plants], &[(TABOO, MUCH), (DIVISION, LITTLE)], she(Dead, Some(Healing))),
        cult("Kerri", &[Plants], &[(SPARE_CHILDREN, MUCH), (RICH_FOOD, MUCH)], she(Grain, Some(Love))),
        cult("Jovis Lucetius", &[Grove], &[(HIERARCHY, MUCH), (ANCESTORS, MUCH)], he(Storm, Some(Sun))),
    ],
    // Greek.
    &[
        cult("Zeus", &[Grove], &[(HIERARCHY, MUCH), (HARSHNESS, MUCH)], he(Storm, Some(Sun))),
        cult("Apollo", &[SmallGame], &[(INNOVATION, MUCH), (TABOO, MUCH)], he(Healing, Some(Sun))),
        cult("Hera", &[BigGame], &[(ANCESTORS, MUCH), (DIVISION, MUCH)], she(Love, None)),
        cult("Athena", &[Grove], &[(INNOVATION, MUCH), (FEROCITY, MUCH)], she(War, Some(Crafts))),
    ],
    // Phoenician.
    &[
        cult("Melqart", &[BigGame], &[(INNOVATION, MUCH), (HIERARCHY, MUCH)], he(Sea, Some(War))),
        cult("Astarte", &[SmallGame], &[(DIVISION, LITTLE), (RICH_FOOD, MUCH)], she(Love, Some(War))),
        cult("Eshmun", &[Plants], &[(TABOO, MUCH), (SPARE_CHILDREN, MUCH)], he(Healing, None)),
        cult("Baal Hammon", &[Plants, BigGame], &[(HARSHNESS, MUCH), (ANCESTORS, MUCH)], he(Grain, Some(Sun))),
    ],
    // Nuragic.
    &[
        cult("the Water Mother", &[Grove], &[(DIVISION, LITTLE), (TABOO, MUCH)], she(Healing, Some(Grain))),
        cult("the Warrior with Four Eyes", &[SmallGame], &[(FEROCITY, MUCH), (HIERARCHY, MUCH)], he(War, None)),
        cult("the Bull Father", &[BigGame], &[(ANCESTORS, MUCH), (RICH_FOOD, MUCH)], he(Storm, Some(Dead))),
    ],
    // Gaulish.
    &[
        cult("Taranis", &[Grove], &[(FEROCITY, MUCH), (HARSHNESS, MUCH)], he(Storm, None)),
        cult("Lugus", &[SmallGame], &[(INNOVATION, MUCH), (RICH_FOOD, MUCH)], he(Crafts, Some(War))),
        cult("Toutatis", &[BigGame], &[(ANCESTORS, MUCH), (FEROCITY, MUCH)], he(War, None)),
    ],
    // Messapic.
    &[
        cult("Zis", &[BigGame], &[(HIERARCHY, MUCH), (ANCESTORS, MUCH)], he(Storm, None)),
        cult("Damatira", &[Plants], &[(TABOO, MUCH), (RICH_FOOD, MUCH)], she(Grain, Some(Dead))),
        cult("Aprodita", &[SmallGame], &[(DIVISION, LITTLE), (FEROCITY, LITTLE)], she(Love, None)),
    ],
];

const MORE: [&[Cult]; FAMILY_COUNT] = [
    &[
        cult("Fufluns", &[Plants], &[(RICH_FOOD, MUCH), (HARSHNESS, LITTLE)], he(Grain, None)),
        cult("Sethlans", &[Grove], &[(INNOVATION, MUCH), (HIERARCHY, LITTLE)], he(Crafts, None)),
        cult("Aita", &[Plants], &[(ANCESTORS, MUCH), (TABOO, MUCH)], he(Dead, None)),
        cult("Nethuns", &[BigGame], &[(FEROCITY, MUCH), (TABOO, MUCH)], he(Sea, None)),
        cult("Cautha", &[SmallGame], &[(DIVISION, LITTLE), (SPARE_WOMEN, MUCH)], she(Sun, None)),
    ],
    &[
        cult("Ceres", &[Plants], &[(SPARE_CHILDREN, MUCH), (HIERARCHY, LITTLE)], she(Grain, None)),
        cult("Vulcan", &[Grove], &[(INNOVATION, MUCH), (HARSHNESS, MUCH)], he(Crafts, None)),
        cult("Diana", &[BigGame, Grove], &[(DIVISION, LITTLE), (SPARE_WOMEN, MUCH)], she(Wild, None)),
        cult("Vediovis", &[Plants], &[(ANCESTORS, MUCH), (TABOO, MUCH)], he(Dead, Some(Healing))),
    ],
    &[
        cult("Tursa", &[SmallGame], &[(FEROCITY, MUCH), (HARSHNESS, MUCH)], she(War, None)),
        cult("Vofionus", &[Grove], &[(INNOVATION, MUCH), (SPARE_WOMEN, MUCH)], he(Crafts, None)),
        cult("Hondus", &[Plants], &[(ANCESTORS, MUCH), (TABOO, MUCH)], he(Dead, None)),
    ],
    &[
        cult("Herekleis", &[SmallGame], &[(FEROCITY, MUCH), (RICH_FOOD, MUCH)], he(Wild, None)),
        cult("Herentas", &[Grove], &[(DIVISION, LITTLE), (FEROCITY, LITTLE)], she(Love, None)),
        cult("Angitia", &[Plants], &[(TABOO, MUCH), (SPARE_CHILDREN, MUCH)], she(Healing, None)),
    ],
    &[
        cult("Poseidon", &[BigGame], &[(FEROCITY, MUCH), (HIERARCHY, MUCH)], he(Sea, None)),
        cult("Demeter", &[Plants], &[(TABOO, MUCH), (SPARE_CHILDREN, MUCH)], she(Grain, Some(Dead))),
        cult("Hephaistos", &[Grove], &[(INNOVATION, MUCH), (HIERARCHY, LITTLE)], he(Crafts, None)),
        cult("Artemis", &[BigGame, SmallGame], &[(DIVISION, LITTLE), (SPARE_WOMEN, MUCH)], she(Wild, None)),
        cult("Hades", &[Plants], &[(ANCESTORS, MUCH), (HARSHNESS, MUCH)], he(Dead, None)),
    ],
    &[
        cult("Baal Shamem", &[Grove], &[(HIERARCHY, MUCH), (HARSHNESS, MUCH)], he(Storm, Some(Sun))),
        cult("Kusor", &[Grove], &[(INNOVATION, MUCH), (HARSHNESS, LITTLE)], he(Crafts, None)),
        cult("Reshef", &[BigGame, Grove], &[(FEROCITY, MUCH), (TABOO, MUCH)], he(War, Some(Healing))),
        cult("Mot", &[Plants], &[(ANCESTORS, MUCH), (FEROCITY, MUCH)], he(Dead, None)),
    ],
    &[cult("the Lady of the Beasts", &[SmallGame], &[(DIVISION, LITTLE), (SPARE_CHILDREN, MUCH)], she(Wild, Some(Love)))],
    &[
        cult("Epona", &[BigGame], &[(DIVISION, LITTLE), (RICH_FOOD, MUCH)], she(Grain, Some(Wild))),
        cult("Cernunnos", &[BigGame, Grove], &[(ANCESTORS, MUCH), (TABOO, MUCH)], he(Wild, Some(Dead))),
        cult("Belenos", &[Plants], &[(HARSHNESS, LITTLE), (INNOVATION, MUCH)], he(Healing, Some(Sun))),
    ],
    &[
        cult("Thaotor", &[Plants], &[(ANCESTORS, MUCH), (TABOO, MUCH)], he(Sea, Some(Healing))),
        cult("Menzanas", &[BigGame], &[(FEROCITY, MUCH), (RICH_FOOD, MUCH)], he(Wild, None)),
    ],
];

const TALES: [(&str, &str, Bond); 20] = [
    ("Tinia", "Uni", Bond::Spouses),
    ("Tinia", "Menrva", Bond::Parent),
    ("Tinia", "Fufluns", Bond::Parent),
    ("Tinia", "Aita", Bond::Siblings),
    ("Jupiter", "Juno", Bond::Spouses),
    ("Juno", "Mars", Bond::Parent),
    ("Jupiter", "Ceres", Bond::Siblings),
    ("Jupiter", "Diana", Bond::Parent),
    ("Jove Grabovius", "Hondus", Bond::Parent),
    ("Kerri", "Herentas", Bond::Siblings),
    ("Zeus", "Hera", Bond::Spouses),
    ("Zeus", "Athena", Bond::Parent),
    ("Zeus", "Apollo", Bond::Parent),
    ("Zeus", "Poseidon", Bond::Siblings),
    ("Zeus", "Hades", Bond::Siblings),
    ("Apollo", "Artemis", Bond::Siblings),
    ("Hera", "Hephaistos", Bond::Parent),
    ("Baal Shamem", "Mot", Bond::Rivals),
    ("the Bull Father", "the Water Mother", Bond::Spouses),
    ("Zis", "Damatira", Bond::Siblings),
];

/// Who was asked for rain, for health, for children and for victory.
const ASKED: [&[&str]; 4] = [
    &["Jupiter", "Zeus", "Tinia", "Zis", "Cerfus", "Baal Hammon"],
    &["Apollo", "Eshmun", "Mefitis", "Angitia", "the Water Mother", "Belenos"],
    &["Uni", "Juno", "Kerri", "Cupra", "Hera"],
    &["Mars", "Mamers", "Menrva", "Toutatis", "Reshef", "Melqart", "the Warrior with Four Eyes"],
];
