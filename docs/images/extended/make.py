"""Puts the pictures of the README together from views that Smooth drew itself, with made-up data. Needs Pillow and numpy.

    for t in dark light; do
        smooth --render layers out/pics/$t bar widget-cpu widget-gpu widget-memory widget-network widget-gear settings-bar-screen menu-end deck quick start pill-music pill-toast $([ $t = light ] && echo light) accent=#8c7bff scale=2
    done
    smooth --render dash out/pics/dash.png accent=#8c7bff scale=2
    smooth --render bar-unread out/pics/wide-unread.png accent=#8c7bff scale=2
    smooth --render bar out/pics/wide-joined.png 'set=bar.form="joined"' accent=#8c7bff scale=2
    smooth --render bar-unread out/pics/wide-full-unread.png 'set=bar.form="full"' accent=#8c7bff scale=2
    python docs/images/extended/make.py out/pics docs/images/extended
"""
import json,sys,numpy as np
from PIL import Image,ImageDraw,ImageFilter
P=sys.argv[1]; OUT=sys.argv[2]; S=2
def wall(w,h,base,blobs):
    y,x=np.mgrid[0:h:8,0:w:8].astype(float); a=np.zeros(x.shape+(3,))+np.array(base,float)
    for cx,cy,r,col,k in blobs:
        d=((x/w-cx)*w/h)**2+(y/h-cy)**2; m=(k*np.exp(-d/(2*r*r)))[...,None]; a=a*(1-m)+np.array(col)*m
    return Image.fromarray(a.clip(0,255).astype('uint8')).resize((w,h),Image.BICUBIC)
def load(f):
    a=np.asarray(Image.open(f).convert('RGBA')).astype(float); return a
