import math, sys
W,H=1860,1330
o=[]
def poly(pts,fill,extra=""): o.append('<polygon points="%s" fill="%s" stroke="%s" stroke-width=".8" stroke-linejoin="round" %s/>'%(" ".join("%.1f,%.1f"%p for p in pts),fill,fill,extra))
def text(x,y,s,size=20,fill="#C9D6DA",w=400,anchor="start"): o.append(f'<text x="{x}" y="{y}" font-size="{size}" fill="{fill}" font-weight="{w}" text-anchor="{anchor}">{s}</text>')
def rgb(h): return [int(h[i:i+2],16) for i in (1,3,5)]
def mix(a,b,t): return "#%02x%02x%02x"%tuple(round(x+(y-x)*max(0,min(1,t))) for x,y in zip(rgb(a),rgb(b)))
V=dict(T=(0,-132),A=(46,-120),B=(74,-78),C=(77,-18),D=(62,46),E=(30,90),F=(0,99),M=(0,-46),O=(54,-50),N=(0,24),P=(17,29),Q=(45,12),R=(25,55),S=(0,53),U=(0,68))
FACES=[("TAM",.62),("ABO",.42),("AOM",.55),("BCO",.25),("OCQ",.34),("MOQ",.40),("MQP",.52),("MPN",.72),("QCD",.22),("QDR",.30),("QRP",.44),("PRS",.38),("NPS",.30),("RDE",.20),("REU",.34),("UEF",.26),("RUS",.42)]
def head(cx,cy,skin,shadow,rim,wide=1.0,jaw=1.0,flat=False):
    def pt(k,s):
        x,y=V[k]; j=jaw if k in "DEF" else 1
        return (cx+s*x*wide*j,cy+y)
    for s in (-1,1):
        for f,l in FACES:
            t=l+(.34 if s<0 else -.12)
            if flat: t=.95 if s<0 else .12
            poly([pt(k,s) for k in f],mix(shadow,skin,t))
    poly([pt("B",1),pt("C",1),pt("D",1),(pt("D",1)[0]-7,pt("D",1)[1]-4),(pt("C",1)[0]-8,pt("C",1)[1]),(pt("B",1)[0]-7,pt("B",1)[1]+4)],rim)
    return pt
def eyes(cx,cy,iris,brow,tilt=0,heavy=0):
    for s in (-1,1):
        a=(cx+s*14,cy-24+tilt);b=(cx+s*30,cy-33+heavy);c=(cx+s*48,cy-26);d=(cx+s*30,cy-19)
        poly([a,b,c,d],"#0b1114"); poly([(cx+s*25,cy-30+heavy),(cx+s*36,cy-30+heavy),(cx+s*34,cy-20),(cx+s*27,cy-20)],iris)
        poly([(cx+s*10,cy-42+tilt),(cx+s*34,cy-54),(cx+s*56,cy-44),(cx+s*34,cy-46)],brow)
def mouth(cx,cy,c): poly([(cx-23,cy+56),(cx,cy+53),(cx+23,cy+56),(cx,cy+61)],c)
def ring(cx,cy,rx,ry,col,w,front=None):
    d=f"M {cx-rx} {cy} A {rx} {ry} 0 0 {0 if front else 1} {cx+rx} {cy}" if front is not None else f"M {cx-rx} {cy} A {rx} {ry} 0 1 0 {cx+rx} {cy} A {rx} {ry} 0 1 0 {cx-rx} {cy}"
    o.append(f'<path d="{d}" fill="none" stroke="{col}" stroke-width="{w+12}" opacity=".35" filter="url(#g)"/><path d="{d}" fill="none" stroke="{col}" stroke-width="{w}"/>')
def bell(cx,cy,flat=False):
    n=8; top=[];bot=[]
    for i in range(n+1):
        a=math.pi*i/n; top.append((cx-118*math.cos(a),cy+34*math.sin(a))); bot.append((cx-205*math.cos(a),cy+92+62*math.sin(a)))
    for i in range(n):
        t=.95-i*.115
        if flat: t=.8 if i<4 else .1
        poly([top[i],top[i+1],bot[i+1],bot[i]],mix("#143840","#7FB5A6",t))
    ring(cx,cy+92,205,62,"#2EF2D0",9,True)
def cord(x,y,n,col="#D9C79A",gap=15):
    o.append(f'<path d="M {x} {y} q 7 {n*gap/2} 0 {n*gap+22}" stroke="{col}" stroke-width="4" fill="none"/>')
    for i in range(n):
        yy=y+14+i*gap; xx=x+7*math.sin(math.pi*(i+1)/(n+1))*.6; poly([(xx-7,yy),(xx,yy-5),(xx+7,yy),(xx,yy+5)],col)
