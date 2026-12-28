# p4-update: install, update and hand-over

Built to check that version N updates itself to N+1 from a signed `latest.json` in a scratch GitHub repository (`release.sh` publishes one; never the
real plodo repository), refuses a payload with a flipped byte, and takes over from the Electron app's updater. No run is recorded. See
`../README.md`: it does not build. The app's updater is `presenter/crates/plodo-app/src/update.rs`.
