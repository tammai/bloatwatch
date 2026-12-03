# Recurring defects

One line per defect: what it looks like, then the severity.

- A config or data file that fails to parse or read silently becomes the defaults, and the next save overwrites the user's file: report it, and back it up before the first save. High.
- Only a missing file means "use the defaults": an unreadable file (wrong encoding, permissions, I/O error) is an error, not a fallback. High.
- A user file replaced without a synced temp file and rename (and a directory fsync), or a backup copy not synced before the replace. High.
- A line-based protocol reader that dies on one non-UTF-8 or malformed line, instead of answering with an error and continuing. High.
- An error the user sees in one language only, or as a raw OS or library message (`os error 2`), in an app that supports several languages. High.
- A UI project only checked on another OS and never compiled: the change needs a CI build on the platform that compiles it. High.
- A child process started by a server whose stdio is a protocol inherits those pipes and writes into the stream. Medium.
