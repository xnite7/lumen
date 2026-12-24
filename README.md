# The Theatre's files

What couch's walk-in cinema, The Theatre (`desktop/cinema` on the `next` branch) needs beside the app, kept here so
couch's own history stays small. This branch shares nothing with the others: don't merge it.

- `cinema.pack`: every shape, picture, sound, shader and font, in one file. Goes in a `cinema` folder
  next to `couch.exe`, with `libEGL.dll` and `libGLESv2.dll` (ANGLE).
- `making/`: the Blender and Python scripts it was made with. They expect the folders they were written
  in (`/home/claude/cine2`, `/home/claude/cine3`) and the free models and textures `making/cinema/dl.py`
  and `dl2.py` fetch. `making/pack.py` puts the pack together; `making/repack.py` swaps single pieces in it. The finished parts of the craft table and
  the characters are in the pack under names starting `x_`.
- The ads before the film (`reel-*.mp4`) aren't here on purpose: there are people's faces in them, and
  this repo is public. The cinema runs without them.

## Thanks

Models and light: Poly Haven (CC0). Textures: ambientCG (CC0) and Poly Haven. Fonts: Google Fonts (SIL
Open Font License): League Gothic, Yellowtail, Amatic SC, Reenie Beanie, Anton, Alfa Slab
One, Bowlby One, Ultra, Chonburi, Gochi Hand.
