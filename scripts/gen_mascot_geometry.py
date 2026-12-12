import re, math, json
import numpy as np

def parse(d, n=10):
    t = re.findall(r'[MLCQZ]|-?\d+\.?\d*', d)
    i=0; pts=[]; cur=None; start=None; cmd=None
    def num():
        nonlocal i
        v=float(t[i]); i+=1; return v
    while i<len(t):
        if t[i] in 'MLCQZ': cmd=t[i]; i+=1
        if cmd=='M':
            cur=(num(),num()); start=cur; pts.append(cur); cmd='L'
        elif cmd=='L':
            cur=(num(),num()); pts.append(cur)
        elif cmd=='C':
            p1=(num(),num()); p2=(num(),num()); p3=(num(),num())
            for k in range(1,n+1):
                u=k/n; v=1-u
                pts.append((v**3*cur[0]+3*v*v*u*p1[0]+3*v*u*u*p2[0]+u**3*p3[0],
                            v**3*cur[1]+3*v*v*u*p1[1]+3*v*u*u*p2[1]+u**3*p3[1]))
            cur=p3
        elif cmd=='Q':
            p1=(num(),num()); p2=(num(),num())
            for k in range(1,n+1):
                u=k/n; v=1-u
                pts.append((v*v*cur[0]+2*v*u*p1[0]+u*u*p2[0], v*v*cur[1]+2*v*u*p1[1]+u*u*p2[1]))
            cur=p2
        elif cmd=='Z':
            cmd=None
    # drop closing duplicate
    if len(pts)>1 and math.dist(pts[0],pts[-1])<1e-6: pts.pop()
    return pts

def area(p): return 0.5*sum(p[i][0]*p[(i+1)%len(p)][1]-p[(i+1)%len(p)][0]*p[i][1] for i in range(len(p)))

def earclip(poly):
    P=list(poly)
    if area(P)<0: P=P[::-1]
    idx=list(range(len(P))); tris=[]
    def cross(a,b,c): return (b[0]-a[0])*(c[1]-a[1])-(b[1]-a[1])*(c[0]-a[0])
    def inside(p,a,b,c):
        return cross(a,b,p)>=-1e-9 and cross(b,c,p)>=-1e-9 and cross(c,a,p)>=-1e-9
    guard=0
    while len(idx)>3 and guard<100000:
        guard+=1; clipped=False
        for k in range(len(idx)):
            a,b,c=idx[k-1],idx[k],idx[(k+1)%len(idx)]
            if cross(P[a],P[b],P[c])<=1e-9: continue
            if any(inside(P[j],P[a],P[b],P[c]) for j in idx if j not in (a,b,c)): continue
            tris.append((a,b,c)); idx.pop(k); clipped=True; break
        if not clipped:
            # degenerate: drop a collinear vertex
            idx.pop(0)
    if len(idx)==3: tris.append(tuple(idx))
    return P,tris

def xf_page(p):
    a=math.radians(8.7); x,y=p
    return (985+x*math.cos(a)-y*math.sin(a), 65+x*math.sin(a)+y*math.cos(a))

def rr(x,y,w,h,r,n=5):
    pts=[]
    for (cx,cy,a0) in [(x+w-r,y+r,-90),(x+w-r,y+h-r,0),(x+r,y+h-r,90),(x+r,y+r,180)]:
        for k in range(n+1):
            a=math.radians(a0+90*k/n); pts.append((cx+r*math.cos(a),cy+r*math.sin(a)))
    return pts

