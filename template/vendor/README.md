# Vendored x264

`x264-stable.tar.bz2` is the unmodified source of the x264 H.264 encoder (stable branch,
build 165) from https://code.videolan.org/videolan/x264. `build.rs` compiles it into `motion`
when the `builtin-x264` feature is on (the default).

**License:** GPL-2.0-or-later, see [`COPYING`](COPYING) (copied from the tarball). This is
not covered by the project's MIT license. A `motion` binary built with it is distributed under
GPL-3.0-or-later as a whole (version 3 because of its Apache-2.0 parts), and this directory plus the rest of the repository is its
corresponding source.
