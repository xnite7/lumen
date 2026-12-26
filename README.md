# The Theatre's files

What couch's walk-in cinema, The Theatre (`desktop/cinema` on the `next` branch) needs beside the app, kept here so
couch's own history stays small. This branch shares nothing with the others: don't merge it.

- `cinema.pack`: every shape, picture, sound, shader and font, in one file. Goes in a `cinema` folder
  next to `couch.exe`, with `libEGL.dll` and `libGLESv2.dll` (ANGLE).
- `making/`: the Blender and Python scripts it was made with. They expect the folders they were written
  in (`/home/claude/cine2`, `cine3`, `cine4`) and the free models and textures `making/cinema/dl.py`
  and `dl2.py` fetch. The building is `making/building`: `lobby6.py` (lobby, hall, restrooms), `room5.py` (the screen room, on top of `room4.py`),
  `snacks.py` (what's on the counter), `bake6l.py` and `bake5r.py` (the light, about an hour), and `mk.sh`, which does the rest and ends in `pack4.py`.
  `making/repack.py` swaps single pieces in the pack. The finished parts of the craft table and
  the characters are in it under names starting `x_`.
- `reel-*.mp4`: what's on before the film, in order. `reel-3-this` and `reel-3-that` share a number: there's one a showing
  and they take turns. The man in `reel-2.mp4` (the drink) has said it's fine for it to be here. Midnitium isn't a real drink.

## Thanks

Models and light: Poly Haven (CC0). Textures: ambientCG (CC0) and Poly Haven. Fonts: Google Fonts (SIL
Open Font License): League Gothic, Yellowtail, Amatic SC, Reenie Beanie, Anton, Alfa Slab
One, Bowlby One, Ultra, Chonburi, Gochi Hand.