def teya(cx,cy,flat=False):
    hair="#26363d"
    poly([(cx-84,cy-70),(cx-62,cy-140),(cx,cy-164),(cx+62,cy-140),(cx+84,cy-70),(cx+78,cy+10),(cx-78,cy+10)],"#16242a")
    poly([(cx-24,cy-160),(cx-34,cy-190),(cx,cy-208),(cx+34,cy-190),(cx+24,cy-160)],hair)
    poly([(cx-38,cy+60),(cx+38,cy+60),(cx+48,cy+150),(cx-48,cy+150)],"#4a3027")
    head(cx,cy,"#C98F68","#43271f","#2EF2D0",.95,.92,flat)
    poly([(cx-74,cy-70),(cx-50,cy-128),(cx,cy-150),(cx-6,cy-112),(cx-46,cy-92)],mix(hair,"#8fb0b0",.3))
    poly([(cx+74,cy-70),(cx+50,cy-128),(cx,cy-150),(cx-6,cy-112),(cx+46,cy-92)],hair)
    poly([(cx-30,cy-141),(cx-18,cy-146),(cx-14,cy-110),(cx-26,cy-105)],"#C9D6DA")
    eyes(cx,cy,"#7FE8D6","#1b1512",0,3); mouth(cx,cy,"#6d352c")
    bell(cx,cy+108,flat); cord(cx-88,cy+150,11,gap=11)
def bart(cx,cy,flat=False):
    poly([(cx+70,cy+150),(cx+82,cy-120),(cx+128,cy-128),(cx+146,cy+150)],"#241c19"); poly([(cx+82,cy-120),(cx+128,cy-128),(cx+122,cy-140),(cx+88,cy-134)],"#FF6A1A","filter='url(#s)'")
    poly([(cx+82,cy-120),(cx+100,cy-123),(cx+98,cy+150),(cx+70,cy+150)],"#4a3a33")
    poly([(cx-50,cy+50),(cx+50,cy+50),(cx+64,cy+150),(cx-64,cy+150)],"#3a2620")
    head(cx,cy,"#B98A72","#2e1a15","#FF6A1A",1.1,1.14,flat)
    g="#8d8680"
    poly([(cx-83,cy-60),(cx-70,cy-124),(cx-20,cy-146),(cx+44,cy-138),(cx+80,cy-104),(cx+83,cy-60),(cx+60,cy-104),(cx-10,cy-120),(cx-58,cy-100)],mix(g,"#2a2320",.45))
    for s in (-1,1):
        c=mix("#3a322e",g,.75 if s<0 else .2)
        poly([(cx+s*84,cy-4),(cx+s*78,cy+50),(cx+s*38,cy+104),(cx,cy+118),(cx,cy+76),(cx+s*30,cy+68),(cx+s*52,cy+36)],c)
        poly([(cx,cy+40),(cx+s*30,cy+48),(cx+s*32,cy+60),(cx,cy+52)],c)
    eyes(cx,cy,"#FFB46B","#5b534e",3,6)
    poly([(cx-66,cy-66),(cx-58,cy-68),(cx-46,cy+16),(cx-54,cy+18)],"#7a3d2c")
    L=[(cx-190,cy+250),(cx-176,cy+142),(cx-92,cy+104),(cx,cy+150),(cx,cy+262)]; poly(L,"#8C4A2F" if not flat else "#a35a3a"); poly([(cx-176,cy+142),(cx-92,cy+104),(cx,cy+150),(cx-40,cy+176)],"#b0683f")
    poly([(cx,cy+150),(cx+82,cy+112),(cx+184,cy+150),(cx+196,cy+250),(cx,cy+262)],"#3E3632" if not flat else "#1b1412"); poly([(cx,cy+150),(cx+82,cy+112),(cx+184,cy+150),(cx+40,cy+180)],"#564a44" if not flat else "#2a1f1b")
    for i in range(4): poly([(cx+34+i*22,cy+196),(cx+44+i*22,cy+196),(cx+44+i*22,cy+240),(cx+34+i*22,cy+240)],"#FF6A1A","filter='url(#s)'")
def panel(i,j,bg):
    x,y=40+i*600,150+j*560; o.append(f'<rect x="{x}" y="{y}" width="580" height="530" fill="{bg}"/><clipPath id="c{i}{j}"><rect x="{x}" y="{y}" width="580" height="530"/></clipPath><g clip-path="url(#c{i}{j})">'); return x+290,y+235
def end(x,y,name,note,c):
    o.append(f'<rect x="{x-290}" y="{y+225}" width="580" height="70" fill="#070d11" opacity=".86"/></g>'); text(x-268,y+254,name,22,c,700); text(x-268,y+280,note,16)
