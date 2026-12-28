/* PIXEL ART for the camp on foot. Everything here is put together a pixel at a time, sixteen to a square, drawn once and kept. `walk.js` lays
   the finished pieces out on a small sheet and blows it up by a whole number, so that every pixel of the picture is as large as every other. */
const sprites=(()=>{
const {rnd,noise,sheet}=atlas.art,{PI,sin,cos,abs,min,max,sqrt,floor,round,ceil,hypot}=Math,TAU=2*PI,clamp=(x,a,b)=>max(a,min(b,x));
const LINE='#2a1b16',kept=new Map,keep=(key,make)=>{let s=kept.get(key);if(!s){if(kept.size>3000)kept.clear();kept.set(key,s=make())}return s};
const rgb=h=>[1,3,5].map(i=>parseInt(h.slice(i,i+2),16)),hex=a=>'#'+a.map(v=>clamp(round(v),0,255).toString(16).padStart(2,'0')).join('');
/* A shade darker (below 0) or lighter; darker leans to blue and lighter to yellow, as light does. */
const shade=(h,k)=>{const [r,g,b]=rgb(h);return k<0?hex([r*(1+k),g*(1+k),b*(1+k*.75)]):hex([r+(255-r)*k,g+(245-g)*k,b+(205-b)*k*.8])};
/* Which of the sixteen places in a small square turns first when one shade gives way to the next. */
const BAYER=[0,8,2,10,12,4,14,6,3,11,1,9,15,7,13,5].map(v=>(v+.5)/16),dither=(x,y)=>BAYER[(y&3)*4+(x&3)];

/* A sheet of loose pixels. */
class Pix{
 constructor(w,h){this.w=w;this.h=h;this.d=new Array(w*h).fill(null)}
 at(x,y){return x<0||y<0||x>=this.w||y>=this.h?null:this.d[y*this.w+x]}
 dot(x,y,c){x=round(x);y=round(y);if(x>=0&&y>=0&&x<this.w&&y<this.h)this.d[y*this.w+x]=c;return this}
 rect(x,y,w,h,c){for(let j=0;j<h;j++)for(let i=0;i<w;i++)this.dot(x+i,y+j,typeof c==='function'?c(x+i,y+j):c);return this}
 oval(x,y,rx,ry,c){for(let j=ceil(y-ry);j<=y+ry;j++)for(let i=ceil(x-rx);i<=x+rx;i++)if(((i-x)/rx)**2+((j-y)/ry)**2<=1)this.dot(i,j,typeof c==='function'?c(i,j):c);return this}
 line(x,y,a,b,c){const n=max(abs(a-x),abs(b-y),1);for(let i=0;i<=n;i++)this.dot(x+(a-x)*i/n,y+(b-y)*i/n,c);return this}
 rows(x,y,rows,ink){rows.forEach((r,j)=>[...r].forEach((ch,i)=>{if(ch!=='.'&&ink[ch])this.dot(x+i,y+j,ink[ch])}));return this}
 /* A dark line round whatever is there. */
 edge(c=LINE){const was=this.d.slice(),on=(x,y)=>x>=0&&y>=0&&x<this.w&&y<this.h&&was[y*this.w+x];for(let y=0;y<this.h;y++)for(let x=0;x<this.w;x++)if(!was[y*this.w+x]&&(on(x-1,y)||on(x+1,y)||on(x,y-1)||on(x,y+1)))this.d[y*this.w+x]=c;return this}
 flip(){for(let y=0;y<this.h;y++){const r=this.d.slice(y*this.w,(y+1)*this.w).reverse();for(let x=0;x<this.w;x++)this.d[y*this.w+x]=r[x]}return this}
 /* The finished piece, with the point of it that stands on the ground. */
 done(ax,ay){const C=sheet(this.w,this.h),c=C.getContext('2d'),im=c.createImageData(this.w,this.h);this.d.forEach((h,k)=>{if(h)im.data.set([...rgb(h),255],k*4)});c.putImageData(im,0,0);C.ax=ax;C.ay=ay;return C}}
/* ---- People ----
   Men are broad in the shoulder, in a tunic to the knee over bare legs, with short hair and often a beard. Women have long hair, bound up or
   covered, and a gown to the ground, narrow at a bright sash and wide at a bordered hem. So they can be told apart by their outline alone. */
const SKINS=['#d39a6a','#bd7f52','#a06a43','#e0b083'],HAIRS=['#2e1d18','#4a2d1c','#1f1a1e','#6b3f22'];
const MEN=['#6f7f45','#8a5a34','#4f6b80','#94793f','#5d5a52','#7c4a38','#46705f','#a08a62'],WOMEN=['#c2607a','#d9a33c','#4f8fb5','#9a66ac','#3f9c86','#d97b4a','#e6d3a6','#b04a5e'];
const HEAD={
 man:{front:['..HHHHHH..','.HHHHHHHH.','HHHhHHhHHH','HHSSSSSSHH','HSSSSSSSSH','SSESSSSESS','SSESSSSESS','sSSSssSSSs','.sSSSSSSs.','...sSSs...'],
  back:['..HHHHHH..','.HHHHHHHH.','HHHHHHHHHH','HHHHHHHHHH','HHHhHHhHHH','HHHHHHHHHH','SHHHHHHHHS','sHHhHHhHHs','.sSSSSSSs.','...sSSs...'],
  side:['..HHHHHH..','.HHHHHHHH.','HHHHHHHHHH','HHHHHSSSSS','HHHHSSSSSS','HHHSSSSESS','HHsSSSSESS','.HsSSSSSSS','..sSSSSSs.','...sSSs...']},
 woman:{front:['...HHHHHH...','..HHHHHHHH..','.HHHHhhHHHH.','.HHSSSSSSHH.','HHSSSSSSSSHH','HHSESSSSESHH','HhSESSSSEShH','HhPSSSSSSPhH','HhsSSrrSSshH','HH..sSSs..HH'],
  back:['...HHHHHH...','..HHHHHHHH..','.HHHHHHHHHH.','.HHHhHHhHHH.','HHHHhHHhHHHH','HHHHhHHhHHHH','HHHhHHHHhHHH','HHHhHHHHhHHH','HHHhHHHHhHHH','HHHHhHHhHHHH'],
  side:['...HHHHHH...','..HHHHHHHH..','.HHHHHHHHHH.','HHHHHHSSSSS.','HHHHHSSSSSS.','HHHHSSSSESS.','HHHhSSSSESS.','HHHhSPSSSSS.','HHHhsSSSSr..','HHHh.sSSs...']}};
const BEARD={front:[[7,'.BBBSSBBB.'],[8,'.BBBBBBBB.'],[9,'..BBBBBB..']],side:[[7,'....BBSSSS'],[8,'....BBBBBB'],[9,'.....BBBB.']]};
const BODY={
 man:{front:['..TTTTTTTT..','.TTTTTTTTTT.','TTTTTTTTTTTt','TTTTTTTTTTTt','SSTTTTTTTtSS','SSTTTTTTTtSS','SSGGGGGGGGSs','.sTTTTTTTts.','..TTTTTTTt..','..LLLLLLLL..'],
  side:['..TTTTTT..','..TTTTTTT.','.TTTTTTTt.','.TTTTTTTt.','.TTSSTTTt.','.TTSSTTTt.','.GGSSGGGG.','.TTSsTTTt.','.TTTTTTTt.','.LLLLLLLL.']},
 woman:{front:['...TTTTTT...','..TTTTTTTT..','..STTTTTTS..','..STTTTTtS..','..SGGGGGGS..','...TTTTTt...','..TTTTTTTt..','..TTTTTTTt..','.TTTTTTTTTt.','.TtTTTTtTTt.','TTtTTTTtTTTt','TTtTTTTtTTTt','LLLLLLLLLLLL'],
  side:['...TTTTT..','...TTTTTT.','..TTSSTTt.','..TTSSTTt.','..GGSSGGG.','..TTSSTTt.','..TTTTTTt.','.TTTTTTTt.','.TTTTTTTtt','.TTtTTTTTt','TTTtTTTTTt','TTTtTTTTTt','LLLLLLLLLL']}};
/* Bare legs, by the step: standing, and either foot forward. */
const LEGS={front:[['.SSS..SSs.','.SSS..SSs.','.FFF..FFF.'],['.SSS..SSs.','.SSS..FFF.','.FFF......'],['.SSS..SSs.','.FFF..SSs.','......FFF.']],side:[['..SSSSs.','..SSSs..','..FFFF..'],['.SSS.SSs.','SSS...SSs','FF.....FF'],['..SSSSs.','.FFSSs..','...FFFF.']]};
const CHILD={
 boy:{front:['..HHHHHH..','.HHHHHHHH.','HHHHHHHHHH','HHSSSSSSHH','SSESSSSESS','SSESSSSESS','.SSSSSSSS.','..sSSSSs..','.TTTTTTTT.','STTTTTTTtS','SGGGGGGGGS','.TTTTTTTt.'],back:['..HHHHHH..','.HHHHHHHH.','HHHHHHHHHH','HHHhHHhHHH','HHHHHHHHHH','SHHHHHHHHS','.HHHHHHHH.','..sSSSSs..','.TTTTTTTT.','STTTTTTTtS','SGGGGGGGGS','.TTTTTTTt.'],side:['..HHHHHH..','.HHHHHHHH.','HHHHHHHHHH','HHHHSSSSSS','HHHSSSSESS','HHSSSSSESS','.HSSSSSSS.','..sSSSSs..','..TTTTTT..','..TTSSTt..','..GGSSGG..','..TTTTTt..']},
 girl:{front:['..HHHHHH..','.HHHHHHHH.','HHHHhhHHHH','HHSSSSSSHH','HSESSSSESH','HSESSSSESH','HPSSSSSSPH','H.sSSSSs.H','L.TTTTTT.L','HSTTTTTTSH','.SGGGGGGS.','..TTTTTt..','.TTTTTTTt.','TTTTTTTTTt','LLLLLLLLLL'],back:['..HHHHHH..','.HHHHHHHH.','HHHHhhHHHH','HHHHhhHHHH','HHHHhhHHHH','HHHHhhHHHH','HHHHhhHHHH','H.sSSSSs.H','L.TTTTTT.L','HSTTTTTTSH','.SGGGGGGS.','..TTTTTt..','.TTTTTTTt.','TTTTTTTTTt','LLLLLLLLLL'],side:['..HHHHHH..','.HHHHHHHH.','HHHHHHHHHH','HHHHSSSSSS','HHHSSSSESS','HHSSSSSESS','HHSPSSSSS.','HH.sSSSs..','LL.TTTTT..','HH.TSSTt..','...GSSGG..','..TTTTTt..','..TTTTTTt.','.TTTTTTTTt','.LLLLLLLLL']}};

/* A child too small to walk, tied on with a cloth: in front in the first year, on the back in the second. Of two, one goes on either side. */
function baby(P,p,way,x,by){const l=p.babies||[];if(!l.length)return;const wrap='#f1e2b8',fold='#cdb07a',at=l.length>1?[l[0],l[1]]:l[0].age?[null,l[0]]:[l[0],null];
 const rim=(i,j)=>P.at(i,j)?LINE:null,head=(b,a,y,face)=>{const skin=SKINS[floor(rnd(b.id,3)*4)],hair=HAIRS[floor(rnd(b.id,2)*4)];P.rect(a,y-1,5,6,rim).rect(a-1,y,7,4,rim).rect(a,y,5,4,skin).rect(a,y,5,face?1:2,hair);if(face)P.dot(a+1,y+2,LINE).dot(a+3,y+2,LINE)};
 const pack=(a,y,w,h)=>{P.rect(a-1,y,w+2,h,rim).rect(a,y-1,w,h+2,rim).rect(a,y,w,h,(i,j)=>(i+j)%4===0?fold:wrap)};
 const strap=()=>{for(let i=0;i<8;i++)P.rect(x-4+i,by+(i>>1)+(i>5?1:0),1,2,wrap)};
 if(way==='side'){if(at[1]){pack(x-8,by+2,5,7);head(at[1],x-8,by-2,false)}if(at[0]){pack(x+2,by+3,5,5);head(at[0],x+2,by,true)}if(!at[0])P.rect(x-3,by+3,6,1,wrap)}
 else if(way==='back'){if(at[1]){pack(x-4,by+2,8,7);head(at[1],x-3,by-2,false)}else strap()}
 else{if(at[1]){P.rect(x-4,by,1,5,wrap).rect(x+3,by,1,5,wrap);head(at[1],x+3,by-2,true)}if(at[0]){strap();pack(x-4,by+4,8,4);head(at[0],x-4,by+1,true)}}}
/* Someone, by the way they face ('front', 'back' or 'side', looking right), the step they are at (0 to 2) and what is in their hands. The
   point that stands on the ground is the middle of the feet. */
function person(p,way,step,mine,tool){const woman=!!p.woman,age=p.age<5?0:p.age<11?1:p.age<16?2:p.age>=55?4:3,key=['p',p.id,age,woman,way,step,!!mine,!!p.chief,tool||'',...(p.babies||[]).map(b=>b.id+(b.age?'b':'f'))].join();return keep(key,()=>{
 const v=n=>rnd(p.id,n),skin=SKINS[floor(v(3)*4)],hair=age===4?'#d8d2c6':p.age>=42?'#85756a':HAIRS[floor(v(2)*4)],cloth=mine?(woman?'#c9303a':'#b3261e'):(woman?WOMEN:MEN)[floor(v(4)*8)],trim=mine?'#ffd866':woman?(rgb(cloth)[0]>200?'#8c3a52':'#f3e2b3'):shade(cloth,-.32);
 const ink={H:hair,h:shade(hair,-.28),S:skin,s:shade(skin,-.24),E:LINE,P:'#e08a72',r:'#a8443e',T:cloth,t:shade(cloth,-.25),G:mine?'#ffd866':woman?trim:'#4a2f1f',L:trim,F:'#54351f',B:age===4?'#e6e1d6':shade(hair,.08)};
 const P=new Pix(30,42),x=15,ground=38;
 if(age<3&&p.age<13){const rows=[...CHILD[woman?'girl':'boy'][way]];if(age===0)rows.splice(woman?11:10,woman?2:1);const w=rows[0].length,legs=woman?[step===2?'......FF..':step===1?'..FF......':'..FF..FF..']:[step===1?'.SSS......':step===2?'......SSS.':'.SSS..SSS.','.FF....FF.'],y=ground-rows.length-legs.length+1;P.rows(x-w/2,y,rows,ink).rows(x-5,y+rows.length,legs,ink)}
 else{const kind=woman?'woman':'man',head=HEAD[kind][way].slice(),body=BODY[kind][way==='side'?'side':'front'].slice(),short=age===2?2:0,wave=v(8);if(short)body.splice(woman?7:7,short);
  const legs=woman?[step===1?'..FF......':step===2?'......FF..':'..FF..FF..']:LEGS[way==='side'?'side':'front'][step],stoop=age===4?1:0,y=ground-head.length-body.length-legs.length+1,hy=y+stoop+(step?1:0)*0,by=y+head.length;
  P.rows(x-legs[0].length/2|0,by+body.length,legs,ink).rows(x-body[0].length/2,by,body,ink);
  if(!woman&&age>=3&&way!=='back'&&v(9)<(age===4?.85:.6))for(const [r,b] of BEARD[way])head[r]=[...head[r]].map((ch,i)=>b[i]&&b[i]!=='.'&&b[i]!=='S'?b[i]:ch).join('');
  P.rows(x-head[0].length/2,hy,head,ink);
  if(!woman&&age===4&&way!=='back'&&v(9)<.85)P.rect(way==='side'?x+1:x-2,by+stoop,4,3,ink.B);
  if(!woman&&age>=3&&v(12)<.25&&!p.chief){/* a band round the brow */P.rect(x-5,hy+3,10,1,shade(cloth,.35))}
  if(!woman&&age===3&&v(13)<.3){/* one shoulder bare */for(let j=0;j<4;j++)for(let i=0;i<4-j;i++){const a=x+(way==='back'?-5:1)+i+j*(way==='back'?0:1),b=by+j;if(way!=='side'&&P.at(a,b)===cloth)P.dot(a,b,skin)}}
  if(woman){const style=age===2?0:floor(wave*4);
   if(style===1){/* hair bound up in a knot */for(let j=7;j<head.length+3;j++)for(let i=0;i<12;i++){const a=x-6+i,b=hy+j;if((i<2||i>9||way==='back')&&[ink.H,ink.h].includes(P.at(a,b)))P.d[b*P.w+a]=way==='back'&&j===8?skin:null}
     if(way==='back')P.rows(x-5,by,BODY.woman.front.slice(0,2).map(r=>r.slice(1,11)),ink);way==='side'?P.oval(x-7,hy+3,2,2,hair).dot(x-7,hy+3,ink.h):P.rect(x-1,hy-4,2,1,hair).rect(x-2,hy-3,4,2,hair).rect(x-2,hy-1,4,1,trim)}
   else if(style===2){/* a shawl over the hair */const veil=shade(cloth,.45),fold=shade(cloth,.2);for(let j=0;j<P.h;j++)for(let i=0;i<P.w;i++){const c=P.at(i,j);if(c===ink.H)P.dot(i,j,veil);else if(c===ink.h)P.dot(i,j,fold)}}
   else if(style===3&&way!=='side'){/* two plaits, tied at the ends */const n=way==='back'?0:1;for(const d of [-1,1])for(let j=0;j<6;j++)P.rect(d<0?x-6+n*0:x+4,by+j,2,1,j===4?trim:j%2?ink.h:hair)}
   else if(way!=='back')for(const d of way==='side'?[-1]:[-1,1])P.rect(d<0?x-6:x+4,by,2,3,hair);else P.rect(x-5,by,10,4,(i,j)=>i%3?hair:ink.h)}
  baby(P,p,way,x,by);
  if(p.chief)P.rect(x-5,hy+2,10,1,'#f2c14b').dot(x-3,hy+1,'#f2c14b').dot(x+2,hy+1,'#f2c14b').dot(x,hy+1,'#fff0b0')}
 P.edge();const hx=x+9;if(tool==='guard')P.line(hx,ground,hx,ground-30,'#7a5230').rect(hx-1,ground-33,3,3,'#c9cdd0').dot(hx,ground-34,'#e6e9ea');else if(tool==='field'||tool==='forge'){P.line(hx,ground,hx,ground-20,'#7a5230');tool==='field'?P.rect(hx,ground-21,5,2,'#8f9499').rect(hx+4,ground-19,1,2,'#8f9499'):P.rect(hx-2,ground-23,6,4,'#777b82').rect(hx-2,ground-23,6,1,'#a5aab0')}else if(tool==='club')P.line(hx-1,ground-9,hx+2,ground-19,'#7a5230').line(hx,ground-9,hx+3,ground-19,'#9a7044').rect(hx+1,ground-23,4,5,'#8a6038').rect(hx+2,ground-23,2,4,'#a87b4e');else if(tool==='herd')P.line(hx,ground,hx,ground-25,'#8a6238').dot(hx+1,ground-26,'#8a6238').dot(hx+2,ground-26,'#8a6238').dot(hx+3,ground-25,'#8a6238');
 let top=0;while(top<P.h&&!P.d.slice(top*P.w,top*P.w+P.w).some(Boolean))top++;const C=P.done(x,ground+1);C.top=ground-top;return C})}

/* ---- Houses ---- */
const straw=(x,y)=>{const v=rnd(x>>1,(y*3+x)|0);return v<.2?'#a97f3a':v>.8?'#e9cc7c':(y+(x>>2))%4===0?'#b98f45':'#d4ae58'};
const plank=(x,y)=>x%4===0?'#5a3a22':rnd(x>>2,y>>2)<.2?'#8a6038':'#7a5230';
const daub=(a,b)=>(x,y)=>rnd(x,y)<.07?b:a;
/* A door with its frame, and a window. */
const door=(P,x,y,w=8,h=13)=>P.rect(x-1,y-h-1,w+2,h+1,'#4a2f1f').rect(x,y-h,w,h,(i)=>(i-x)%3===2?'#5a3820':'#7d5330').dot(x+w-2,y-(h>>1),'#e3b341');
const window_=(P,x,y)=>P.rect(x-1,y-1,7,8,'#5a3a22').rect(x,y,5,6,'#2c2330').rect(x+2,y,1,6,'#5a3a22').rect(x,y+3,5,1,'#5a3a22');
/* What stands on a plot: `w` pixels across. The point on the ground is the middle of its front. */
function dwelling(h,era){const w=round(h.r*2*32/3/2)*2,tent=h.make<0,stage=!tent&&h.done<1?floor(h.done*4):9,kind=stage<9?'site':tent?(era===0&&h.id%3===1?'lean':'tent'):h.make===0?(era===0?'lean':'hut'):h.make===2&&era>=4?'iron':era>=3?'bronze':era===2?'brick':'house',key=['h',kind,w,stage,h.col,!!h.tavern,h.id%7].join();return keep(key,()=>{
 const W=w+26,H=w+34,P=new Pix(W,H),cx=W>>1,l=cx-w/2,g=H-3,dx=round(cx-w*.175),col=h.col,dark=shade(col,-.3),lit=shade(col,.28),k=h.id%7;
 if(kind==='site'){for(const [a,b] of [[.1,.35],[.9,.35],[.1,0],[.9,0]])P.rect(l+w*a-1|0,g-w*b-6-stage*4|0,3,6+stage*4,(x,y)=>x%3?'#8a6038':'#6b4527');if(stage>1)P.rect(l+w*.1|0,g-w*.35-6-stage*4|0,w*.8|0,3,'#9a7044');P.oval(cx+2,g-w*.12,w*.2,w*.08,'#c2a673').rect(cx-w*.2|0,g-4,w*.4|0,3,(x,y)=>y%2?'#9a7044':'#7a5230')}
 else if(kind==='tent'){const top=g-w*.86|0;for(let y=top;y<=g;y++){const t=(y-top)/(g-top),a=w*.5*t+1;for(let x=ceil(cx-a);x<=cx+a;x++){const s=(x-cx)/a;P.dot(x,y,abs(t-.72)<.035?lit:s<-.25?lit:s>.55?dark:(x+y*2)%23===0?dark:col)}}
  for(let y=g-w*.42|0;y<=g;y++){const a=(y-g+w*.42)*.36;for(let x=ceil(dx+3-a);x<=dx+3+a;x++)P.dot(x,y,x>dx+3+a-2?dark:'#2c1c18')}P.line(cx-1,top,cx-5,top-6,'#7a5230').line(cx+1,top,cx+5,top-6,'#7a5230').line(cx,top,cx,top-5,'#8a6238')}
 else if(kind==='lean'){const top=g-w*.55|0;for(let y=top;y<=g;y++){const t=(y-top)/(g-top);for(let x=l+w*.12*(1-t)|0;x<=l+w-w*.1*(1-t);x++)P.dot(x,y,t<.55+.12*((x-l)/w)?((x*2+y)%19===0?dark:t<.12?lit:(x>>3)%3===1?dark:col):'#2c1c18')}for(const a of [.06,.5,.94])P.rect(l+w*a-1|0,top+3,2,g-top-2,'#8a6038')}
 else if(kind==='hut'){const wall=g-w*.34|0,top=g-w*.98|0;P.rect(l+w*.1|0,wall,w*.8|0,g-wall+1,(x,y)=>(y>>1)%2^(x>>2)%2?'#c9a873':'#b5925e');door(P,dx-1,g+1,8,max(11,w*.3|0));for(let y=top;y<=wall+4;y++){const t=(y-top)/(wall+4-top),a=w*.55*Math.pow(t,.72)+1;for(let x=ceil(cx-a);x<=cx+a;x++){const s=(x-cx)/a,c=straw(x,y);P.dot(x,y,abs(t-.5)<.05?col:s>.6?shade(c,-.2):s<-.5?shade(c,.15):c)}}for(let x=l;x<l+w;x+=3)P.rect(x,wall+5,1,2,'#a97f3a');P.rect(cx-1,top-3,3,4,'#8a6038')}
 else if(kind==='brick'){const roof=g-w*.62|0;P.rect(l,roof,w,g-roof+1,(x,y)=>y%5===0||(x+(floor(y/5)%2)*4)%9===0?'#b98d5e':rnd(x>>3,y>>2)<.2?'#cfa673':'#d9b482').rect(l,roof-w*.2|0,w,w*.2|0,(x,y)=>rnd(x,y)<.08?'#cfae80':'#e6cb9a').rect(l-1,roof-w*.2-2|0,w+2,3,'#c79c68').rect(l-1,roof-1,w+2,2,'#a87b4e');for(let x=l+4;x<l+w-3;x+=7)P.rect(x,roof+2,3,3,'#6b4527');door(P,dx-3,g+1);window_(P,l+w*.68|0,g-w*.4|0);P.rect(l,g-2,w,3,(x)=>x%5?col:dark);if(k%2)P.rect(l+w*.62|0,roof-w*.2-5|0,7,5,'#b5673c')}
 else{/* a gable roof over a front wall: thatch, painted tiles or red ones by the age */const eave=g-w*.4|0,top=g-w*.98|0,stone=kind==='iron',wall=kind==='house'?daub('#dcc293','#c9aa76'):kind==='bronze'?daub('#eedcb4','#dcc598'):(x,y)=>y>g-7?(y%4===0||(x+(y>>2)*3)%7===0?'#7d776d':'#a39c8f'):rnd(x,y)<.05?'#dfd3bb':'#f0e6cf';
  P.rect(l+2,eave,w-4,g-eave+1,wall);for(const x of [l+2,l+w-5])P.rect(x,eave,3,g-eave+1,stone?'#cfc6b2':'#7a5230');P.rect(l+2,eave,w-4,3,'#8d6a45');door(P,dx-3,g+1);window_(P,l+w*.68|0,g-w*.28|0);if(w>50)window_(P,l+w*.1+3|0,g-w*.28|0);if(kind==='bronze')P.rect(l+5,g-1,w-10,2,(x)=>(x>>1)%3?col:lit);
  for(let y=top;y<=eave+2;y++){const t=(y-top)/(eave+2-top),a=w*(.36+.18*t);for(let x=ceil(cx-a);x<=cx+a;x++){const s=(x-cx)/a,row=floor((y-top)/4),tile=(y-top)%4===3||(x+row%2*3+300)%6===0,c=kind==='house'?(abs(t-.5)<.06?col:straw(x,y)):tile?dark:rnd((x+row%2*3+300)/6|0,row+k)<.18?lit:col;P.dot(x,y,s>.72&&!tile?shade(c,-.14):c)}}
  P.rect(cx-w*.36-1|0,top-2,w*.72+3|0,3,kind==='house'?'#8a6038':lit).rect(cx-w*.54|0,eave+2,w*1.08+1|0,1,dark);if(kind!=='house'&&k<4)P.rect(cx+w*.16|0,top-7,6,9,(x,y)=>y%3===0?'#7d6a5c':'#a08c7c')}
 P.edge();
 if(h.tavern){const a=min(W-11,l+w+1),b=g-22;P.rect(a,b,2,23,'#6b4527').rect(a,b,9,2,'#6b4527').rect(a+3,b+3,7,8,(x,y)=>y===b+3||y===b+10?'#5a3a22':'#d9a33c').rect(a+5,b+5,3,4,'#fff0c0').rect(a+4,b+2,1,1,LINE).rect(a+8,b+2,1,1,LINE)}
 return P.done(cx,g+1)})}

/* ---- What grows, grazes and stands about ---- */
function tree(r,k,terrain){const kind=terrain===4?'palm':terrain===3||terrain===2&&k%3===0||k%7===0?'pine':'leaf',size=clamp(round(r*9),12,26),v=abs(k)%5;return keep(['t',kind,size,v].join(),()=>{const W=size*2+8,H=size*3+8,P=new Pix(W,H),x=W>>1,g=H-3;
 const G=kind==='pine'?['#1f4a3c','#2c6249','#3f7c55','#5d9a62']:[['#2f5a2e','#447a38','#639a45','#8fbd5a'],['#3a5f2a','#557f34','#789f42','#a5c25a'],['#2c5d3c','#3f7d49','#5c9d55','#86bf69'],['#4b5e28','#6b8032','#8f9f40','#bcc057'],['#2f5a2e','#447a38','#639a45','#8fbd5a']][v];
 if(kind==='palm'){for(let i=0;i<size*1.5;i++)P.rect(x-1+round(sin(i/size*1.3)*3),g-i,3,1,i%4?'#a37a4a':'#7d5834');const tx=x+2,ty=g-size*1.5;for(let a=0;a<7;a++){const t=PI+a/6*PI;for(let i=0;i<size*.85;i++){const px=tx+cos(t)*i,py=ty+sin(t)*i*.6+i*i/size*.55;P.rect(round(px),round(py),2,3,i%3?G[2]:G[1])}}P.oval(tx,ty+2,2,2,'#7d5834')}
 else if(kind==='pine'){P.rect(x-2,g-6,4,7,'#5f4027');for(let t=0;t<3;t++){const b=g-5-t*size*.55,h=size*.95,a=size*(.72-.16*t);for(let j=0;j<h;j++){const q=a*(1-j/h);for(let i=ceil(-q);i<=q;i++){const l=-i/a+j/h*.5+(rnd(i+t*9,j+v*31)-.5)*.7;P.dot(x+i,round(b-j),j<2?G[0]:l>.55?G[3]:l>.15?G[2]:l>-.35?G[1]:G[0])}}}}
 else{P.rect(x-2,g-size*.7,5,size*.7+1|0,(i)=>i>x?'#5a3a24':'#7a5232').rect(x-4,g,9,1,'#5a3a24');const blobs=[[0,-1.55,.72],[-.5,-1.1,.6],[.5,-1.1,.6],[0,-.95,.65]].map(([a,b,q],i)=>[x+a*size,g+(b)*size+(rnd(v,i)-.5)*3,q*size]);for(let j=0;j<H;j++)for(let i=0;i<W;i++){let best=-1,l=0;for(const [a,b,q] of blobs){const d=hypot(i-a,(j-b)*1.12)/q;if(d<=1+(rnd(i>>1,(j>>1)+v*7)-.5)*.16&&1-d>best){best=1-d;l=(-(i-a)*.45-(j-b)*.9)/q}}if(best<0)continue;const c=l+(rnd((i+j)>>1,(j>>1)+v*13)-.5)*.8;P.dot(i,j,G[c>.62?3:c>.12?2:c>-.45?1:0])}if(v===2)for(let i=0;i<7;i++){const a=round(x+(rnd(i,51)-.5)*size*1.3),b=round(g-size*(.8+rnd(i,52)));if(P.at(a,b))P.rect(a,b,2,2,'#d9503c')}}
 return P.edge('#1d2a20').done(x,g+1)})}
const GOAT=['.........WW.','........WWWk','k.......WWEW','WWWWWWWWWWWW','WWWWWWWWWW..','WWWwWWWWWW..','wWWWWWWWw...','.WW....WW...','.kk....kk...'],COW=['..............k..k','..............WWWW','k............WWWEW','WWWWWWWWWWWWWWWWWW','WWWWdddWWWWWWWWWPP','WWWddddWWWWddWW...','WWWWddWWWWWdWWW...','wWWWWWWWWWWWWWw...','wwWWWWWWWWWWww....','.WWw......WWw.....','.WWw......WWw.....','.kkk......kkk.....'];
const beast=(cow,k,left)=>keep(['b',cow,k%4,left].join(),()=>{const P=new Pix(24,18),c=cow?['#a86a3c','#e9dcc4','#7d4a2c','#c08a55'][k%4]:['#efe6d4','#b9a48a','#7a6250','#f7f1e3'][k%4];P.rows(cow?3:6,cow?3:6,cow?COW:GOAT,{W:c,w:shade(c,-.22),d:cow&&k%2?'#5a3826':shade(c,-.3),k:'#4a3a30',E:LINE,P:'#dba28c'}).edge();if(left)P.flip();return P.done(12,cow?15:15)});
const prop=(what,k)=>keep(['o',what,k%3].join(),()=>{const P=new Pix(22,22),g=19,c=['#b5673c','#c98a55','#9c5432'][k%3];
 if(what===0){for(const [x,r] of [[7,5],[15,3.4]]){P.oval(x,g-r,r,r,(i,j)=>i<x-r*.3?shade(c,.25):i>x+r*.4?shade(c,-.25):c).rect(x-2,g-r*2-2|0,5,3,shade(c,-.15)).rect(x-r|0,g-r|0,r*2+1|0,1,'#f0d9a8')}}
 else if(what===1)for(const [x,y] of [[4,0],[10,0],[16,0],[7,5],[13,5]])P.oval(x,g-3-y,2.8,2.8,'#8a5c34').oval(x,g-3-y,1.8,1.8,'#d1a067').dot(x,g-3-y,'#8a5c34');
 else if(what===2)P.rect(4,g-7,13,8,(x,y)=>(x+y)%3?'#c79f58':'#a37c3c').oval(10,g-8,6.5,3,(x,y)=>rnd(x,y+k)<.4?'#d9503c':'#7fa448').rect(5,g,11,1,'#8a6530');
 else{P.rect(3,g-15,2,16,'#7a5230').rect(17,g-15,2,16,'#7a5230').rect(2,g-15,18,2,'#8f6440');for(const x of [6,10,14])P.rect(x,g-13,3,8,(i,j)=>j%3?'#b98f66':'#9a6f4b').dot(x+1,g-5,'#9a6f4b')}
 return P.edge().done(11,g+1)});
const rock=(r,k)=>keep(['r',round(r*8),k&3].join(),()=>{const s=round(r*8),P=new Pix(s*2+6,s*2+6),x=s+3,g=s*2+2;P.oval(x,g-s*.65,s,s*.7,(i,j)=>{const l=-(i-x)*.5-(j-g+s*.65)+(rnd(i>>1,(j>>1)+k%4)-.5)*s*.7;return l>s*.45?'#cbc3b4':l>-s*.1?'#a59c8e':'#7f776d'});return P.edge().done(x,g+1)});
const tuft=(k,terrain)=>keep(['u',k&7,terrain].join(),()=>{const P=new Pix(12,10),v=k&7,c=terrain===4?'#a99a4e':'#5f8a3c';for(const [x,h] of [[3,4],[5,6],[7,5],[9,3]])P.line(x+(v&1),9,x+(x<6?-1:1)*(v&1?1:0),9-h,x%2?c:shade(c,-.2));if(v>4)P.rect(5,2,2,2,['#e8d25a','#e58aa0','#f3efe2'][v-5]).dot(8,4,['#e8d25a','#e58aa0','#f3efe2'][v-5]);return P.done(6,10)});
const stake=(stone,i)=>keep(['w',stone,i%4].join(),()=>{const P=new Pix(24,28),g=26;if(stone)P.rect(2,g-15,20,16,(x,y)=>(y-g+1)%5===0||(x+(floor((y-g+60)/5)%2)*5)%10===0?'#857d70':rnd(x>>2,y>>2)<.25?'#bdb4a2':'#aaa192').rect(2,g-16,20,2,'#d3cbb8'),i%2&&P.rect(6,g-22,11,7,(x,y)=>y===g-22?'#d3cbb8':'#aaa192');else for(const x of [3,9,15]){P.rect(x,g-19-(x+i)%3,5,20+(x+i)%3,(a)=>a===x?'#b98a55':a===x+4?'#6b4527':'#94683c').rect(x+1,g-21-(x+i)%3,3,2,'#b98a55').rect(x+5,g-12,1,2,'#6b4527')}return P.edge().done(12,g+1)});
const fire=f=>keep('f'+f,()=>{const P=new Pix(36,36),x=18,g=29;for(let i=0;i<10;i++){const a=i/10*TAU;P.oval(x+cos(a)*11,g-4+sin(a)*6,3,2.4,(p,q)=>q<g-5+sin(a)*6?'#b8ae9e':'#857b6e')}P.edge();P.oval(x,g-4,7,3.4,'#3a2620').line(x-6,g-3,x+5,g-6,'#7a5230').line(x-5,g-6,x+6,g-3,'#8f6440');for(let j=0;j<20;j++){const t=j/20,a=6*(1-t)*(.75+.4*sin(t*7+f*2.1)),m=x+sin(t*5+f*1.6)*2.2*t;for(let i=ceil(m-a);i<=m+a;i++)P.dot(i,g-4-j,abs(i-m)<a*.4&&t<.55?'#fff0a0':abs(i-m)<a*.75&&t<.75?'#ffb63c':'#e8602c')}return P.done(x,g-3)});
/* A strip of tilled ground, `w` by `h`, and what stands in it, `ripe` from 0 to 1 or bare. */
const field=(w,h,ripe,k)=>keep(['g',w,h,ripe,k%5].join(),()=>{const P=new Pix(w,h),R=ripe==null?null:ripe<.3?['#7fae4a','#5f8f3a']:ripe<.7?['#9cba4e','#6f9a3c']:['#efcb58','#c99a35'],tall=ripe==null?0:2+round(ripe*5);P.rect(0,0,w,h,(x,y)=>x<1||y<1||x>w-2||y>h-2?'#6e4e2e':y%8<2?'#6b4a2c':y%8<4?'#7d5834':rnd(x,y+k)<.12?'#a37a4c':'#91693f');if(R)for(let y=8;y<h-1;y+=8)for(let x=4;x<w-4;x+=4){const o=floor(rnd(x+k,y)*2);P.rect(x+o,y-tall,1,tall,R[1]).rect(x+o-1,y-tall-1,3,ripe>.7?3:2,R[0])}return P.done(w/2,h/2)});
/* Great works: baths, an arena, a forum or a temple, going up course by course, and broken off short once more than half of one has fallen. */
const ashlar=(a,b,c)=>(x,y)=>y%6===0||(x+(floor(y/6)%2)*5)%11===0?c:rnd(x>>2,y>>2)<.16?b:a;
const column=(P,x,top,g,w=6)=>P.rect(x,top,w,g-top,(i)=>i===x?'#fff6e0':i>x+w-3?'#b9ab90':'#e6dac0').rect(x-1,top-1,w+2,3,'#f3e8cd').rect(x-1,g-2,w+2,3,'#cbbd9f');
const work=(kind,pct,done)=>keep(['k',kind,round(pct/10),done].join(),()=>{const W=120,H=100,P=new Pix(W,H),x=60,g=94;
 if(kind===0){P.oval(x,g-34,34,30,(i,j)=>(i-x)*.6+(j-g+34)<-26?'#d6e6de':(i+j)%9===0?'#7fa79f':(i-x)>16?'#8db3aa':'#a9cabf').rect(12,g-34,96,35,ashlar('#ead9b4','#dcc79c','#c4ab7e')).rect(8,g-37,104,5,(i,j)=>j<g-35?'#fbeecb':'#c4ab7e').rect(x-1,g-70,3,8,'#e3b341');for(const a of [18,32,82,96])column(P,a,g-30,g);P.oval(x,g-14,13,15,'#3a2a34').rect(x-13,g-14,27,15,'#3a2a34').rect(x-13,g-6,27,7,(i,j)=>(i+j*3)%9<2?'#c8ecf2':'#4f9fc0')}
 else if(kind===1){P.oval(x,g-34,56,30,'#e8d8b4').oval(x,g-36,50,25,(i,j)=>floor(hypot((i-x)/50,(j-g+36)/25)*7)%2?'#c4ad84':'#dcc79c').oval(x,g-34,27,12,(i,j)=>rnd(i>>1,j)<.1?'#c99d57':'#dfb76c');for(let i=4;i<=116;i++){const t=(i-x)/56,b=g-34+30*sqrt(max(0,1-t*t));for(let j=round(b)-1;j<b+22-abs(t)*10&&j<=g;j++)P.dot(i,min(j,g),(i%12<6&&j>b+3)?'#4a3430':j<b+2?'#fbeecb':'#d3bd90')}}
 else{const roof=g-50;P.rect(10,g-8,100,9,(i,j)=>(j-g)%4===0?'#b9a67f':'#e6d8b6').rect(18,roof+6,84,38,'#5a4238');for(const a of [18,36,54,72,90])column(P,a+(a>54?3:0),roof+6,g-8,8);P.rect(12,roof,96,7,(i,j)=>j===roof?'#fff6e0':j>roof+4?'#b9a67f':'#ead9b4');if(kind===2)P.rect(10,roof-8,100,9,(i,j)=>(j-roof)%4===0||(i+(j>>2)*3)%6===0?'#8e3f2a':'#c4633f').rect(10,roof-10,100,2,'#dd8a5c');else for(let j=0;j<26;j++){const a=52*(1-j/26);for(let i=ceil(x-a);i<=x+a;i++)P.dot(i,roof-1-j,j<3||a-abs(i-x)<5?(i>x?'#b5803a':'#f0c552'):(i-x)**2+(j-10)**2<30?'#c9503c':'#e8d3a0')}}
 const fallen=done&&pct<50,to=done?fallen?null:0:g-(8+80*min(100,pct)/100);if(to!==0)for(let i=0;i<W;i++){const cut=fallen?g-30-14*sin(i*.13)-rnd(i>>2,5)*12:to-(floor(i/10)%2)*4;for(let j=0;j<cut&&j<H;j++)P.d[j*W+i]=null}
 if(fallen)P.d=P.d.map(c=>c&&shade('#'+rgb(c).map(v=>round(v*.6+62).toString(16).padStart(2,'0')).join(''),-.08));
 P.edge();if(!done)for(const a of [6,x,110])P.rect(a,g-84,2,85,'#8a6038').rect(max(2,a-6),g-46,14,2,'#a87b4e');return P.done(x,g+1)});
/* A ring of standing stones; raised, the tall pair bear a gilded lintel. */
const slab=(P,x,g,w,h,k)=>P.rect(x,g-h,w,h+1,(i,j)=>(j-g+h<2&&(i===x||i===x+w-1))?null:i<x+3?'#d6cfc0':i>x+w-4?'#837b70':rnd((i>>1)+k,j>>1)<.12?'#8f877b':rnd(i>>2,(j>>2)+k)<.18?'#7f9a62':'#b1a898');
const shrine=raised=>keep('s'+raised,()=>{const P=new Pix(104,84),g=80;slab(P,6,g-6,13,30,1);slab(P,85,g-6,13,34,2);slab(P,28,g,16,50,3);slab(P,60,g,16,raised?50:38,4);if(raised)P.rect(22,g-62,60,12,(i,j)=>j===g-62?'#ffe9a0':j>g-53?'#a8742a':(i-22)%10<2?'#c08a30':'#e8b742').oval(52,g-56,3,3,'#c9303a');P.rect(44,g-9,16,10,(i,j)=>j<g-7?'#d6cfc0':'#968d80').rect(48,g-13,8,4,(i,j)=>j<g-11?'#ffb63c':'#e8602c');return P.edge().done(52,g+1)});
const shadow=(w,h)=>keep(['d',w,h].join(),()=>{const C=sheet(w*2+1,h*2+1),c=C.getContext('2d'),P=new Pix(w*2+1,h*2+1).oval(w,h,w+.3,h+.3,'#2a1b16'),D=P.done(w,h);c.globalAlpha=.26;c.drawImage(D,0,0);C.ax=w;C.ay=h;return C});

/* ---- Under a roof ---- */
const GOODS={bow:P=>P.line(5,2,9,7,'#9a7044').line(9,7,9,10,'#9a7044').line(9,10,5,15,'#9a7044').line(5,2,5,15,'#e6dac0'),
 net:P=>P.rect(2,3,12,11,(x,y)=>(x+y)%3===0||(x-y+30)%3===0?'#c9b58a':null),
 stone:P=>P.oval(8,11,6,3.5,'#a59c8e').oval(8,9,3,2,'#cbc3b4'),
 cloth:P=>P.rect(3,3,10,11,(x,y)=>y%4===1?'#e6d3a6':'#b5543c').rect(3,3,10,1,'#7a5230'),
 shield:P=>P.oval(8,9,6,6.5,(x,y)=>hypot(x-8,y-9)<2?'#e3b341':hypot(x-8,y-9)>4.8?'#d9c9a0':'#a9372c'),
 armor:P=>P.rect(4,3,9,10,(x,y)=>(x+y)%3?'#8f9499':'#c9cdd0').rect(2,3,3,4,'#8f9499').rect(12,3,3,4,'#8f9499').rect(4,13,9,2,'#7a5230'),
 blade:P=>P.line(8,2,8,11,'#e0e4e6').line(9,3,9,11,'#a5aab0').rect(5,11,7,1,'#e3b341').rect(8,12,2,4,'#7a5230'),
 tool:P=>P.rect(7,4,2,12,'#8a6038').rect(3,3,10,3,'#8f9499').rect(3,3,10,1,'#c9cdd0'),
 wheel:P=>P.oval(8,9,6.5,6.5,(x,y)=>{const d=hypot(x-8,y-9);return d>4.6?'#8a6038':d<1.6||x===8||y===9?'#a87b4e':null}),
 pot:P=>P.oval(8,10,5,5,(x)=>x<6?'#d08a5c':'#b5673c').rect(6,3,5,3,'#a55c34').rect(4,9,9,1,'#f0d9a8')};
const looks=name=>/bow|spear/.test(name)?'bow':/net/.test(name)?'net':/grinding/.test(name)?'stone':/garment|wool/.test(name)?'cloth':/shield/.test(name)?'shield':/armor|mail/.test(name)?'armor':/weapon/.test(name)?'blade':/tool/.test(name)?'tool':/chariot/.test(name)?'wheel':'pot';
const good=name=>{const kind=looks(name);return keep('i'+kind,()=>{const P=new Pix(18,19);GOODS[kind](P);return P.edge().done(8,18)})};
/* The floor and walls of a room `half` squares to either side of the middle and `q` up and down from it, and a door in the wall below. The point is the middle square. */
const room=(kind,half,q,col)=>keep(['m',kind,half,q,col].join(),()=>{const w=(2*half+1)*16,h=(2*q+1)*16,m=10,up=34,P=new Pix(w+2*m,h+up+m),dark=shade(col,-.3);
 const wall=kind==='tent'?(x,y)=>x%26<2?'#7a5230':(y+x%5)%13===0?dark:x%26<9?shade(col,.18):col:kind==='hut'?(x,y)=>(y>>1)%2^(x>>2)%2?'#c9a873':'#b5925e':kind==='brick'?(x,y)=>y%6===0||(x+(floor(y/6)%2)*5)%11===0?'#b98d5e':'#d9b482':kind==='iron'?(x,y)=>y>up-12?(y%5===0||(x+floor(y/5)*3)%9===0?'#7d776d':'#a39c8f'):'#f0e6cf':(x,y)=>rnd(x,y)<.06?'#c9aa76':'#e4cfa0';
 const floor_=kind==='tent'||kind==='hut'?(x,y)=>rnd(x>>1,y>>1)<.1?'#a67c4e':rnd(x,y)<.05?'#d3ae7a':'#bd9361':kind==='iron'?(x,y)=>x%16===0||y%16===0?'#a89a80':rnd(x>>4,y>>4)<.35?'#cfc3a8':'#c4b79a':(x,y)=>y%8===0?'#7d5834':(x+(y>>3)*23)%47===0?'#7d5834':rnd(x>>4,y>>3)<.3?'#b0824f':'#a57847';
 P.rect(0,0,w+2*m,h+up+m,'#4a3226').rect(m,4,w,up-4,wall).rect(m,up-2,w,2,'#6b4a2c').rect(m,up,w,h,floor_).rect(m,up,w,4,(x,y)=>(x+y)%2?'#7a5a3a':floor_(x,y));
 for(let y=0;y<h+up+m;y++)for(const x of [0,w+2*m-1])P.dot(x,y,LINE);P.rect(0,0,w+2*m,2,LINE).rect(m-1,3,1,h+up-3,LINE).rect(m+w,3,1,h+up-3,LINE).rect(m,h+up,w,1,LINE).rect(0,h+up+m-1,w+2*m,1,LINE);
 const a=m+half*16;P.rect(a-1,up+h,18,m,'#6b4a2c').rect(a+1,up+h,14,m,'#d8c79a').rect(a+1,up+h-8,14,8,(x,y)=>y%3?'#b5543c':'#e6d3a6');
 return P.done(m+w/2,up+h/2)});
const bed=(col,k)=>keep(['j',col,k%3].join(),()=>{const P=new Pix(18,36);P.rect(1,2,16,32,'#8a6038').rect(2,4,14,28,'#e6dac0').rect(4,5,10,6,'#fbf0d2').rect(2,14,14,18,(x,y)=>y===14||y===15?'#f3e2b3':(y+k)%6===0?shade(col,-.25):col);return P.edge().done(9,34)});
/* The blanket by itself, to lay over whoever sleeps there. */
const blanket=(col,k)=>keep(['q',col,k%3].join(),()=>{const P=new Pix(18,36);P.rect(2,15,14,17,(x,y)=>y<17?'#f3e2b3':(y+k)%6===0?shade(col,-.25):x>5&&x<12&&y<29&&(x===6||x===11)?shade(col,-.15):col).rect(1,32,16,2,'#8a6038');return P.done(9,34)});
const bit=what=>keep('z'+what,()=>{const P=new Pix(36,34),g=31;
 if(what==='chest')P.rect(9,g-14,18,14,(x,y)=>y<g-9?'#a87b4e':y===g-9?'#5a3a22':x%6===3?'#6b4527':'#8a6038').rect(16,g-10,4,4,'#e3b341');
 else if(what==='sack')P.oval(18,g-6,7,7,(x,y)=>x<15?'#dcc793':x>22?'#a98f5a':'#c7ae76').rect(16,g-15,5,3,'#dcc793').rect(16,g-12,5,1,'#7a5230');
 else if(what==='jar')P.oval(18,g-7,7,8,(x)=>x<15?'#d08a5c':x>22?'#8c4a2a':'#b5673c').rect(15,g-17,7,3,'#a55c34').rect(11,g-9,15,2,'#f0d9a8');
 else if(what==='table')P.rect(3,g-15,30,7,(x,y)=>y===g-15?'#c4935c':'#a87b4e').rect(4,g-8,3,9,'#6b4527').rect(29,g-8,3,9,'#6b4527').rect(10,g-19,5,4,'#b5673c').oval(22,g-15,4,1.5,'#e6dac0');
 else if(what==='loom')P.rect(4,g-30,3,31,'#7a5230').rect(29,g-30,3,31,'#7a5230').rect(3,g-30,30,3,'#8f6440').rect(8,g-27,20,24,(x,y)=>y<g-14?(y%4<2?'#b5543c':(x>>1)%3?'#e6d3a6':'#4f82a0'):x%2?'#efe6d4':null);
 else if(what==='sign')P.rect(17,g-26,3,27,'#7a5230').rect(8,g-25,19,8,(x,y)=>(x+y)%7===0?'#a87b4e':'#c4935c').rect(27,g-24,2,6,'#c4935c').rect(29,g-22,1,2,'#c4935c').rect(11,g-22,12,1,'#5a3a22').rect(11,g-20,9,1,'#5a3a22');
 return P.edge().done(18,g+1)});

/* ---- Lettering ---- five dots across and seven high, each letter by its columns. */
const FONT='0000000000|00005F0000|0007000700|147F147F14|242A7F2A12|2313086462|3649552250|0005030000|001C224100|0041221C00|082A1C2A08|08083E0808|0050300000|0808080808|0060600000|2010080402|3E5149453E|00427F4000|4261514946|2141454B31|1814127F10|2745454539|3C4A494930|0171090503|3649494936|064949291E|0036360000|0056360000|0008142241|1414141414|4122140800|0201510906|324979413E|7E1111117E|7F49494936|3E41414122|7F4141221C|7F49494941|7F09090901|3E41415132|7F0808087F|00417F4100|2040413F01|7F08142241|7F40404040|7F0204027F|7F0408107F|3E4141413E|7F09090906|3E4151215E|7F09192946|4649494931|01017F0101|3F4040403F|1F2040201F|7F2018207F|6314081463|0304780403|6151494543|00007F4141|0204081020|41417F0000|0402010204|4040404040|0001020400|2054545478|7F48444438|3844444420|384444487F|3854545418|087E090102|081454543C|7F08040478|00447D4000|2040443D00|007F102844|00417F4000|7C04180478|7C08040478|3844444438|7C14141408|081414187C|7C08040408|4854545420|043F444020|3C4040207C|1C2040201C|3C4030403C|4428102844|0C5050503C|4464544C44'.split('|').map(g=>{const c=g.match(/../g).map(h=>parseInt(h,16));let a=0,b=5;while(a<4&&!c[a])a++;while(b>a+1&&!c[b-1])b--;return c.every(v=>!v)?[0,0,0]:c.slice(a,b)});
/* A line of it with a pale edge, or nothing if it holds a letter there is no pattern for. */
const word=(s,col=LINE,rim='#fbf0d2')=>keep(['a',s,col,rim].join('/'),()=>{const g=[...s.normalize('NFD').replace(/[\u0300-\u036f]/g,'').replace(/[‘’]/g,"'")].map(ch=>FONT[ch.charCodeAt(0)-32]??FONT[31]),w=g.reduce((n,c)=>n+c.length+1,3),P=new Pix(w,12);for(let i=0;i<w;i++)for(let j=0;j<12;j++)if(i%(w-1)||j%11)P.dot(i,j,rim);let x=2;for(const c of g){c.forEach((v,i)=>{for(let j=0;j<8;j++)if(v>>j&1)P.dot(x+i,2+j,col)});x+=c.length+1}return P.done(w>>1,11)});
return {person,dwelling,tree,beast,prop,rock,tuft,stake,fire,field,work,shrine,shadow,word,room,bed,blanket,bit,good,dither,rgb,LINE}})();
