import sys; from PIL import Image
a,b=[Image.open(f).convert('RGB') for f in sys.argv[2:4]]; w=Image.new('RGB',(a.width+b.width+4,max(a.height,b.height))); w.paste(a,(0,0)); w.paste(b,(a.width+4,0)); w.save(sys.argv[1],quality=92)
