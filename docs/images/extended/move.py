"""Makes the moving pictures of the README from views that Smooth drew itself, with made-up data. Needs Pillow, numpy and scipy.

    python docs/images/extended/move.py target/release/smooth.exe docs/images/extended [music notes shapes apps cards sounds counts]

The parts, their places and the colours come from the program. Its springs (crates/motion) and its light (crates/compose/src/glow.rs) are
written down here once more. The pointer and the switch between the shapes are staged.
"""
import json,math,os,subprocess,sys,tempfile,numpy as np
from concurrent.futures import ProcessPoolExecutor
from PIL import Image,ImageDraw,ImageFont
from scipy.ndimage import gaussian_filter
SMOOTH,OUT=map(os.path.abspath,sys.argv[1:3]); WHICH=sys.argv[3:] or ['music','notes','shapes','apps','cards','sounds','counts']
FPS=25; D=tempfile.mkdtemp()
FOLLOW=(22.,.82); CALM=(18.,1.)

def layers(name,*args):
    d=f'{D}/{name}'; subprocess.run([SMOOTH,'--render','layers',d,*args,'accent=#8c7bff','scale=3',f'icon={D}/Notes.png',*[f'icon:{n}={D}/{n}.png' for n in ICONS]],check=True)
    return Layers(d)
class Layers:
    def __init__(s,d):
        s.d=d; s.j=json.load(open(d+'/layers.json',encoding='utf-8')); s.pal=s.j['palette']; s.had={}
    def pic(s,f,w,h):
        """A picture of a layer, so large in pixels, with its colours multiplied by its alpha."""
        k=(f,w,h)
        if k not in s.had:
            i=Image.open(f'{s.d}/{f}').convert('RGBa').resize((w,h),Image.LANCZOS); s.had[k]=i
        return s.had[k]
    def bar(s,view): return {k.split('/')[1]:v for k,v in s.j.items() if k.startswith(view+'/')}

def spring(t,a,b,way=FOLLOW):
    w,z=way
    if t<=0: return a
    if z>=1: return b+(a-b)*(1+w*t)*math.exp(-w*t)
    q=w*math.sqrt(1-z*z); return b+(a-b)*math.exp(-z*w*t)*(math.cos(q*t)+z*w/q*math.sin(q*t))
class Track:
    """A value that goes to new targets at some times, over and over: the end of the loop runs into its beginning."""
    def __init__(s,length,*steps,way=FOLLOW): s.l=length; s.steps=steps; s.way=way
    def __call__(s,t):
        # Every step adds its difference to the one before; springs may overlap.
        n=len(s.steps); last=max((i for i in range(n) if s.steps[i][0]<=t),default=n-1)
        out=s.steps[last][1]
        for k in range(min(n,3)):
            i=(last-k)%n; at,to=s.steps[i]; fro=s.steps[i-1][1]
            out+=spring((t-at)%s.l,fro-to,0,s.way)
        return out
def smooth(v): v=min(max(v,0),1); return v*v*(3-2*v)
def mix(a,b,v): return a+(b-a)*v

