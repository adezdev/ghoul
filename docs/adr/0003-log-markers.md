# 0003: Parse activity from stable log markers

Status: accepted, 2026-12-09.

## Context

The client log is the only local source of game activity. Its prefix and many
line types change between releases, and logging levels control which lines are
written at all.

## Decision

The parser reads three marker strings that have stayed stable across recent
client releases: the game join line, the replication disconnect line, and the
return to desktop line. It looks for the marker anywhere in the line, parses
only the fields it needs, and ignores everything else.

The parser is a pure function from one line to an optional event. The tail owns
file discovery, partial lines, rotation and file switches. Unknown lines and
malformed values never stop the tail.

## Consequences

A future client can rename a marker and activity becomes silent until the
markers are verified again. Tests use recorded line shapes, not whole logs, so
they stay small and free of user data. A failed join can produce a short
presence until the client exits or disconnects.
