//! What is kept of an organism between two visits: enough to give the same pseudo back the
//! organism it left, as it was (where it was, its size, its colors, its diet and so its shape,
//! every part it carries). Kept as a few lines of text in the browser's storage (natively, a file),
//! under the pseudo, so that each pseudo has its own organism.

use crate::creatures::{KINDS, Kind};

/// The first line of a saved organism; another version is not read (the organism starts anew).
const HEADER: &str = "noplay-organism 1";

#[derive(Clone, Debug, PartialEq)]
pub struct Saved {
    /// When it was written, in milliseconds since 1970 (0 if unknown): the time since is lived
    /// before it is given back.
    pub time: f64,
    pub at: [f32; 2],
    pub heading: f32,
    pub spin: f32,
    pub hue: f32,
    pub radius: f32,
    pub counts: [u32; KINDS.len()],
    pub total: u32,
    pub parts: Vec<SavedPart>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SavedPart {
    pub kind: Kind,
    pub order: u32,
    pub level: f32,
    pub hue: f32,
    pub seed: f32,
}

impl Saved {
    pub fn encode(&self) -> String {
        let mut text = format!(
            "{HEADER}\ntime {}\nat {} {}\nheading {}\nspin {}\nhue {}\nradius {}\ntotal {}\ncounts",
            self.time,
            self.at[0],
            self.at[1],
            self.heading,
            self.spin,
            self.hue,
            self.radius,
            self.total
        );
        for count in self.counts {
            text += &format!(" {count}");
        }
        for part in &self.parts {
            text += &format!(
                "\npart {} {} {} {} {}",
                part.kind.index(),
                part.order,
                part.level,
                part.hue,
                part.seed
            );
        }
        text.push('\n');
        text
    }

    /// Reads what `encode` wrote. Anything it does not understand (another version, a damaged
    /// line, a number out of bounds) gives nothing rather than a broken organism.
    pub fn decode(text: &str) -> Option<Self> {
        let mut lines = text.lines();
        if lines.next()?.trim() != HEADER {
            return None;
        }
        let mut saved = Saved {
            time: 0.0,
            at: [0.0; 2],
            heading: 0.0,
            spin: 0.0,
            hue: 0.0,
            radius: 0.0,
            counts: [0; KINDS.len()],
            total: 0,
            parts: Vec::new(),
        };
        let mut seen = 0u8;
        for line in lines {
            let mut words = line.split_whitespace();
            let Some(key) = words.next() else { continue };
            let values: Vec<&str> = words.collect();
            match (key, values.as_slice()) {
                ("at", [x, y]) => {
                    saved.at = [number(x)?, number(y)?];
                    seen |= 1;
                }
                ("time", [v]) => {
                    saved.time = v
                        .parse::<f64>()
                        .ok()
                        .filter(|t| t.is_finite() && *t >= 0.0)?
                }
                ("heading", [v]) => saved.heading = number(v)?,
                ("spin", [v]) => saved.spin = number(v)?,
                ("hue", [v]) => {
                    saved.hue = number(v)?.rem_euclid(360.0);
                    seen |= 2;
                }
                ("radius", [v]) => {
                    saved.radius = number(v)?;
                    seen |= 4;
                }
                ("total", [v]) => saved.total = v.parse().ok()?,
                ("counts", values) if values.len() == KINDS.len() => {
                    for (count, value) in saved.counts.iter_mut().zip(values) {
                        *count = value.parse().ok()?;
                    }
                }
                ("part", [kind, order, level, hue, seed]) => saved.parts.push(SavedPart {
                    kind: *KINDS.get(kind.parse::<usize>().ok()?)?,
                    order: order.parse().ok()?,
                    level: number(level)?,
                    hue: number(hue)?.rem_euclid(360.0),
                    seed: number(seed)?,
                }),
                _ => return None,
            }
        }
        if seen != 7 || saved.radius <= 0.0 || saved.radius > 1.0e6 {
            return None;
        }
        // Every part must have a place in its kind's ring.
        for part in &saved.parts {
            if part.order >= saved.counts[part.kind.index()] {
                return None;
            }
        }
        Some(saved)
    }
}

fn number(text: &str) -> Option<f32> {
    text.parse::<f32>().ok().filter(|v| v.is_finite())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Saved {
        Saved {
            time: 1_797_000_000_123.0,
            at: [-1234.5, 987.25],
            heading: 2.75,
            spin: 13.1,
            hue: 211.5,
            radius: 24.3,
            counts: [2, 1, 0, 0, 1, 0],
            total: 9,
            parts: vec![
                SavedPart {
                    kind: Kind::Amoeba,
                    order: 0,
                    level: 1.0,
                    hue: 240.0,
                    seed: 3.5,
                },
                SavedPart {
                    kind: Kind::Amoeba,
                    order: 1,
                    level: 1.4,
                    hue: 239.0,
                    seed: 0.25,
                },
                SavedPart {
                    kind: Kind::Flagellate,
                    order: 0,
                    level: 1.0,
                    hue: 180.0,
                    seed: 1.0,
                },
                SavedPart {
                    kind: Kind::Eye,
                    order: 0,
                    level: 2.2,
                    hue: 31.0,
                    seed: 5.0,
                },
            ],
        }
    }

    #[test]
    fn round_trip() {
        let saved = sample();
        assert_eq!(Saved::decode(&saved.encode()), Some(saved));
    }

    #[test]
    fn newborn_round_trip() {
        let saved = Saved {
            parts: Vec::new(),
            counts: [0; 6],
            total: 0,
            ..sample()
        };
        assert_eq!(Saved::decode(&saved.encode()), Some(saved));
    }

    #[test]
    fn rejects_what_it_does_not_understand() {
        let text = sample().encode();
        assert_eq!(Saved::decode(""), None);
        assert_eq!(Saved::decode("garbage"), None);
        assert_eq!(
            Saved::decode(&text.replace(HEADER, "noplay-organism 2")),
            None
        );
        assert_eq!(
            Saved::decode(&text.replace("radius 24.3", "radius NaN")),
            None
        );
        assert_eq!(
            Saved::decode(&text.replace("radius 24.3", "radius -1")),
            None
        );
        assert_eq!(Saved::decode(&text.replace("part 4 0", "part 9 0")), None);
        // A part beyond what its kind counts.
        assert_eq!(Saved::decode(&text.replace("part 4 0", "part 4 3")), None);
        // A missing line.
        assert_eq!(Saved::decode(&text.replace("hue 211.5\n", "")), None);
    }

    #[test]
    fn tolerates_windows_line_endings() {
        let saved = sample();
        let text = saved.encode().replace('\n', "\r\n");
        assert_eq!(Saved::decode(&text), Some(saved));
    }
}
