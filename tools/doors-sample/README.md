# DOORS sample module (IMP-006)

`make-sample.mjs` writes a small DOORS module in the format of DocDir's
`gather-doors` (directory `<module id>` with `M-<module>.json` and
`O-<n>-<module>.json`; heading and text as RTF) for testing the DOORS
connection without DOORS:

```sh
node tools/doors-sample/make-sample.mjs <out dir> [module id]   # default 00013b04
```

The fields are those DocDir's `import-doors` reads (`doorsModule.jq`,
`doors.jq`, `doors-basics.jq`). It is not a recording of a real export.

Simulate DocDir's gather service by committing the directory as branch
`data/doors-<name>` of the collection repository, then run the import
(*Run import*) – see the import chapter of the manual (doc/VDDMan).
