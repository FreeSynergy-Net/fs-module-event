# FreeSynergy module event

FreeSynergy module `event`: the one source of truth for appointments (JSCalendar, RFC 8984) and calendars. Crate `fs-event` holds
`LocalAppointments`, the provider of the port `Appointments` (crate `fs-events` of fs-interfaces) over typed fs-objects v5 tables;
exchange as iCalendar and JSCalendar (through `fs-jscalendar`).
The own calendar (where a new appointment goes without `calendar`; it cannot be deleted) is the oldest calendar of the person that is `Own` and not in the trash (smallest id, a UUIDv7); never chosen by name or position.

**Status: working version, not for end users.** The core is lifted from the pilot repository `fs-calendars` (crate `fs-calendars-local`,
with its tests); the test providers and sample data now come from `fs-events`. The service (`fs-event-service`) with its form source,
catalog and commands is in (E2). Commands: `event.create`, `event.update`, `event.delete`, and (0.1.0) the reads `event.get`, `event.list`, `event.search`, and the calendar commands `calendar.create`, `calendar.list`, `calendar.rename`, `calendar.delete` (and the parameter `calendar` of `event.create`).

**Package and start (E3):** `metainfo.xml` says what the package offers and needs (`fs:provides` `event@0.2.0`, `fs:needs` `person@~0.0.4`;
the command capability `events` is declared in `catalog/commands.json`). `.github/workflows/release.yml` is a caller of fs-release and
builds ONE arch RPM `fs-module-event` (kind module, binary `fs-event-service`) from a version tag, the same as the module person. Version 0.4.0 (BREAKING: follows the contract 0.6.0 and can be linked into a program through `maker()`, feature `maker`; needs the module person at least 0.5.0; the heartbeat comes from fs-rpc `Serving::with_heartbeat()`, on Windows too). An RPM comes only from a version tag built by the release CI. The service is started by the host on its socket `default_socket("event")`; the owner is the person
"me", asked from the service of the module person (so person must be installed). There is no separate client crate: nothing but the host
asks the service (person's `PersonServiceOwner` exists only because other modules need the owner). **Windows:** the heartbeat works there (test green on the Windows runner); no Windows package (MSI) is built yet, it follows once the MSI build is proven for this module.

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
Der eigene Kalender (dorthin geht ein neuer Termin ohne `calendar`; er lässt sich nicht löschen) ist der älteste Kalender der Person mit `Own` und nicht im Papierkorb (kleinste Id, eine UUIDv7); nie nach Name oder Stelle gewählt.

Arbeitsversion, nicht für Endnutzer. Der Kern stammt aus dem Pilot-Repo `fs-calendars` (mit seinen Tests); Testanbieter und
Beispieldaten kommen jetzt aus `fs-events`. Dienst, Formquelle, Katalog und Befehle stehen (E2). Befehle: `event.create`, `event.update`, `event.delete` und (0.1.0) die Lese-Befehle `event.get`, `event.list`, `event.search` und die Kalender-Befehle `calendar.create`, `calendar.list`, `calendar.rename`, `calendar.delete` (und der Parameter `calendar` bei `event.create`).

**Paket und Start (E3):** `metainfo.xml` sagt, was das Paket anbietet und braucht (`fs:provides` `event@0.2.0`, `fs:needs`
`person@~0.0.4`; die Befehls-Fähigkeit `events` steht in `catalog/commands.json`). `.github/workflows/release.yml` ruft fs-release auf und
baut EIN Arch-RPM `fs-module-event` (Art module, Binary `fs-event-service`) aus einem Versions-Tag, wie beim Modul person. Version 0.4.0 (BRUCH: folgt dem Vertrag 0.6.0 und lässt sich über `maker()`, Feature `maker`, in ein Programm einlinken; braucht das module person mindestens in 0.5.0; der Herzschlag kommt aus fs-rpc `Serving::with_heartbeat()`, auch unter Windows). Ein RPM entsteht nur aus einem Versions-Tag, gebaut von der Release-CI. Der Host startet den Dienst auf seinem Socket `default_socket("event")`; der Eigentümer
ist die Person „ich“ aus dem Dienst des Moduls person (person muss also installiert sein). Es gibt kein eigenes Client-Crate: nur der Host
fragt den Dienst. **Windows:** der Herzschlag läuft dort (Test grün auf dem Windows-runner); ein Windows-Paket (MSI) wird noch nicht gebaut, es folgt, sobald der MSI-Bau an diesem module nachgewiesen ist.

Mit Hilfe von Claude (KI, Anthropic) gebaut. Die Commits nennen das (`Co-Authored-By`). Jede Änderung wird durch Tests und eine
zweite Prüfung geprüft, bevor sie auf `main` landet. Lizenz MIT OR Apache-2.0.
