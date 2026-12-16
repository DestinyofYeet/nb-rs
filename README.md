# Rust re-write of [nb](https://github.com/xwmx/nb)

# Usage

`nb-rs myNotebook create myNote.md`
Give it title "My Note"

`nb-rs myNotebook edit myNote.md` or `nb-rs myNotebook edit Note` and it will find the note with a matching title

`nb-rs myNotebook create` creates the notebook itself.

`nb-rs list` lists all notebooks, `nb-rs myNotebook list` lists the notes in a notebook.

If a notebook is named like a command (e.g. `list`), pass it with `-b`: `nb-rs -b list ls`.
