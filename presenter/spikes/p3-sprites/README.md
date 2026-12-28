# p3-sprites: sprites at the display rate

Floating Twemoji in a transparent full-screen overlay, one element per particle, moved through `Live` offset and scale from
`plodo_core::particles::pose`. One timestamp per drawn frame goes to a file that `../frame-check` reads; the runs are in
`evidence/`. It also checks (`P3.x`): the frame
rate, no presents while idle, and reporting a machine too slow to keep up. See `../README.md`: it does not
build.
