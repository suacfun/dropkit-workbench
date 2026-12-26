"""Render DropKit's original open folder mark at Windows icon sizes."""
from pathlib import Path
from PIL import Image, ImageDraw
icons=Path('apps/desktop/src-tauri/icons')
icons.mkdir(parents=True,exist_ok=True)
im=Image.new('RGBA',(1024,1024))
d=ImageDraw.Draw(im)
d.rounded_rectangle((24,24,1000,1000),224,'#224eaa')
d.polygon([(160,342),(160,264),(375,264),(455,348),(862,348),(862,770),(160,770)],fill='#aaceff')
d.rounded_rectangle((146,420,878,801),60,'#ffffff')
d.polygon([(460,252),(564,252),(564,555),(658,555),(512,699),(366,555),(460,555)],fill='#275ece')
im.resize((512,512),Image.Resampling.LANCZOS).save(icons/'icon.png')
im.save(icons/'icon.ico',sizes=[(n,n) for n in (16,24,32,48,64,128,256)])