class Scene:
    def __init__(s,theme,w,h,bg):
        s.d=f'{P}/{theme}'; s.j=json.load(open(s.d+'/layers.json')); s.pal=s.j['palette']; s.dark=theme=='dark'
        s.im=bg.convert('RGB'); s.blur=s.im.filter(ImageFilter.GaussianBlur(40))
    def paste(s,f,x,y,size=None):
        i=Image.open(f'{s.d}/{f}').convert('RGBA')
        if size: i=i.resize(size,Image.LANCZOS)
        s.im.paste(i,(round(x),round(y)),i)
    def put(s,name,x,y,over=False):
        v=s.j[name]; w,h=[round(k*S) for k in v['at'][2:]]; X,Y=round(x*S),round(y*S); q=round(v['radius']*S)
        W,H=s.im.size
        m=Image.new('L',(W,H),0); ImageDraw.Draw(m).rounded_rectangle((X,Y+10,X+w,Y+h+10),q,fill=110 if s.dark else 60)
        s.im.paste((0,0,0),(0,0),m.filter(ImageFilter.GaussianBlur(28)))
        a4=Image.new('L',(w*2,h*2),0); ImageDraw.Draw(a4).rounded_rectangle((0,0,w*2-1,h*2-1),q*2,fill=255); mask=a4.resize((w,h),Image.LANCZOS)
        src=(s.im.filter(ImageFilter.GaussianBlur(30)) if over else s.blur).crop((X,Y,X+w,Y+h))
        g=np.asarray(src).astype(float); t=np.linspace(0,1,h)[:,None,None]
        A,B=np.array(s.pal['top']),np.array(s.pal['bottom']); c=(A*(1-t)+B*t); al=c[...,3:]
        if over: al=np.maximum(al,.86)
        g=g*(1-al)+c[...,:3]*255*al
        s.im.paste(Image.fromarray(g.clip(0,255).astype('uint8')),(X,Y),mask)
        r=Image.new('L',(w*2,h*2),0); ImageDraw.Draw(r).rounded_rectangle((1,1,w*2-2,h*2-2),q*2,outline=round(255*s.pal['rim'][3]),width=4); r=r.resize((w,h),Image.LANCZOS)
        s.im.paste(tuple(round(k*255) for k in s.pal['rim'][:3]),(X,Y),r)
        s.paste(v['file'],X,Y)
        for sp in v['sprites']:
            a=sp['at']; s.paste(sp['file'],X+a[0]*S,Y+a[1]*S,(round(a[2]*S),round(a[3]*S)))
        if v['wave']: s.music(v,x,y)
    def music(s,v,x,y,share=83/214):
        """The sound wave, and the light around the pill: the same numbers as in crates/compose/src/glow.rs."""
        c=np.array(v['wave']['colour'][:3])*255; bx,by,bw,bh=v['wave']['at']
        n=4; l=Image.new('L',(round(bw*S*n),round(bh*S*n)),0); d=ImageDraw.Draw(l)
        for i,k in enumerate((.45,.8,1,.6,.35)):
            m=(i+.5)*bw/5; d.rounded_rectangle([round(q*S*n) for q in (m-1.6,bh/2*(1-k),m+1.6,bh/2*(1+k))],1.6*S*n,fill=255)
        l=l.resize((round(bw*S),round(bh*S)),Image.LANCZOS); s.im.paste(tuple(int(q) for q in c),(round((x+bx)*S),round((y+by)*S)),l)
        R,D=13.,9.; w,h=v['at'][2:]; q=v['radius']; H,W=round((h+2*R)*S),round((w+2*R)*S)
        yy,xx=np.mgrid[0:H,0:W]; px=(xx+.5)/S-R; py=(yy+.5)/S-R
        qx=np.abs(px-w/2)-w/2+q; qy=np.abs(py-h/2)-h/2+q; d=np.hypot(qx.clip(0),qy.clip(0))+np.maximum(qx,qy).clip(None,0)-q
        core=(1.9-np.abs(d+.9)*1.2).clip(0,1)*.95; halo=np.where(d>0,.5*(1-d/R).clip(0)**2.2,.5*(1+d/D).clip(0)**2.2)
        a,b=w*share-R*(1-share),w*share+R*share
        al=np.maximum(core,halo)*np.interp(px,[-R,a,b],[.75,1,0])
        s.im.paste(tuple(int(q) for q in c),(round((x-R)*S),round((y-R)*S)),Image.fromarray((al*255).astype('uint8')))
    def bar(s,base,pill=None):
        """`pill`: another view in the place of the pill; the islands beside it make room."""
        more=(s.j[pill]['at'][2]-s.j['bar/pill']['at'][2])/2 if pill else 0; mid=s.j['bar/pill']['at'][0]
        for k,v in s.j.items():
            if not k.startswith('bar/'): continue
            x,y=v['at'][0],v['at'][1]-1080+base
            if k=='bar/showdesktop': s.put(k,x,y); continue
            if k=='bar/pill' and pill: s.put(pill,x-more,y)
            else: s.put(k,x+(more if x>mid else -more if x<mid else 0),y)
    def save(s,f,top=0):
        s.im=s.im.crop((0,top*S,s.im.width,s.im.height)); s.im.resize((s.im.width*5//8,s.im.height*5//8),Image.LANCZOS).save(f'{OUT}/{f}',quality=88,optimize=True)
def night(w,h): return wall(w*S,h*S,(14,16,34),[(.05,.15,.42,(70,56,200),.95),(.42,.95,.38,(24,96,214),.9),(.62,.35,.3,(120,44,170),.85),(.92,.08,.34,(206,66,120),.9),(1.0,.6,.3,(246,140,84),.9)])
def day(w,h): return wall(w*S,h*S,(214,224,246),[(.05,.1,.4,(150,170,255),.9),(.45,.95,.4,(130,200,250),.9),(.7,.2,.32,(236,170,226),.85),(1.0,.7,.36,(255,196,150),.9)])
def panels(a,f):
    base=850; x0=95
    for n,x in (('widget-cpu',x0),('widget-gpu',x0+370),('widget-network',x0+740),('widget-memory',x0+1110)): a.put(n,x,base-a.j[n]['at'][3]+30)
    a.put('menu-end',x0+1110+250,base-458+30+240,True); a.bar(990); a.save(f,150)
panels(Scene('dark',1920,1000,night(1920,1000)),'panels-dark.jpg')
panels(Scene('light',1920,1000,day(1920,1000)),'panels-light.jpg')
a=Scene('dark',1920,1040,night(1920,1040))
for n,x in (('quick',85),('deck',581),('start',1171)): a.put(n,x,895-a.j[n]['at'][3])
a.bar(1040,'pill-music'); a.save('overview.jpg')
a=Scene('dark',860,140,night(860,140))
a.put('pill-music',90,47); a.put('pill-toast',375,39); a.save('pill.jpg')
a=Scene('dark',1420,700,night(1420,700)); g=a.j['widget-gear']['at']; t=a.j['settings-bar-screen']['at']
gap=(1420-g[2]-t[2])/3; a.put('widget-gear',gap,(700-g[3])/2); a.put('settings-bar-screen',2*gap+g[2],(700-t[3])/2); a.save('own.jpg')
Image.open(f'{P}/dash.png').convert('RGB').save(f'{OUT}/dashboard.jpg',quality=88,optimize=True)
bars=[Image.open(f'{P}/{n}.png').convert('RGB') for n in ('wide-unread','wide-joined','wide-full-unread')]
bars=[b.crop((0,b.height-150,b.width,b.height)) for b in bars]
a=Image.new('RGB',(bars[0].width,sum(b.height for b in bars)))
for i,b in enumerate(bars): a.paste(b,(0,i*b.height))
a.resize((a.width//2,a.height//2),Image.LANCZOS).save(f'{OUT}/bars.jpg',quality=88,optimize=True)