# A
x,y=panel(0,0,"url(#la)"); teya(x,y-10); end(x,y,"Teya Slackwater","Colonel, Breakers. Eleven knots, one short of a shore name","#2EF2D0")
x,y=panel(0,1,"url(#sa)"); bart(x,y-20); end(x,y,"Bartolm Quench","Captain, Bellows. Lost his faith, kept the schedule","#FF8A45")
# B
x,y=panel(1,0,"#7FB5A6")
for r in range(6): o.append(f'<circle cx="{x}" cy="{y-20}" r="{330-r*42}" fill="{"#1E4B57" if r%2 else "#2f6a70"}"/>')
teya(x,y-10,True); end(x,y,"Teya Slackwater","Two tones, tide rings behind her","#2EF2D0")
x,y=panel(1,1,"#8C4A2F")
poly([(x-215,y+300),(x-215,y-120),(x-110,y-215),(x+110,y-215),(x+215,y-120),(x+215,y+300)],"#FF8A45");
for i in range(7): poly([(x-190+i*60,y-300),(x-168+i*60,y-300),(x-168+i*60,y+300),(x-190+i*60,y+300)],"#7a3a22","opacity='.55'")
bart(x,y-20,True); end(x,y,"Bartolm Quench","Two tones, furnace door behind him","#FF8A45")
# C
x,y=panel(2,0,"#0a171c");
poly([(x-46,y-30),(x-30,y-84),(x+30,y-84),(x+46,y-30)],"#5d8f86"); poly([(x-118,y-24),(x-46,y-60),(x+46,y-60),(x+118,y-24),(x,y+20)],"#0C1C22")
bell(x,y-24); cord(x+120,y-190,11,gap=17); o.append(f'<path d="M {x+100} {y-190} h 40" stroke="#7FB5A6" stroke-width="7"/>')
for i in range(9): o.append(f'<rect x="{x-240}" y="{y-190+i*15}" width="{150-(i*37)%60}" height="4" fill="#7FB5A6" opacity=".55"/>')
end(x,y,"Teya Slackwater","Her collar, her knot cord, her list of names","#2EF2D0")
x,y=panel(2,1,"#140d0b")
poly([(x-200,y+170),(x-170,y-150),(x-20,y-186),(x-6,y+190)],"#8C4A2F"); poly([(x-170,y-150),(x-20,y-186),(x-18,y-150),(x-166,y-116)],"#b0683f")
for i in range(9): o.append(f'<rect x="{x-158}" y="{y-88+i*25}" width="{118-(i*29)%44}" height="6" fill="#2a1510"/>')
poly([(x+40,y+190),(x+40,y-90),(x+90,y-140),(x+180,y-140),(x+225,y-90),(x+225,y+190)],"#3E3632"); poly([(x+62,y+160),(x+62,y-78),(x+98,y-114),(x+170,y-114),(x+203,y-78),(x+203,y+160)],"#1a1311")
for i in range(5): poly([(x+76+i*25,y-60),(x+90+i*25,y-60),(x+90+i*25,y+140),(x+76+i*25,y+140)],"#FF6A1A","filter='url(#s)'")
end(x,y,"Bartolm Quench","His ledger plate, still filled in, and his furnace door","#FF8A45")
heads=[("A  Faceted portraits","Same low-poly look as the units. Can age, scar and react."),("B  Two-tone posters","Bold and quick to read. Less room for emotion."),("C  Kit, no faces","Known by what they carry. Cheapest, but distant.")]
for i,(a,b) in enumerate(heads): text(42+i*600,104,a,28,"#fff",700); text(42+i*600,134,b,18,"#9fb3b9")
text(42,50,"Officer design directions",34,"#fff",700); text(W-42,50,"Cinder Rim Command (working title), concept sketches",18,"#9fb3b9",400,"end")
defs='''<defs><filter id="g" x="-50%" y="-150%" width="200%" height="400%"><feGaussianBlur stdDeviation="9"/></filter><filter id="s" x="-150%" y="-60%" width="400%" height="220%"><feGaussianBlur stdDeviation="5" result="b"/><feMerge><feMergeNode in="b"/><feMergeNode in="SourceGraphic"/></feMerge></filter>
<linearGradient id="la" x2="0" y2="1"><stop stop-color="#0b1d24"/><stop offset="1" stop-color="#1E4B57"/></linearGradient><linearGradient id="sa" x2="0" y2="1"><stop stop-color="#120F0E"/><stop offset="1" stop-color="#5a2c1b"/></linearGradient></defs>'''
open(sys.argv[1],"w").write(f'<html><body style="margin:0;background:#05090c"><svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{H}" viewBox="0 0 {W} {H}" font-family="Avenir Next, Helvetica">{defs}<rect width="{W}" height="{H}" fill="#05090c"/>{"".join(o)}</svg></body></html>')
