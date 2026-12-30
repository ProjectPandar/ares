//! Port of OrcaSlicer `src/slic3r/GUI/fts_fuzzy_match.h` (Forrest Smith
//! lib_fts 0.2.0): recursive exhaustive best-score match, `fold_to_ascii`
//! accented-character matching, and match position tracking (limit 255).

use super::folding::fold_to_ascii;

const MAX_MATCHES: usize = 255;
const RECURSION_LIMIT: usize = 10;
const SEQUENTIAL_BONUS: i32 = 75;
const SEPARATOR_BONUS: i32 = 10;
const FIRST_LETTER_BONUS: i32 = -30;
const LEADING_LETTER_PENALTY: i32 = -1;
const MAX_LEADING_LETTER_PENALTY: i32 = -15;
const UNMATCHED_LETTER_PENALTY: i32 = -1;

pub(super) struct Match {
    pub score: i32,
    pub matches: Vec<usize>,
}

#[derive(Clone, Copy)]
struct State<'a> {
    src: Option<&'a [usize]>,
    next_match: usize,
    depth: usize,
}

pub(super) fn fuzzy_match(pattern: &[char], text: &[char]) -> Option<Match> {
    Fuzzy { pattern, text }.recursive(
        0,
        0,
        State {
            src: None,
            next_match: 0,
            depth: 0,
        },
    )
}

struct Fuzzy<'a> {
    pattern: &'a [char],
    text: &'a [char],
}

impl Fuzzy<'_> {
    fn recursive(&self, mut p: usize, mut s: usize, state: State<'_>) -> Option<Match> {
        if state.depth + 1 >= RECURSION_LIMIT || p >= self.pattern.len() || s >= self.text.len() {
            return None;
        }
        let depth = state.depth + 1;
        let mut next_match = state.next_match;
        let mut matches: Vec<usize> = state
            .src
            .map(|m| m[..next_match].to_vec())
            .unwrap_or_default();
        let mut best: Option<Match> = None;

        while p < self.pattern.len() && s < self.text.len() {
            let num_matched = self.match_count(p, s);
            if num_matched > 0 {
                let child = State {
                    src: Some(&matches),
                    next_match,
                    depth,
                };
                best = choose_best(best, self.recursive(p, s + 1, child));
                next_match = record_match(&mut matches, next_match, s, num_matched)?;
                p += num_matched;
            }
            s += 1;
        }

        let current = (p == self.pattern.len()).then(|| self.score(&matches, next_match));
        match (best, current) {
            (Some(best), None) => Some(best),
            (Some(best), Some(local)) if best.score > local.score => Some(best),
            (_, Some(local)) => Some(local),
            (None, None) => None,
        }
    }

    fn match_count(&self, p: usize, s: usize) -> usize {
        if lower(self.pattern[p]) == lower(self.text[s]) {
            return 1;
        }
        let mut folded = Vec::with_capacity(4);
        fold_to_ascii(self.text[s], &mut folded);
        let matched = folded
            .iter()
            .zip(&self.pattern[p..])
            .take_while(|(folded, pattern)| lower(**folded) == lower(**pattern))
            .count();
        if matched == folded.len() {
            folded.len()
        } else {
            0
        }
    }

    fn score(&self, matches: &[usize], next_match: usize) -> Match {
        let mut score = 100;
        let group_start = self.group_start(matches[0]);
        if matches[0] == group_start {
            score += FIRST_LETTER_BONUS;
        } else {
            score += ((matches[0] - group_start) as i32 * LEADING_LETTER_PENALTY)
                .max(MAX_LEADING_LETTER_PENALTY);
        }
        score += (self.text.len() - group_start - next_match) as i32 * UNMATCHED_LETTER_PENALTY;
        self.add_ordering_bonus(matches, next_match, &mut score);
        Match {
            score,
            matches: matches.to_vec(),
        }
    }

    fn group_start(&self, first_match: usize) -> usize {
        let mut group_start = first_match;
        let mut index = first_match as isize;
        while index >= 0 && self.text[index as usize] != ':' {
            if self.text[index as usize] != ' ' && self.text[index as usize] != '\t' {
                group_start = index as usize;
            }
            index -= 1;
        }
        group_start
    }

    fn add_ordering_bonus(&self, matches: &[usize], next_match: usize, score: &mut i32) {
        let mut sequential_state = SEQUENTIAL_BONUS;
        for i in 0..next_match {
            let current = matches[i];
            if current == 0 {
                continue;
            }
            if i > 0 && current == matches[i - 1] + 1 {
                *score += sequential_state;
                sequential_state =
                    (5 * SEQUENTIAL_BONUS).min(sequential_state + sequential_state / 3);
            } else {
                sequential_state = SEQUENTIAL_BONUS;
            }
            let previous = self.text[current - 1];
            if previous == '_' || previous == ' ' {
                *score += SEPARATOR_BONUS;
            }
        }
    }
}

fn lower(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

fn record_match(
    matches: &mut Vec<usize>,
    next_match: usize,
    position: usize,
    num_matched: usize,
) -> Option<usize> {
    if next_match + num_matched > MAX_MATCHES {
        return None;
    }
    matches.truncate(next_match);
    matches.push(position);
    Some(next_match + 1)
}

fn choose_best(best: Option<Match>, current: Option<Match>) -> Option<Match> {
    match (best, current) {
        (Some(best), None) => Some(best),
        (Some(best), Some(local)) if best.score > local.score => Some(best),
        (_, Some(local)) => Some(local),
        (None, None) => None,
    }
}
