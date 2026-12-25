# Offline operation (ENV-001 … ENV-003)

VisualDocDir itself needs no network (VSIX with bundled language server, no
telemetry). DocDir builds need Nix packages; these two scripts prepare them
on a machine with network access for the air-gapped network.

## DocDir's image (simplest)

`docker pull ghcr.io/sandroro/docdir:v1.2.0` (or `docker save`/`docker load`):
used by default (`dockerImage` = `auto`) if the collection locks the same
DocDir and has no other flake inputs than imports, or the document is in a
`docdir.toml`. The image below is for collections with further inputs.

## Docker image (ENV-002)

```sh
tools/offline/make-image.sh
```

Starts from the Nix store of the `vdd-nix` volume (if present), builds every
output of the documents in `DOCS`, archives the flake inputs and saves the
image as `.vdd/offline/visualdocdir-docdir-nix-<DocDir commit>.tar.gz`
(about 6 GB uncompressed).

In the air-gapped network:

```sh
docker load -i visualdocdir-docdir-nix-<commit>.tar.gz
```

VS Code settings:

| Setting | Value |
| --- | --- |
| `visualdocdir.build.dockerImage` | `visualdocdir/docdir-nix:<commit>` |
| `visualdocdir.build.nixStoreVolume` | a new name, e.g. `vdd-nix-offline` (Docker fills it from the image), or empty |
| `visualdocdir.build.offline` | `true` |

Tested: a document that was not built for the image (VDDSchemaTc) builds
with `--network none` and `--offline`.

## Binary cache for native Nix (ENV-003)

```sh
tools/offline/export-store.sh
```

Builds the documents in `DOCS` once (filling the store of the `vdd-nix`
volume with every tool a build needs) and writes the whole store as a Nix
binary cache to `.vdd/offline/nix-cache`, plus the flake inputs DocDir and
nixpkgs as archives in `nix-cache/inputs`. Copy the directory to the offline
machine (e.g. `/srv/nix-cache`), import it once into the local Nix store and
build offline:

```sh
nix copy --all --from file:///srv/nix-cache --no-check-sigs   # once, as a trusted Nix user
nix build .#legacyPackages.x86_64-linux.doc.<Doc>.html --offline \
  --override-input docdir tarball+file:///srv/nix-cache/inputs/docdir.tar.gz \
  --override-input docdir/nixpkgs tarball+file:///srv/nix-cache/inputs/nixpkgs.tar.gz
```

The import is needed because DocDir builds many helpers with
`runCommandLocal`, which Nix does not substitute from caches. In VS Code
(backend `nix`), switch on `visualdocdir.build.offline` and put the two
`--override-input` pairs into `visualdocdir.build.extraArgs`.

Tested: after the import, a document that was not part of the export
(VDDSchemaTc) builds in a fresh container with `--network none`.

Both scripts run under Linux and in Git Bash on Windows (Docker required).