class Stage:
    """`k`: pixels for one unit of the interface. `x`, `y`: what of the screen is at the top left."""
    def __init__(s,l,w,h,k,x=0.,y=0.,soft=0.):
        s.l,s.k,s.x,s.y=l,k,x,y; s.w,s.h=round(w*k)//2*2,round(h*k)//2*2
        yy,xx=np.mgrid[0:s.h,0:s.w].astype(np.float32); s.px,s.py=(xx+.5)/k+x,(yy+.5)/k+y
        u,v=xx/s.w,yy/s.h; a=np.full((s.h,s.w,3),(14.,16.,34.),np.float32); r=s.w/s.h
        for cx,cy,q,col,m in [(.05,.15,.42,(70,56,200),.95),(.42,.95,.38,(24,96,214),.9),(.62,.35,.3,(120,44,170),.85),(.92,.08,.34,(206,66,120),.9),(1.,.6,.3,(246,140,84),.9)]:
            d=((u-cx)*1.9)**2+((v-cy)*.55)**2; g=(m*np.exp(-d/(2*q*q)))[...,None]; a=a*(1-g)+np.array(col,np.float32)*g
        s.wall=a; s.blur=gaussian_filter(a,(20,20,0))
        # Towards the sides the bar runs out of the picture.
        s.edge=np.clip(np.minimum(s.px-x,x+w-s.px)/soft,0,1)[...,None] if soft else None
        s.f=a.copy(); s.cut=s.w
    def begin(s): s.f=s.wall.copy()
    def done(s):
        f=s.f if s.edge is None else s.wall+(s.f-s.wall)*(s.edge*s.edge*(3-2*s.edge))
        return Image.fromarray(np.clip(f+.5,0,255).astype(np.uint8))
    def far(s,r,q,op=(0,0)):
        """How far each point is from the edge of a glass, which goes on beyond an open side."""
        x,y,w,h=r; x0,x1=x-(op[0]>.98)*40,x+w+(op[1]>.98)*40; q=min(q,h/2); m=(x0+x1)/2
        q=np.where(s.px<m,q*(1-min(op[0],1)),q*(1-min(op[1],1)))
        qx=np.abs(s.px-m)-(x1-x0)/2+q; qy=np.abs(s.py-y-h/2)-h/2+q
        return np.hypot(qx.clip(0),qy.clip(0))+np.minimum(np.maximum(qx,qy),0)-q
    def within(s,r,op):
        """Only an open side cuts, or two pieces would lie on each other."""
        a=1.
        if op[0]>.98: a=a*((s.px-r[0])*s.k+.5).clip(0,1)
        if op[1]>.98: a=a*((r[0]+r[2]-s.px)*s.k+.5).clip(0,1)
        return a
    def over(s,col,a): a=a[...,None]; s.f=s.f*(1-a)+np.asarray(col,np.float32)*a
    def shadow(s,r,q,a=1.,op=(0,0)):
        d=s.far((r[0],r[1]+5,r[2],r[3]),q,op); s.over((0,0,0),a*.36*np.exp(-(d.clip(0)/9)**1.5)*s.within(r,op))
    def glass(s,r,q,a=1.,op=(0,0)):
        d=s.far(r,q,op); m=(.5-d*s.k).clip(0,1)*a*s.within(r,op); t=((s.py-r[1])/r[3]).clip(0,1)[...,None]
        c=np.array(s.l.pal['top'])*(1-t)+np.array(s.l.pal['bottom'])*t; g=s.blur*(1-c[...,3:])+c[...,:3]*255*c[...,3:]
        s.f=s.f*(1-m[...,None])+g*m[...,None]
        rim=s.l.pal['rim']; s.over(np.array(rim[:3])*255,(1-np.abs(d*s.k+.8)/1.0).clip(0,1)*rim[3]*a*s.within(r,op))
    def light(s,r,q,stops,a=1.,op=(0,0)):
        """`stops`: where along the glass, in units from its beginning, which colour, how strong."""
        d=s.far(r,q,op); core=(1.9-np.abs(d+.9)*1.2).clip(0,1)*.95
        halo=np.where(d>0,.5*(1-d/13).clip(0)**2.2,.5*(1+d/9).clip(0)**2.2); at=[p[0]+r[0] for p in stops]
        col=np.stack([np.interp(s.px,at,[p[1][i]*255 for p in stops]) for i in range(3)],-1); m=np.maximum(core,halo)*np.interp(s.px,at,[p[2] for p in stops])*a*s.within(r,op)
        s.f=s.f*(1-m[...,None])+col*m[...,None]
    def song(s,r,q,share,c,a=1.,op=(0,0)):
        w=r[2]; s.light(r,q,[(-13,c,.75),(w*share-13*(1-share),c,1),(w*share+13*share+.01,c,0)],a,op)
    def pic(s,f,x,y,w,h,a=1.,l=None,zoom=1.):
        if a<=.003: return
        k=s.k; W,H=max(round(w*k),1),max(round(h*k),1); i=(l or s.l).pic(f,W,H)
        X,Y=(x-s.x)*k,(y-s.y)*k; x0,y0=math.floor(X)-1,math.floor(Y)-1; fx,fy=X-x0,Y-y0; n=(W+3,H+3)
        if zoom!=1.: z=1/zoom; i=i.transform(n,Image.AFFINE,(z,0,W/2-(fx+W/2)*z,0,z,H/2-(fy+H/2)*z),Image.BICUBIC)
        else: i=i.transform(n,Image.AFFINE,(1,0,-fx,0,1,-fy),Image.BICUBIC)
        p=np.asarray(i,np.float32); a0,b0,a1,b1=max(x0,0),max(y0,0),min(x0+n[0],s.cut),min(y0+n[1],s.h)
        if a1<=a0 or b1<=b0: return
        p=p[b0-y0:b1-y0,a0-x0:a1-x0]; t=s.f[b0:b1,a0:a1]; s.f[b0:b1,a0:a1]=t*(1-p[...,3:]*a/255)+p[...,:3]*a
    def view(s,v,x,y,a=1.,l=None,sprites=True):
        s.pic(v['file'],x,y,*v['at'][2:],a,l)
        for p in v['sprites'] if sprites else []:
            q=p['at']; s.pic(p['file'],x+q[0],y+q[1],q[2],q[3],a,l)
    def bars(s,v,x,y,t,length,a=1.,col=None):
        bx,by,bw,bh=v['wave']['at']; c=np.array(col if col is not None else v['wave']['colour'][:3])*255
        far=(np.abs(s.py-y-by-bh/2)/(bh/2)).clip(0,1); col=(c*.6+255*.4)*(1-far[...,None])+c*far[...,None]; fade=a*(1-.55*far)
        for i in range(9):
            u=2*math.pi*t/length; k=min(max(.52-.02*i+.27*math.sin(u*(13+2*i)+i*1.9)+.23*math.sin(u*(27-2*i)+i),0),1); h=1.9+(bh-1.9)*k; m=x+bx+(i+.5)*bw/9
            s.over(col,(.5-s.far((m-.95,y+by+(bh-h)/2,1.9,h),.95)*s.k).clip(0,1)*fade)
    def pointer(s,x,y,a=1.,press=0.):
        n=8; z=s.k*n*(1-.12*press); W=round(16*s.k*n); i=Image.new('L',(W,W*3//2),0); o=i.copy()
        p=[(1,1),(1,16.2),(4.7,12.8),(7.1,18.4),(9.6,17.3),(7.2,11.9),(12.2,11.5)]; p=[(q[0]*z+n,q[1]*z+n) for q in p]
        ImageDraw.Draw(o).polygon(p,fill=255); ImageDraw.Draw(o).line(p+p[:2],fill=255,width=round(1.3*z),joint='curve'); ImageDraw.Draw(i).polygon(p,fill=255); ImageDraw.Draw(i).line(p+p[:2],fill=0,width=round(.5*z))
        X,Y=round((x-s.x)*s.k),round((y-s.y)*s.k)
        for m,c in ((o,(20,20,24)),(i,(255,255,255))):
            m=np.asarray(m.resize((W//n,W*3//2//n),Image.LANCZOS),np.float32)/255*a; h,w=m.shape; b0,b1,a0,a1=max(Y,0),min(Y+h,s.h),max(X,0),min(X+w,s.w)
            if a1<=a0 or b1<=b0: return
            m=m[b0-Y:b1-Y,a0-X:a1-X,None]; s.f[b0:b1,a0:a1]=s.f[b0:b1,a0:a1]*(1-m)+np.array(c,np.float32)*m
def save(name,s,length,draw,still):
    """`still`: the moment for those who want no movement."""
    ims=[]
    for n in range(round(length*FPS)): s.begin(); draw(n/FPS); ims.append(s.done())
    f=f'{OUT}/{name}.webp'; ims[0].save(f,save_all=True,append_images=ims[1:],duration=1000//FPS,loop=0,quality=86,method=4,minimize_size=False,kmin=3,kmax=10)
    s.begin(); draw(still); s.done().save(f'{OUT}/{name}-still.jpg',quality=88,optimize=True); print(name,ims[0].size,len(ims),os.path.getsize(f)//1024,'KB')

ICONS=['Mail','Photos','Music','Chess','Radio','Books','Maps']
def icons():
    """Made-up apps."""
    white=(255,255,255,245)
    def one(name,top,low,shape):
        n=512; g=np.linspace(0,1,n)[:,None,None]; a=np.array(top)*(1-g)+np.array(low)*g; i=Image.fromarray(np.broadcast_to(a,(n,n,3)).astype(np.uint8)).convert('RGBA')
        m=Image.new('L',(n,n),0); ImageDraw.Draw(m).rounded_rectangle((40,40,n-40,n-40),108,fill=255); i.putalpha(m); f=Image.new('RGBA',(n,n),(0,0,0,0)); shape(ImageDraw.Draw(f),low); Image.alpha_composite(i,f).resize((256,256),Image.LANCZOS).save(f'{D}/{name}.png')
    def notes(d,c):
        for y,w in ((176,240),(256,240),(336,144)): d.rounded_rectangle((136,y-18,136+w,y+18),18,fill=white)
    def mail(d,c): d.rounded_rectangle((116,160,396,352),30,fill=white); d.line([(134,182),(256,276),(378,182)],fill=(*c,255),width=22,joint='curve')
    def photos(d,c): d.ellipse((312,128,376,192),fill=white); d.polygon([(100,376),(212,204),(292,320),(328,276),(412,376)],fill=white)
    def tune(d,c): d.ellipse((140,308,224,380),fill=white); d.ellipse((288,276,372,348),fill=white); d.polygon([(202,344),(202,164),(372,128),(372,312),(346,312),(346,192),(228,216),(228,344)],fill=white)
    def chess(d,c):
        for x in range(4):
            for y in range(4):
                if (x+y)%2==0: d.rectangle((120+x*68,120+y*68,187+x*68,187+y*68),fill=white)
    def radio(d,c):
        d.ellipse((226,226,286,286),fill=white)
        for r in (84,136): d.arc((256-r,256-r,256+r,256+r),-50,50,white,24); d.arc((256-r,256-r,256+r,256+r),130,230,white,24)
    def books(d,c):
        for x,w,y in ((128,60,140),(204,60,112),(280,60,156)): d.rounded_rectangle((x,y,x+w,392),12,fill=white)
        d.rounded_rectangle((356,190,396,392),12,fill=white)
    def maps(d,c): d.ellipse((168,108,344,284),fill=white); d.polygon([(184,250),(328,250),(256,404)],fill=white); d.ellipse((220,160,292,232),fill=(*c,255))
    for n,t,l,f in (('Notes',(255,170,50),(250,130,20),notes),('Mail',(70,170,255),(20,100,230),mail),('Photos',(255,120,170),(220,50,130),photos),('Music',(250,90,100),(210,30,70),tune),('Chess',(150,120,90),(95,70,55),chess),('Radio',(160,110,255),(100,60,220),radio),('Books',(255,160,80),(225,95,35),books),('Maps',(80,205,130),(25,150,90),maps)): one(n,t,l,f)
icons()
def gone(v): return max(1-2.4*v,0)
def come(v): return smooth((v-.3)/.6)

def music():
    l=layers('music','bar-music','bar-music:1'); A,B=l.bar('bar-music'),l.bar('bar-music:1'); L=10.; T=(0.,5.)
    s=Stage(l,640,96,2.1,771,1080-96,soft=70)
    which=Track(L,(T[0],0.),(T[1],1.)); show=Track(L,(T[0],0.),(T[1],1.),way=CALM)
    def draw(t):
        m=which(t); v=show(t); c=np.array(A['pill']['wave']['colour'][:3])*(1-v)+np.array(B['pill']['wave']['colour'][:3])*v
        u=t%5; share=min(max((u-.45)/4.3,0),1); share=share+(1-share)*spring(u,1.,0.,CALM) if u<2 else share
        R={}
        for k in A:
            r=[mix(p,q,m) for p,q in zip(A[k]['at'],B[k]['at'])]; R[k]=r; q=mix(A[k]['radius'],B[k]['radius'],m); s.shadow(r,q); s.glass(r,q)
        s.song(R['pill'],23,share,c)
        for k in A:
            x,y,w,h=R[k]
            if k!='pill': s.view(A[k],x,y); continue
            first=(t-T[1])%L>=L/2
            for V,a in ((A,come(1-v) if first else gone(v)),(B,gone(1-v) if first else come(v))): s.view(V[k],x,y,a)
            s.bars(dict(wave=dict(at=[w-42,13,26,20])),x,y,t,L,col=c)
    save('music',s,L,draw,3.2)

def notes():
    l=layers('notes','bar-music','bar-music:note0','bar-music:note1','bar-unread'); V=[l.bar('bar-music'),l.bar('bar-music:note0'),l.bar('bar-music:note1')]
    g=l.j['bar-unread/status']['glow']; inner,end=g[1][1][:3],g[2][1][:3]; tail=336*(1-g[0][0])+10
    L=12.; s=Stage(l,840,96,1.6,560,1080-96,soft=40)
    st=[(1.,1),(3.6,0),(5.2,2),(7.8,0)]; at={i:Track(L,*[(t,float(n==i)) for t,n in st]) for i in range(3)}; see={i:Track(L,*[(t,float(n==i)) for t,n in st],way=CALM) for i in range(3)}
    lit=Track(L,(3.8,1.),(10.,0.),way=(9.,1.)); two=Track(L,(8.,1.),(11.,0.),way=(7.,1.))
    def draw(t):
        m=[at[i](t) for i in range(3)]; a=[see[i](t) for i in range(3)]; R={}
        for k in V[0]:
            r=[sum(m[i]*V[i][k]['at'][n] for i in range(3)) for n in range(4)]; R[k]=r
            q=sum(m[i]*V[i][k]['radius'] for i in range(3)); s.shadow(r,q); s.glass(r,q)
        x,y,w,h=R['status']; first,second=np.array(end),np.array(inner); v=two(t)
        # The latest one is at the end, and the one before it further in.
        c0,c1=first,first*(1-v)+second*v; s.light(R['status'],20,[(w+13-tail-13,c0,0),(w+13-(13+tail*.5)-.0,c0,1),(w+13,c1,1)],lit(t))
        for k in V[0]:
            x,y,w,h=R[k]
            if k!='pill': s.view(V[0][k],x,y); continue
            for i in range(3):
                p=V[i][k]; s.view(p,x+(w-p['at'][2])/2,y+(h-p['at'][3])/2,smooth((a[i]-.45)/.5))
            c=V[0]['pill']['wave']['colour'][:3]; s.song(R['pill'],mix(23,24,1-m[0]),.3+.3*t/L if t<L-.6 else mix(.3+.3*t/L,.3,smooth((t-L+.6)/.6)),c,max(a[0],0)); s.bars(dict(wave=dict(at=[w/2+V[0][k]['wave']['at'][0]-100,h/2-10,26,20])),x,y,t,L,max(a[0],0)**2,c)
        go=smooth((t-8.9)/.9); out=smooth((t-10.7)/.8); x,y,w,h=R['status']
        s.pointer(mix(mix(x+w+150,x+w-44,go),x+w-10,out),mix(mix(1090,y+18,go),1092,out),smooth((t-8.9)/.3)*(1-smooth((t-11.1)/.4)),math.exp(-((t-9.95)/.09)**2))
    save('notes',s,L,draw,8.7)

def shapes():
    size='screen=1240x700'; order='set=bar.order=["memory","cpu","status","pill","apps","disk"]'
    P=[layers('shape'+f,'bar-music',size,order,f'set=bar.form="{f}"') for f in ('pills','joined','full')]; V=[p.bar('bar-music') for p in P]; ks=sorted(V[0],key=lambda k:V[0][k]['at'][0])
    L=9.; s=Stage(P[0],1240,128,1.16,0,700-128); T=[(0.,0),(3.,1),(6.,2)]; f=[Track(L,*[(t,float(n==i)) for t,n in T],way=(13.,.9)) for i in range(3)]; font=ImageFont.truetype('segoeuib.ttf',round(13*1.16*4)); W=330
    def piece(i,n):
        """The glass of an island in a shape, and which of its sides are open."""
        x,y,w,h=V[i][ks[n]]['at']
        if i==0: return [x,y,w,h,0,0,V[i][ks[n]]['radius']]
        near=lambda a,b: abs(V[i][ks[a]]['at'][0]+V[i][ks[a]]['at'][2]-V[i][ks[b]]['at'][0])<1
        if i==1: return [x,y,w,h,float(n>0 and near(n-1,n)),float(n+1<len(ks) and near(n,n+1)),23]
        x0=x if n else -6; x1=V[i][ks[n+1]]['at'][0] if n+1<len(ks) else 1246
        return [x0,y,x1-x0,h+6,float(n>0),float(n+1<len(ks)),0]
    G=[[piece(i,n) for n in range(len(ks))] for i in range(3)]
    words=['Pills','Joined','Taskbar']; cache={}
    def word(n,a):
        if n not in cache:
            i=Image.new('L',(round(W/3*1.16*4),round(30*1.16*4)),0); d=ImageDraw.Draw(i); d.text((i.width/2,i.height/2),words[n],255,font,anchor='mm'); cache[n]=np.asarray(i.resize((i.width//4,i.height//4),Image.LANCZOS),np.float32)/255
        m=cache[n]*a; x,y=round((620-W/2+n*W/3)*s.k),round(16*s.k); h,w=m.shape; s.f[y:y+h,x:x+w]=s.f[y:y+h,x:x+w]*(1-m[...,None])+255*m[...,None]
    def draw(t):
        m=[q(t) for q in f]; g=[[sum(m[i]*G[i][n][z] for i in range(3)) for z in range(7)] for n in range(len(ks))]
        for r in g: r[6]=max(r[6],0)
        for n,r in enumerate(g):
            r[4]=1-min(max((r[0]-g[n-1][0]-g[n-1][2])/8,0),1) if n else 0.; r[5]=1-min(max((g[n+1][0]-r[0]-r[2])/8,0),1) if n+1<len(g) else 0.
            r[4],r[5]=(1. if o>.93 else o for o in r[4:6])
        for r in g: s.shadow(r[:4],r[6],op=(r[4],r[5]))
        for r in g: s.glass(r[:4],r[6],op=(r[4],r[5]))
        R={k:[sum(m[i]*V[i][k]['at'][z] for i in range(3)) for z in range(4)] for k in ks}
        for n,r in enumerate(g):
            if n and r[4]==1: s.over((255,255,255),(1-np.abs(s.px-r[0])*s.k).clip(0,1)*((s.py>r[1]+1)&(s.py<r[1]+r[3]))*.1)
        n=ks.index('pill'); c=V[0]['pill']['wave']['colour'][:3]; r=R['pill']; s.song(r[:4],g[n][6],.35+.2*t/L if t<L-.6 else mix(.35+.2*t/L,.35,smooth((t-L+.6)/.6)),c,1,(g[n][4],g[n][5]))
        for k in ks:
            x,y,w,h=R[k]
            a=[min(max(q,0),1) for q in m]
            if all(V[i][k]['at'][2]==V[0][k]['at'][2] for i in range(3)) and k!='apps': a=[1,0,0]
            for i in range(3):
                p=V[i][k]; s.view(p,x+(w-p['at'][2])/2,y+(h-p['at'][3])/2,smooth((a[i]-.45)/.5) if a!=[1,0,0] else a[i],P[i],k!='apps')
            if k=='apps':
                S=[{p['key']:p for p in V[i][k]['sprites']} for i in range(3)]
                for key in dict.fromkeys(q for i in (1,0,2) for q in S[i]):
                    on=[i for i in range(3) if key in S[i]]; W_=sum(a[i] for i in on)
                    if W_<.02: continue
                    q=[sum(a[i]*S[i][key]['at'][z] for i in on)/W_ for z in range(4)]; s.pic(S[on[0]][key]['file'],x+q[0],y+q[1],q[2],q[3],min(W_,1),P[on[0]])
            if k=='pill': s.bars(dict(wave=dict(at=[158,h/2-10,26,20])),x,y,t,L,col=c)
        at=sum(m[i]*i for i in range(3)); r=(620-W/2,s.y+16,W,30); s.shadow(r,15,.6); s.glass(r,15); s.over((255,255,255),(.5-s.far((620-W/2+3+at*W/3,s.y+19,W/3-6,24),12)*s.k).clip(0,1)*.2)
        for n in range(3): word(n,.6+.4*min(max(m[n],0),1))
    save('shapes',s,L,draw,4.6)

def apps():
    l=layers('apps','crowd','crowd-spread'); A,B=l.bar('crowd'),l.bar('crowd-spread'); L=7.
    s=Stage(l,810,92,1.75,776,1080-92,soft=60); on=Track(L,(1.5,1.),(5.,0.)); sh=Track(L,(1.5,1.),(5.,0.),way=(24.,1.))
    def draw(t):
        m,v=on(t),min(max(sh(t),0),1); R={}
        for k,p in A.items():
            q=B.get(k); r=[mix(a,b,m) for a,b in zip(p['at'],q['at'])] if q else [p['at'][0]+168*m,*p['at'][1:]]; R[k]=(r,1. if q else 1-v)
        for r,a in R.values(): s.shadow(r,20,a)
        for k,(r,a) in R.items(): s.glass(r,A[k]['radius'],a)
        for k,(r,a) in R.items():
            if k!='apps': s.view(A[k],r[0],r[1],a); continue
            s.cut=min(round((r[0]+r[2]-2-s.x)*s.k),s.w)
            s.pic(A[k]['file'],r[0],r[1],*A[k]['at'][2:],1-v); s.pic(B[k]['file'],r[0],r[1],*B[k]['at'][2:],v)
            to={p['key']:p for p in B[k]['sprites']}; was={p['key']:p for p in A[k]['sprites']}
            for key in [p['key'] for p in B[k]['sprites'] if p['key'] not in was]+[p['key'] for p in A[k]['sprites']][::-1]:
                a,b=was.get(key),to.get(key); x=(a or b)['at']; z=(b or a)['at']; q=[mix(c,d,m) for c,d in zip(x,z)]
                s.pic((b or a)['file'],r[0]+q[0],r[1]+q[1],q[2],q[3],1 if a and b else v if b else 1-v)
            s.cut=s.w
        come,go=smooth((t-.5)/.95),smooth((t-4.1)/1.1); wander=30*math.sin(max(t-1.9,0)*1.5)*(1-go)
        s.pointer(mix(mix(1390,1272,come),1360,go)+wander*(t>1.9),mix(mix(1000,1046,come),986,go),smooth((t-.4)/.3)*(1-smooth((t-4.9)/.3)))
    save('apps',s,L,draw,3.2)

def cards():
    l=layers('cards','player-deck','player-deck:1','player-deck:2'); V=[l.j[k] for k in ('player-deck','player-deck:1','player-deck:2')]; F=[next(p for p in v['sprites'] if p['key']=='front') for v in V]; L=7.5
    s=Stage(l,700,206,1.9,-122,-20); T=(.6,3.1,5.6)
    def draw(t):
        r=[0,0,456,166]; s.shadow(r,28); s.glass(r,28); s.view(V[0],0,0,sprites=False)
        n=max((i for i in range(3) if T[i]<=t),default=2); u=(t-T[n])%L; new,old=(n+1)%3,n; x,y,w,h=F[0]['at']; a=smooth(u/.28)
        s.pic(F[old]['file'],x,y+spring(u,0,9),w,h,gone(a),zoom=spring(u,1,.94)); s.pic(F[new]['file'],x,y+spring(u,9,0),w,h,come(a),zoom=spring(u,.94,1) if u<.6 else 1.)
        # The wheel that turns them.
        X,Y=508,62; z=(.5-s.far((X,Y,26,42),13)*s.k).clip(0,1); d=s.far((X,Y,26,42),13); s.over((255,255,255),(1.1-np.abs(d+.7)*1.4).clip(0,1)*.8)
        q=smooth(u/.3) if u<.3 else 1; s.over((255,255,255),(.5-s.far((X+11.4,Y+8+(9*q if u<.45 else 9*(1-smooth((u-.45)/.4))),3.2,8),1.6)*s.k).clip(0,1)*(.55+.45*math.exp(-u*3)))
    save('cards',s,L,draw,2.5)

def sounds():
    l=layers('sounds','sounds-none','sounds-two','sounds-muted'); Q,U,M=l.bar('sounds-none'),l.bar('sounds-two'),l.bar('sounds-muted'); L=10.; A=Q['apps']; x,y,w,h=A['at']
    s=Stage(l,560,92,2.3,x+w/2-280,1080-92,soft=60); of=lambda v:{p['key']:p for p in v['apps']['sprites']}; q,u,m=of(Q),of(U),of(M)
    # The song plays, then the book; the song is muted and heard again; both end.
    song=Track(L,(.8,1.),(8.6,0.),way=(9.,1.)); mute=Track(L,(4.6,1.),(6.6,0.),way=(12.,1.)); book=Track(L,(2.6,1.),(8.6,0.),way=(9.,1.)); on=lambda f,t:min(max(f(t),0),1)
    def draw(t):
        for v in Q.values(): s.shadow(v['at'],v['radius']); s.glass(v['at'],v['radius'])
        for k,v in Q.items():
            if k!='apps': s.view(v,*v['at'][:2])
        s.pic(A['file'],x,y,w,h); a,g,r=on(song,t),on(mute,t),on(book,t)
        def put(p,a): c=p['at']; s.pic(p['file'],x+c[0],y+c[1],c[2],c[3],a)
        put(u['sound:Music'],a*(1-g)); put(m['sound:Music'],a*g); put(u['sound:Books'],r)
        for k,p in q.items(): put(p,1.)
        put(u['dot:Books'],r)
    save('sounds',s,L,draw,5.6)

def counts():
    N=[0,1,2,3,4,5,8]; l=layers('counts',*[f'badges:{n}' for n in N]); V=[l.bar(f'badges:{n}')['apps'] for n in N]; A=V[0]; L=8.; x,y,w,h=A['at']
    s=Stage(l,560,92,2.3,x+w/2-280,1080-92,soft=60); T=[(.8,1),(1.6,2),(2.4,3),(3.2,4),(4.,5),(4.8,6),(7.,0)]
    see=[Track(L,*[(t,float(n==i)) for t,n in T],way=(16.,1.)) for i in range(len(N))]
    def draw(t):
        for v in l.bar('badges:0').values(): s.shadow(v['at'],v['radius']); s.glass(v['at'],v['radius'])
        for k,v in l.bar('badges:0').items(): s.view(v,*v['at'][:2])
        for i,v in enumerate(V):
            for p in v['sprites']:
                b=p.get('badge')
                if b and (p['key']=='Mail' or i==0): q=b['at']; s.pic(b['file'],x+q[0],y+q[1],q[2],q[3],min(max(see[i](t),0),1) if p['key']=='Mail' else 1.)
    save('counts',s,L,draw,3.1)
if __name__=='__main__':
    with ProcessPoolExecutor() as p:
        for r in [p.submit(globals()[n]) for n in WHICH]: r.result()