D = dict(
 LEG1="M 392 566 C 352 596 336 646 376 676 C 386 650 388 626 424 592 Z",
 LEG2="M 432 602 C 422 632 440 660 464 670 C 472 652 472 636 468 612 Z",
 LEG3="M 866 552 C 882 592 892 632 884 676 C 918 668 924 622 902 566 Z",
 LEG4="M 930 512 C 986 530 1016 592 996 642 C 988 662 978 670 970 664 C 966 630 952 602 930 576 Z",
 BODY="M 432 482 C 448 380 560 300 692 300 C 822 300 905 380 938 492 C 925 530 870 565 800 590 L 768 572 L 650 582 L 628 602 L 590 572 C 520 545 450 520 432 482 Z",
 HILITE="M 440 470 C 470 380 570 322 690 322 C 640 340 520 380 470 500 Z",
 ARM_L="M 356 506 C 364 478 404 468 440 480 L 432 548 C 402 548 372 540 358 526 Z",
 CLAW_L="M 428 504 C 432 472 484 470 534 500 C 576 526 602 560 594 586 C 562 572 522 556 508 570 C 532 596 582 610 600 624 C 586 652 522 666 472 646 C 428 626 414 570 428 504 Z",
 CLAW_R="M 928 498 C 958 474 958 450 946 424 C 920 392 904 346 916 306 C 928 268 972 264 990 306 C 996 324 998 338 1004 348 C 1022 326 1054 330 1060 358 C 1062 370 1066 378 1072 382 C 1112 372 1122 440 1074 472 C 1034 498 974 504 928 498 Z",
 MOUTH="M 674 460 Q 710 452 744 454 Q 744 490 714 506 Q 680 498 674 460 Z",
 TONGUE="M 690 488 Q 712 474 732 488 Q 716 504 700 500 Z",
)
crest=[(426,478),(412,416),(448,399),(430,370),(471,360),(462,329),(505,326),(506,294),(548,299),(559,268),(599,280),(619,252),(654,270),(682,246),(710,270),(745,252),(765,280),(805,268),(816,299),(858,294),(859,326),(902,329),(893,360),(934,370),(916,399),(952,416),(945,480),(690,520)]

parts={k:parse(v) for k,v in D.items()}
parts['CREST']=crest
# page (rotated into logo space)
parts['PAGE']=[xf_page(p) for p in parse("M 6 0 L 143 0 L 205 62 L 205 292 L 0 292 L 0 6 Q 0 0 6 0 Z",4)]
parts['FOLD']=[xf_page(p) for p in parse("M 143 0 L 205 62 L 150 54 Q 143 52 143 44 Z",4)]
parts['BADGE']=[xf_page(p) for p in rr(17,78,175,88,12)]

# --- body split: top arc & bottom outline
body=parts['BODY']
n=10
# index of point (938,492): 
ti=[i for i,p in enumerate(body) if abs(p[0]-938)<1e-6 and abs(p[1]-492)<1e-6][0]
top_line=body[:ti+1]
bot_line=body[ti:]+[body[0]]

# --- shadow overlay = shadow-curve region ∩ body, built by walking boundaries
def seg_int(a,b,c,d):
    r=(b[0]-a[0],b[1]-a[1]); s=(d[0]-c[0],d[1]-c[1])
    den=r[0]*s[1]-r[1]*s[0]
    if abs(den)<1e-12: return None
    t=((c[0]-a[0])*s[1]-(c[1]-a[1])*s[0])/den
    u=((c[0]-a[0])*r[1]-(c[1]-a[1])*r[0])/den
    if 0<=t<=1 and 0<=u<=1: return t,u,(a[0]+t*r[0],a[1]+t*r[1])
shadow_curve=parse("M 560 535 C 640 560 760 548 940 470",30)
# find crossing of shadow curve with closed body polyline
bpoly=body+[body[0]]
A=None
for i in range(len(shadow_curve)-1):
    for j in range(len(bpoly)-1):
        r=seg_int(shadow_curve[i],shadow_curve[i+1],bpoly[j],bpoly[j+1])
        if r: A=(i,j,r[2]); break
    if A: break
print('A',A)
# find crossing of vertical x=560 (y 535..640) with body
Bc=None
for j in range(len(bpoly)-1):
    r=seg_int((560,535),(560,640),bpoly[j],bpoly[j+1])
    if r: Bc=(j,r[2]); break
