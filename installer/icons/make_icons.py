import sys
from PIL import Image,ImageDraw
import io,struct,math
O='#F2691F';A='#FFB02E';R='#D8322F';W='#FFFFFF';G='#2E9E5B';D='#B3421A'
SIZES=[16,20,24,32,48]
def draw(kind,n):
    k=n*8/16; im=Image.new('RGBA',(n*8,n*8)); d=ImageDraw.Draw(im); s=lambda *p:[v*k for v in p]
    rr=lambda b,r,f:d.rounded_rectangle([b[0]*k,b[1]*k,b[2]*k-1,b[3]*k-1],r*k,fill=f)
    def ln(p,w,f):
        q=[(x*k,y*k) for x,y in p]; d.line(q,fill=f,width=round(w*k),joint='curve')
        for x,y in q: d.ellipse([x-w*k/2,y-w*k/2,x+w*k/2,y+w*k/2],fill=f)
    poly=lambda p,f:d.polygon([(x*k,y*k) for x,y in p],fill=f)
    def folder():
        rr((1,2.5,8,8),1.2,A); rr((1,4,15,14),1.5,O)
    if kind=='zip':
        rr((1.5,1,14.5,15),2,O)
        for i,y in enumerate((1,3,5,7)): d.rectangle(s(6 if i%2==0 else 8,y,8 if i%2==0 else 10,y+2),fill=W)
        rr((6,9.6,10,13.4),1,W); rr((7.2,11,8.8,12.4),.4,O)
    elif kind=='7z':
        rr((1.5,1,14.5,15),2,R); ln([(5,4.5),(11,4.5),(7.3,11.8)],2,W)
    elif kind=='each':
        rr((1,1,8.8,8.8),1.5,A); rr((7.2,7.2,15,15),1.5,O); ln([(4.9,3.2),(4.9,6.6)],1.4,W); ln([(11.1,9.4),(11.1,12.8)],1.4,W)
    elif kind=='setup':
        for y,x,c in ((3.5,10.5,O),(8,5.5,O),(12.5,10.5,O)):
            ln([(1.8,y),(14.2,y)],1.5,A); d.ellipse(s(x-2.1,y-2.1,x+2.1,y+2.1),fill=c); d.ellipse(s(x-.8,y-.8,x+.8,y+.8),fill=W)
    elif kind=='here':
        ln([(8,1.8),(8,9)],2,O); ln([(4.6,6.4),(8,9.8),(11.4,6.4)],2,O); ln([(2,10.5),(2,14),(14,14),(14,10.5)],1.8,A)
    elif kind=='auto':
        poly([(9.8,.8),(2.8,9.2),(7.2,9.2),(6,15.2),(13.2,6.6),(8.7,6.6)],O)
    elif kind=='named':
        folder(); ln([(8,5.8),(8,11)],1.6,W); ln([(5.6,9),(8,11.4),(10.4,9)],1.6,W)
    elif kind=='choose':
        folder()
        for x in (4.6,8,11.4): d.ellipse(s(x-1.15,7.9,x+1.15,10.2),fill=W)
    elif kind=='test':
        d.ellipse(s(1,1,15,15),fill=G); ln([(4.7,8.3),(7.1,10.7),(11.4,5.6)],1.9,W)
    return im.resize((n,n),Image.LANCZOS)
out=sys.argv[1]
names=['zip','7z','each','setup','here','auto','named','choose','test']
for m in names:
    ims=[draw(m,n) for n in SIZES]
    data=[];
    for im in ims:   # 32비트 BMP 형식: 모든 Windows 아이콘 경로에서 읽힌다
        n=im.width; px=im.tobytes('raw','BGRA',0,-1); mask=bytes(((n+31)//32*4)*n)
        data.append(struct.pack('<IiiHHIIiiII',40,n,n*2,1,32,0,len(px)+len(mask),0,0,0,0)+px+mask)
    off=6+16*len(ims); f=struct.pack('<HHH',0,1,len(ims))
    for im,b in zip(ims,data): f+=struct.pack('<BBBBHHII',im.width,im.width,0,0,1,32,len(b),off); off+=len(b)
    open(f'{out}/{m}.ico','wb').write(f+b''.join(data))
sheet=Image.new('RGB',(9*110,300),'white'); ImageDraw.Draw(sheet).rectangle([0,150,990,300],fill='#2b2b2b')
for i,m in enumerate(names):
    for y in (0,150):
        for sz,dx,dy,z in ((16,5,10,1),(16,30,10,4),(32,30,85,1),(20,5,85,1)):
            im=draw(m,sz).resize((sz*z,sz*z),Image.NEAREST); sheet.paste(im,(i*110+dx,y+dy),im)
sheet.save(sys.argv[2])
