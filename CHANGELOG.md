# Changelog

Version = tag.

## Unreleased

- E1: first state of the module `event` (workflow modul-neu, worker C3). Core lifted from `fs-calendars-local` (pilot `fs-calendars`, probe K0, way A) with all its tests, crate renamed `fs-event`. Pins (FreeSynergy-Net only, one rev per fs crate): `fs-objects e38093f1`, `fs-types 722d3ce0`, `fs-jscalendar 0a3add97` (calcard-next 3.0.1 inside it), `fs-interfaces a249f174` (crate `fs-events`). `fs-calendars-testdata` is gone: the port, test providers, sample data and conformance rules come from `fs-events`. An attendee kind unknown to this provider (`Attendee` is `#[non_exhaustive]`) is now an `Invalid` error (store, query, export), never a silent mapping. Written with the help of Claude (Anthropic).
- Auf Deutsch: E1: erster Stand des Moduls `event` (Workflow modul-neu, worker C3). Kern aus `fs-calendars-local` gehoben (Pilot `fs-calendars`, Probe K0, Weg A) samt allen Tests, Crate in `fs-event` umbenannt. Pins (nur FreeSynergy-Net, je fs-Crate ein Stand): siehe oben. `fs-calendars-testdata` entfällt: Port, Testanbieter, Beispieldaten und Konformanzregeln kommen aus `fs-events`. Eine Teilnehmerart, die dieser Anbieter nicht kennt (`Attendee` ist `#[non_exhaustive]`), ist jetzt der Fehler `Invalid` (Speichern, Abfrage, Export), nie eine stille Abbildung. Geschrieben mit Hilfe von Claude (Anthropic).
