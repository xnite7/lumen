//! Friends in The Theatre, the app's side: the line to couch's server, who's in the building, and which films
//! they're at. A film with a friend at it goes on tonight's programme (in its own screen, with when it really
//! started), and everyone at it goes by the server's clock, so nobody's a second ahead.
use crate::api::Meta;
use crate::together::Line;
use cinema::show::{Programme, Showing};
use serde::Deserialize;
use std::collections::HashMap;
use std::time::Instant;

#[derive(Clone, Debug, Deserialize, Default, PartialEq)]
pub struct Film {
    pub id: String,
    pub name: String,
    pub poster: Option<String>,
    pub background: Option<String>,
    pub runtime: Option<String>,
    pub year: Option<String>,
}

/// somebody's seat
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Sat {
    /// who
    pub f: String,
    pub me: bool,
    pub s: (usize, usize),
}

/// One showing, as the server has it
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Show {
    pub id: String,
    pub film: Film,
    /// where it is on the programme: three films to a screen
    pub n: usize,
    /// which of the pieces that take turns is on
    pub turn: usize,
    /// "idle", "show" (the lights are going down) or "film"
    pub st: String,
    /// when that began, by the server's clock (ms). For the film: when its first second was
    pub at: f64,
    /// paused, and where
    pub pa: bool,
    pub pos: f64,
    pub seats: Vec<Sat>,
}
impl Show {
    /// where the film is, in seconds
    pub fn film_at(&self, now: f64) -> f64 {
        (if self.pa { self.pos } else { (now - self.at) / 1000. }).max(0.)
    }
    pub fn friends(&self) -> usize {
        self.seats.iter().filter(|s| !s.me).count()
    }
}

#[derive(Default)]
pub struct Company {
    pub line: Option<Line>,
    /// friends in the building: their name, and where they are
    pub people: HashMap<String, (String, Vec<f32>)>,
    /// where you are, and what was last said about it
    pub me: Vec<f32>,
    pub sent: Option<(f32, Instant)>,
    /// the showing you've a ticket for, and the others friends are at
    pub show: Option<Show>,
    pub others: Vec<Show>,
    /// your player has the film (told to the server when it changes)
    pub able: bool,
    pub seek_at: Option<Instant>,
    /// how long a seek takes here, and how fast it's playing to catch up
    pub cost: f64,
    pub rate: f64,
    pub told_at: Option<Instant>,
    /// the game's been told there's a clock to go by
    pub housed: bool,
    /// said hello to the first friend of the night
    pub met: bool,
}

impl Company {
    pub fn live(&self) -> bool {
        self.line.as_ref().is_some_and(|l| l.live())
    }
    pub fn now(&self) -> Option<f64> {
        self.line.as_ref().filter(|l| l.live()).and_then(|l| l.server_now())
    }
    pub fn send(&self, v: serde_json::Value) {
        if let Some(l) = self.line.as_ref().filter(|l| l.live()) {
            l.send(v);
        }
    }
    /// somebody else is at your film
    pub fn with(&self) -> usize {
        if self.live() { self.show.as_ref().map_or(0, Show::friends) } else { 0 }
    }
}

/// The films friends are at, put on tonight's programme: in the screen they went into, whatever was on there
/// before. Yours stays where your ticket says. Which places changed comes back (their posters aren't up yet).
/// `clock`: the server's time as minutes past midnight here.
pub fn merge(p: &mut Programme, films: &mut [Meta], shows: &[&Show], mine: Option<usize>, name: impl Fn(&str) -> String, clock: impl Fn(f64) -> u32) -> Vec<usize> {
    let mut new = vec![];
    let mut used: Vec<usize> = mine.into_iter().collect();
    for f in p.screens.iter_mut().flat_map(|s| &mut s.films) {
        f.with.clear();
    }
    let all = p.screens.len() * 3;
    if all == 0 || films.len() < all {
        return new;
    }
    for s in shows {
        let here = films.iter().position(|m| m.id == s.film.id).filter(|i| *i < all);
        let want = (s.n < all && (!used.contains(&s.n) || here == Some(s.n))).then_some(s.n);
        // (their place is taken: the first that isn't, starting at the end of the night)
        let n = match (here, want) {
            // already on, but somewhere else: the two change places, unless one of them's got your ticket on it
            (Some(i), Some(w)) if i != w && !used.contains(&i) => {
                films.swap(i, w);
                let (a, b) = (p.screens[i / 3].films[i % 3].clone(), p.screens[w / 3].films[w % 3].clone());
                (p.screens[i / 3].films[i % 3], p.screens[w / 3].films[w % 3]) = (Showing { at: a.at, ..b.clone() }, Showing { at: b.at, ..a });
                w
            }
            (Some(i), _) => i,
            (None, w) => {
                let Some(w) = w.or_else(|| (0..all).rev().find(|k| !used.contains(k) && !shows.iter().any(|o| o.film.id == films[*k].id))) else { continue };
                let mut m = Meta { id: s.film.id.clone(), kind: "movie".into(), name: s.film.name.clone(), poster: s.film.poster.clone(), background: s.film.background.clone(), ..Default::default() };
                m.runtime = s.film.runtime.clone().map(serde_json::Value::String);
                let at = p.screens[w / 3].films[w % 3].at;
                p.screens[w / 3].films[w % 3] = Showing { id: m.id.clone(), title: m.name.clone(), length: crate::views::cinema::minutes(&m.runtime), at, ..Default::default() };
                films[w] = m;
                new.push(w);
                w
            }
        };
        used.push(n);
        let f = &mut p.screens[n / 3].films[n % 3];
        if s.st != "idle" {
            f.at = clock(s.at);
        }
        f.with = s.seats.iter().filter(|x| !x.me).map(|x| (name(&x.f), x.s)).collect();
    }
    new
}