print('B',Bc)
ia,ja,pa=A; jb,pb=Bc
shadow=[shadow_curve[0]]+shadow_curve[1:ia+1]+[pa]
# walk body from segment ja forward to jb
j=ja
while True:
    j=(j+1)%(len(bpoly)-1)
    if j==(jb+1)%(len(bpoly)-1): break
    shadow.append(bpoly[j])
shadow.append(pb)
parts['SHADOW']=shadow

# check highlight inside body
from matplotlib.path import Path
bp=Path(body)
print('hilite inside:',bp.contains_points(parts['HILITE']).all())

# --- PDF letters (page-local -> logo)
gx,gy=38.1,147.0
def gl(pts): return [xf_page((x+gx,y+gy)) for x,y in pts]
letters={
 'P':[gl([(10.3,-46),(10.3,-3)]), gl([(10,-43.5),(22,-43.5),(32,-40),(35.5,-33),(32,-26),(22,-22.5),(10,-22.5)])],
 'D':[gl([(54,-43.5),(54,-5.5)]), gl([(54,-43.5),(66,-43.5),(78,-39),(85,-30),(85,-19),(78,-10),(66,-5.5),(54,-5.5)])],
 'F':[gl([(105,-46),(105,-3)]), gl([(105,-44),(130,-44)]), gl([(105,-24.5),(124,-24.5)])],
}
lines=[[xf_page((25,202)),xf_page((150,202))],[xf_page((25,230)),xf_page((140,230))]]

# --- bbox
allp=[]
for k,v in parts.items():
    if k in ('SHADOW','HILITE'): continue
    allp+=v
allp+=[(680-365,662),(680+365,662),(896,98),(924,128),(868,150),(908,162)]
xs=[p[0] for p in allp]; ys=[p[1] for p in allp]
bb=(min(xs)-8,min(ys)-8,max(xs)+8,max(ys)+8)
print('bbox',bb, (bb[2]-bb[0]),(bb[3]-bb[1]))

def f(v): return ('%.1f'%v).rstrip('0').rstrip('.') if '.' in '%.1f'%v else '%.1f'%v
def arr(pts): return '&['+','.join('[%s,%s]'%(('%.1f'%x),('%.1f'%y)) for x,y in pts)+']'
out=[]
def emit_part(name,poly):
    P,tris=earclip(poly)
    # sanity: area equal
    ta=sum(abs(0.5*((P[b][0]-P[a][0])*(P[c][1]-P[a][1])-(P[b][1]-P[a][1])*(P[c][0]-P[a][0]))) for a,b,c in tris)
    print(name,len(P),len(tris),'area ratio %.3f'%(ta/abs(area(P))))
    idx=','.join(str(i) for t in tris for i in t)
    out.append('const P_%s: Part = Part { v: %s, t: &[%s] };'%(name,arr(P),idx))
for k in ['LEG1','LEG2','LEG3','LEG4','CREST','BODY','HILITE','SHADOW','ARM_L','CLAW_L','CLAW_R','MOUTH','TONGUE','PAGE','FOLD','BADGE']:
    emit_part(k,parts[k])
out.append('const BODY_TOP: &[[f32; 2]] = %s;'%arr(top_line))
out.append('const BODY_BOT: &[[f32; 2]] = %s;'%arr(bot_line))
for L,strokes in letters.items():
    for i,s in enumerate(strokes):
        out.append('const GLYPH_%s%d: &[[f32; 2]] = %s;'%(L,i,arr(s)))
for i,l in enumerate(lines):
    out.append('const PAGE_LINE%d: &[[f32; 2]] = %s;'%(i,arr(l)))
out.append('const BB_X0: f32 = %.1f;\nconst BB_Y0: f32 = %.1f;\nconst BB_W: f32 = %.1f;\nconst BB_H: f32 = %.1f;'%(bb[0],bb[1],bb[2]-bb[0],bb[3]-bb[1]))
open('geom.rs','w').write('\n'.join(out)+'\n')
json.dump({'parts':{k:v for k,v in parts.items()},'top':top_line,'bot':bot_line,'letters':letters,'lines':lines,'bb':bb},open('geom.json','w'))
print('bytes',len('\n'.join(out)))
