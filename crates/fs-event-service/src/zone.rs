//! Where the zone of a new appointment comes from.
//!
//! Pattern: Strategy – `DefaultZone` says the zone a new appointment gets; never guessed. `FixedZone` is a zone that was given (the
//! setting `fs.time.zone` once the settings service is read, and every test); `SystemZone` is the zone of this computer, named
//! and logged as the default at the start. Deviation: the setting `fs.time.zone` is made by another worker (Z0) and no module reads
//! the settings service yet, so the program uses `SystemZone` and says so; `FixedZone` is what the reader of the setting will return.

use std::path::Path;

use fs_events::draft::Zone;

/// Pattern: Strategy – says the zone for a new appointment; never guessed.
pub trait DefaultZone: Send + Sync {
    /// The zone, or why there is none (then nothing is created: no guessing).
    ///
    /// # Errors
    /// The reason, for people.
    fn zone(&self) -> Result<Zone, String>;

    /// Where the zone comes from, for the log line of the start.
    fn source(&self) -> String;
}

/// A zone that was given (the setting, or a test).
#[derive(Clone, Debug)]
pub struct FixedZone(pub Zone);

impl DefaultZone for FixedZone {
    fn zone(&self) -> Result<Zone, String> {
        Ok(self.0.clone())
    }

    fn source(&self) -> String {
        format!("setting fs.time.zone = {}", self.0.id())
    }
}

/// The zone of this computer: `$TZ`, else the link `/etc/localtime` into the tz database.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemZone;

/// The name of an IANA zone in a path of the tz database (`.../zoneinfo/Europe/Berlin`).
fn name_in(path: &Path) -> Option<String> {
    let text = path.to_str()?;
    text.split_once("zoneinfo/").map(|(_, n)| n.to_owned())
}

impl DefaultZone for SystemZone {
    fn zone(&self) -> Result<Zone, String> {
        let name = std::env::var("TZ")
            .ok()
            .map(|t| t.trim_start_matches(':').to_owned())
            .filter(|t| !t.is_empty())
            .or_else(|| {
                std::fs::read_link("/etc/localtime")
                    .ok()
                    .and_then(|p| name_in(&p))
            })
            .ok_or("the zone of this computer is not known: set fs.time.zone")?;
        Zone::iana(&name).map_err(|_| {
            format!("the zone {name:?} of this computer is no zone name: set fs.time.zone")
        })
    }

    fn source(&self) -> String {
        "the zone of this computer (fs.time.zone is not read yet)".into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fixed_zone_is_what_it_was_given() {
        let z = FixedZone(Zone::iana("Europe/Berlin").unwrap());
        assert_eq!(z.zone().unwrap().id(), "Europe/Berlin");
        assert!(z.source().contains("fs.time.zone"));
    }

    #[test]
    fn the_name_is_cut_out_of_the_link_of_the_tz_database() {
        let p = Path::new("../usr/share/zoneinfo/Europe/Berlin");
        assert_eq!(name_in(p).as_deref(), Some("Europe/Berlin"));
        assert_eq!(name_in(Path::new("/etc/other")), None);
    }
}