/// What to do about being `off` seconds behind the clock (ahead, if it's less than none): jump, or play a little
/// faster or slower till it's gone. `now`: how fast it's playing.
#[derive(Debug, PartialEq)]
pub enum Fix {
    Jump,
    Rate(f64),
}
pub fn fix(off: f64, now: f64) -> Fix {
    let a = off.abs();
    if a > 2. {
        Fix::Jump
    } else if a > 0.10 || now != 1. && a > 0.03 {
        let step = if a > 1. { 0.06 } else if a > 0.5 { 0.045 } else if a > 0.25 { 0.03 } else { 0.015 };
        Fix::Rate(1. + step * off.signum())
    } else {
        Fix::Rate(1.)
    }
}

/// how a friend's voice gets to you: how far round, and how loud. (Sat in the room they're close whatever the row)
pub fn ears(me: &[f32], them: &[f32]) -> Option<(f32, f32)> {
    let (Some(m), Some(t)) = (cinema::pals::Now::read(me), cinema::pals::Now::read(them)) else { return None };
    let (dx, dz) = (t.at.x - m.at.x, t.at.z - m.at.z);
    let d = dx.hypot(dz);
    let right = (m.yaw.cos() * dx - m.yaw.sin() * dz) / (d + 0.35);
    Some((right * 0.92, if m.room { 1. } else { (1. / (1. + (d / 4.5).powi(2))).max(0.12) }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use cinema::show::Screen;

    fn tonight() -> (Programme, Vec<Meta>) {
        let films: Vec<Meta> = (0..12).map(|i| Meta { id: format!("tt{i}"), name: format!("film {i}"), kind: "movie".into(), ..Default::default() }).collect();
        let screens = films.chunks(3).map(|c| Screen { films: c.iter().map(|m| Showing { id: m.id.clone(), title: m.name.clone(), length: 100, ..Default::default() }).collect(), ..Default::default() }).collect();
        (Programme { screens, ..Default::default() }.timed(1200), films)
    }
    fn show(id: &str, n: usize, st: &str, who: &[(&str, (usize, usize))]) -> Show {
        Show { id: "x".into(), film: Film { id: id.into(), name: format!("film {id}"), ..Default::default() }, n, turn: 0, st: st.into(), at: 0., pa: false, pos: 0., seats: who.iter().map(|w| Sat { f: w.0.into(), me: w.0 == "me", s: w.1 }).collect() }
    }
    /// the same films in the same places, on the programme and in the list behind it
    fn agree(p: &Programme, f: &[Meta]) {
        for (i, m) in f.iter().enumerate() {
            assert_eq!(p.screens[i / 3].films[i % 3].id, m.id, "place {i}");
        }
        let mut ids: Vec<_> = f.iter().map(|m| &m.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), 12, "a film's on twice");
    }

    #[test]
    fn a_friends_film_is_on_where_they_are() {
        let (mut p, mut f) = tonight();
        // one that's on tonight here too, in another screen; and one that isn't on at all
        let (a, b) = (show("tt4", 9, "film", &[("alia", (2, 2))]), show("tt99", 0, "idle", &[("mari", (1, 0))]));
        let new = merge(&mut p, &mut f, &[&a, &b], None, |n| n.to_uppercase(), |_| 1111);
        agree(&p, &f);
        assert_eq!(new, [0]);
        let x = &p.screens[3].films[0];
        assert_eq!((x.id.as_str(), x.at, x.with.clone()), ("tt4", 1111, vec![("ALIA".to_string(), (2, 2))]));
        assert_eq!(p.screens[0].films[0].title, "film tt99");
        // told again, nothing moves; they leave, and only the names go
        assert!(merge(&mut p, &mut f, &[&a, &b], None, |n| n.into(), |_| 1111).is_empty());
        merge(&mut p, &mut f, &[], None, |n| n.into(), |_| 0);
        agree(&p, &f);
        assert!(p.screens.iter().flat_map(|s| &s.films).all(|f| f.with.is_empty()));
    }

    #[test]
    fn your_ticket_stays_where_it_is() {
        let (mut p, mut f) = tonight();
        let mine = f[5].id.clone();
        let (a, b) = (show("tt99", 5, "show", &[("alia", (0, 0))]), show("tt98", 5, "show", &[("mari", (0, 0))]));
        let new = merge(&mut p, &mut f, &[&a, &b], Some(5), |n| n.into(), |_| 5);
        agree(&p, &f);
        assert_eq!(f[5].id, mine);
        assert_eq!(new.len(), 2);
    }

    #[test]
    fn it_catches_up_gently_unless_its_far_off() {
        assert_eq!(fix(0.05, 1.), Fix::Rate(1.));
        assert_eq!(fix(0.4, 1.), Fix::Rate(1.03));
        assert_eq!(fix(-0.4, 1.), Fix::Rate(0.97));
        // (once it's catching up it goes on till it's there)
        assert_eq!(fix(0.05, 1.03), Fix::Rate(1.015));
        assert_eq!(fix(0.01, 1.015), Fix::Rate(1.));
        assert_eq!(fix(9., 1.), Fix::Jump);
    }

    #[test]
    fn voices_come_from_where_they_are() {
        use cinema::pals::Now;
        let me = Now { yaw: 0., ..Default::default() }.write();
        let at = |x: f32, z: f32| { let mut n = Now::default(); (n.at.x, n.at.z) = (x, z); n.write() };
        let (pan, near) = ears(&me, &at(1., 0.)).unwrap();
        assert!(pan > 0.5 && near > 0.9);
        let (pan, far) = ears(&me, &at(-6., -9.)).unwrap();
        assert!(pan < -0.3 && far < 0.3);
        assert!(ears(&me, &[]).is_none());
    }
}
