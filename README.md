# FreeSynergy module event

FreeSynergy module `event`: the one source of truth for appointments (JSCalendar, RFC 8984) and calendars. Crate `fs-event` holds
`LocalAppointments`, the provider of the port `Appointments` (crate `fs-events` of fs-interfaces) over typed fs-objects v5 tables;
exchange as iCalendar and JSCalendar (through `fs-jscalendar`).

**Status: working version, not for end users.** The core is lifted from the pilot repository `fs-calendars` (crate `fs-calendars-local`,
with its tests); the test providers and sample data now come from `fs-events`. No service, form source or catalog yet.

## Crates

- `fs-event`: `LocalAppointments` (appointments, series and overrides, calendars, trash and purge, participants, alerts, locations,
  import and export of `.ics` and JSCalendar).

## About the AI help

This repository is written with the help of Claude (Anthropic), an AI. The commits say so (`Co-Authored-By`). Every change is checked
by tests and by a second review before it lands on `main`.

Licence: MIT OR Apache-2.0.

## Auf Deutsch

FreeSynergy-Modul `event`: die eine Quelle der Wahrheit für Termine (JSCalendar, RFC 8984) und Kalender. Das Crate `fs-event` enthält
`LocalAppointments`, den Anbieter des Ports `Appointments` (Crate `fs-events` aus fs-interfaces) über typisierte fs-objects-v5-Tabellen;
Austausch als iCalendar und JSCalendar (über `fs-jscalendar`).

Arbeitsversion, nicht für Endnutzer. Der Kern stammt aus dem Pilot-Repo `fs-calendars` (mit seinen Tests); Testanbieter und
Beispieldaten kommen jetzt aus `fs-events`. Noch kein Dienst, keine Formquelle, kein Katalog.

Mit Hilfe von Claude (KI, Anthropic) gebaut. Die Commits nennen das (`Co-Authored-By`). Jede Änderung wird durch Tests und eine
zweite Prüfung geprüft, bevor sie auf `main` landet. Lizenz MIT OR Apache-2.0.
