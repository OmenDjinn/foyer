#!/usr/bin/env python3 -I
from PIL import Image, ImageDraw, ImageFont
import os
H=os.path.dirname(os.path.abspath(__file__)); R=os.environ.get('LCO_MOCK_REFS', 'refs') + '/'
pairs={'home':'screenshot01','library':'screenshot03','menu':'screenshot02','quick':'screenshot04','game':None}
f=ImageFont.truetype('/usr/share/fonts/TTF/OpenSans-Bold.ttf',28)
for s,o in pairs.items():
    a=Image.open(f'{H}/renders/{s}.png').convert('RGB')
    if o is None:
        b=Image.open(f'{R}screenshot01.png').convert('RGB'); lab='(no OGUI game-page screenshot exists; home shown for palette)'
    else: b=Image.open(f'{R}{o}.png').convert('RGB'); lab=o+'.png (OGUI)'
    h=720; a2=a.resize((int(a.width*h/a.height),h)); b2=b.resize((int(b.width*h/b.height),h))
    im=Image.new('RGB',(a2.width+b2.width+30,h+44),(20,20,26)); im.paste(a2,(0,44)); im.paste(b2,(a2.width+30,44))
    d=ImageDraw.Draw(im); d.text((10,6),'mock: '+s,font=f,fill='#f8f8f2'); d.text((a2.width+40,6),lab,font=f,fill='#ff79c6')
    im.save(f'{H}/compare/{s}-vs-ogui.png')
