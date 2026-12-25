# The swinging bauble's pictures (hang.py, -13 to 13 degrees, one each half degree, scale 4) on one sheet for the computer app.
# python sheet.py FOLDER_OF_PNGS assets/brand/hang.webp      (eight in a row; season.rs reads them back in that order)
import sys, glob
import numpy as np
from PIL import Image
fs = sorted(glob.glob(sys.argv[1] + '/*.png')); assert len(fs) == 53
W, H = 168, 144
def small(im):
    a = np.asarray(im.convert('RGBA')).astype('float32') / 255; a[..., :3] *= a[..., 3:]
    b = np.stack([np.asarray(Image.fromarray(a[..., i]).resize((W, H), Image.BOX)) for i in range(4)], -1); al = b[..., 3:]
    b[..., :3] = np.where(al > .002, b[..., :3] / np.maximum(al, .002), 0)
    return Image.fromarray((b.clip(0, 1) * 255 + .5).astype('uint8'))
sh = Image.new('RGBA', (W * 8, H * 7), (0, 0, 0, 0))
for i, f in enumerate(fs): sh.paste(small(Image.open(f)), (i % 8 * W, i // 8 * H))
sh.save(sys.argv[2], quality=92, alpha_quality=100, method=6)
