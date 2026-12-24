//! The patterns the program matches texts with.

use crate::rt;

pub static P0: rt::pattern::Pattern = rt::pattern::Pattern {
    text: "((\\d|[1-9]\\d|1\\d{2}|2[0-4]\\d|25[0-5])\\.){3}(\\d|[1-9]\\d|1\\d{2}|2[0-4]\\d|25[0-5])",
    automaton: rt::pattern::Automaton {
        classes: &[
            (46, 46, 0),
            (48, 48, 1),
            (49, 49, 2),
            (50, 50, 3),
            (51, 52, 4),
            (53, 53, 5),
            (54, 57, 6),
        ],
        next: &[
            &[1, 2, 3, 4, 5, 5, 5],
            &[1, 1, 1, 1, 1, 1, 1],
            &[6, 1, 1, 1, 1, 1, 1],
            &[6, 5, 5, 5, 5, 5, 5],
            &[6, 5, 5, 5, 5, 7, 2],
            &[6, 2, 2, 2, 2, 2, 2],
            &[1, 8, 9, 10, 11, 11, 11],
            &[6, 2, 2, 2, 2, 2, 1],
            &[12, 1, 1, 1, 1, 1, 1],
            &[12, 11, 11, 11, 11, 11, 11],
            &[12, 11, 11, 11, 11, 13, 8],
            &[12, 8, 8, 8, 8, 8, 8],
            &[1, 14, 15, 16, 17, 17, 17],
            &[12, 8, 8, 8, 8, 8, 1],
            &[18, 1, 1, 1, 1, 1, 1],
            &[18, 17, 17, 17, 17, 17, 17],
            &[18, 17, 17, 17, 17, 19, 14],
            &[18, 14, 14, 14, 14, 14, 14],
            &[1, 20, 21, 22, 23, 23, 23],
            &[18, 14, 14, 14, 14, 14, 1],
            &[1, 1, 1, 1, 1, 1, 1],
            &[1, 23, 23, 23, 23, 23, 23],
            &[1, 23, 23, 23, 23, 24, 20],
            &[1, 20, 20, 20, 20, 20, 20],
            &[1, 20, 20, 20, 20, 20, 1],
        ],
        accept: &[
            false, false, false, false, false, false, false, false, false, false, false,
            false, false, false, false, false, false, false, false, false, true, true,
            true, true, true,
        ],
    },
};

pub static P1: rt::pattern::Pattern = rt::pattern::Pattern {
    text: "([A-Za-z0-9]([A-Za-z0-9-]*[A-Za-z0-9])?\\.)+([A-Za-z]{2,}|[Xx][Nn]--[A-Za-z0-9-]*[A-Za-z0-9])",
    automaton: rt::pattern::Automaton {
        classes: &[
            (45, 45, 0),
            (46, 46, 1),
            (48, 57, 2),
            (65, 77, 3),
            (78, 78, 4),
            (79, 87, 3),
            (88, 88, 5),
            (89, 90, 3),
            (97, 109, 3),
            (110, 110, 4),
            (111, 119, 3),
            (120, 120, 5),
            (121, 122, 3),
        ],
        next: &[
            &[1, 1, 2, 2, 2, 2],
            &[1, 1, 1, 1, 1, 1],
            &[3, 4, 2, 2, 2, 2],
            &[3, 1, 2, 2, 2, 2],
            &[1, 1, 2, 5, 5, 6],
            &[3, 4, 2, 7, 7, 7],
            &[3, 4, 2, 7, 8, 7],
            &[3, 4, 2, 7, 7, 7],
            &[9, 4, 2, 7, 7, 7],
            &[10, 1, 2, 2, 2, 2],
            &[10, 1, 11, 11, 11, 11],
            &[10, 4, 11, 11, 11, 11],
        ],
        accept: &[
            false, false, false, false, false, false, false, true, true, false, false,
            true,
        ],
    },
};

pub static P2: rt::pattern::Pattern = rt::pattern::Pattern {
    text: "[0-9a-f]{1,4}",
    automaton: rt::pattern::Automaton {
        classes: &[(48, 57, 0), (97, 102, 0)],
        next: &[&[1], &[2], &[3], &[4], &[5], &[5]],
        accept: &[false, true, true, true, true, false],
    },
};

pub static P3: rt::pattern::Pattern = rt::pattern::Pattern {
    text: "\\[[0-9A-Fa-f:]+\\]",
    automaton: rt::pattern::Automaton {
        classes: &[(48, 58, 0), (65, 70, 0), (91, 91, 1), (93, 93, 2), (97, 102, 0)],
        next: &[&[1, 2, 1], &[1, 1, 1], &[3, 1, 1], &[3, 1, 4], &[1, 1, 1]],
        accept: &[false, false, false, false, true],
    },
};
