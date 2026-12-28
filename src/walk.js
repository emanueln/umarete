/* THE CAMP ON FOOT, seen from above. `living/ground.rs` says who lives in the camp, in which house, and what each does by day; this lays
   it out, draws it with the pieces of sprites.js and lets one of them be walked about. Nothing here reaches the world: a day goes round and
   round while the month stands still, and what is done with anybody goes through the page like any other deed.
   Everything is reckoned in paces, with the hearth in the middle of the camp at 0, 0, and everybody walks on squares: up, down, left or right, never aslant. The same camp is always laid out the same way. */
const walk=(()=>{
const {rnd,noise,sheet}=atlas.art,{dither,rgb}=sprites;
const {PI,sin,cos,abs,min,max,sqrt,floor,round,ceil,hypot,atan2}=Math,TAU=2*PI,clamp=(x,a,b)=>max(a,min(b,x)),mix=(a,b,k)=>a+(b-a)*k;
const RED='#a92a1d';
const PLAINS=0,FOREST=1,HILLS=2,MOUNTAIN=3,DESERT=4;
/* Which way each side of a parcel faces, as map.js counts them. */
const SIDES=[-60,0,60,120,180,240].map(a=>[cos(a*PI/180),sin(a*PI/180)]);
const WOODS=[.10,.62,.2,.16,.03];
/* Four shades of the ground for each kind of land, from dark to light, and the same for trodden earth, sand and water. */
const GROUND=[['#6f9a48','#7fab50','#8dba59','#a0c868'],['#4f7f45','#5d9049','#6b9f50','#7fb05c'],['#8a9a50','#9aa858','#aab663','#bcc674'],['#8f9180','#9c9d8a','#aaaa96','#bcbba6'],['#d3ad6a','#dfbb78','#e8c988','#f0d79c']].map(g=>g.map(rgb));
const EARTH=['#a67c4e','#b88d5c','#c69d69','#d3ae7a'].map(rgb),SAND=['#d9bd80','#e4cb90','#edd8a2','#f4e4b6'].map(rgb),WATER=['#2f6f9e','#3f86b3','#559cc4','#7fbdd6'].map(rgb);
const DYES=['#b5543c','#d09a3e','#6f8f45','#4f82a0','#a3658f','#c97f42','#7f6ab0','#3f8f7f','#c4a24a','#b84a62'];
const DAY=1920,PLAYER=6.5,SQ=1.5;
/* Sixteen dots of the picture go to a square, and each dot is Z by Z on the screen, so K to a pace. */
const A=16/SQ;

/* How near the eye is, by the wheel or + and -. */
let zoomed=1;
/* L is the ground underfoot: the camp itself, O, or the room somebody has gone into, `within`. */
let S=null,L=null,O=null,within=null,abed=[],self=null,bout=null,cv=null,on=null,folk=new Map,me={x:0,y:3,face:1,step:0,goal:null,path:null,next:null,push:null,dir:[0,1]},clock=8,cam=null,near=null,keys=new Set,hover=null,aim=null,Z=2,K=A*Z,low=null,calm=false,cell=null;

/* ---- Laying it out ---- */

/* Houses stand on a spiral of plots. Each household keeps the plot its number gives it, so nobody moves house when a neighbour dies. */
function lay(s){
 const special=[];if(s.shrine)special.push(['shrine',s.shrine]);for(const x of s.works)special.push(['work',x]);
 const count=s.hearths.length+special.length;let N=8;while(N<count)N*=2;if(N>32&&count<N*.75)N=N*.75;
 const plots=Array.from({length:N},(_,k)=>{const r=6.6+4.1*sqrt(k+.5),a=k*2.399963+.5;return {x:r*cos(a)+(rnd(k,s.cell)-.5)*1.2,y:r*sin(a)*.95+(rnd(k,s.cell+9)-.5)*1.2}});
 const taken=new Array(N).fill(false),R=6.6+4.1*sqrt(N)+4,B=R+40;
 const wet=[],bank=[];for(let i=0;i<6;i++){if(s.sea>>i&1)wet.push(SIDES[i]);if(s.river>>i&1)bank.push(SIDES[i])}
 const shore=R+8,stream=R+27,wob=(x,y)=>noise(x*.07,y*.07,s.cell%97)*3.2;
 /* How far a spot is out to sea, and how far from the middle of the river: below 0 is dry, below 2 is in it. */
 const sea=(x,y)=>{let d=-99;for(const [a,b] of wet)d=max(d,x*a+y*b-shore);return d===-99?d:d+wob(x,y)};
 const river=(x,y)=>{let d=99;for(const [a,b] of bank){const along=-x*b+y*a;if(abs(along)<stream*.75+4)d=min(d,abs(x*a+y*b-stream+noise(along*.05,s.cell%31,5)*4))}return d};
 const dry=(x,y,m=1)=>sea(x,y)<-m&&river(x,y)>2.4+m&&hypot(x,y)<B;
 const things=[],stops=[],places=[],homes=new Map,stop=(x,y,r)=>stops.push([x,y,r]);
 special.forEach(([kind,x],k)=>{taken[k]=true;const p=plots[k];things.push({y:p.y+3,x:p.x,kind,at:p,what:x});stop(p.x,p.y+.6,3.4);if(kind==='shrine'||x[0]===3)places.push({kind:'temple',name:kind==='shrine'?`the ${x.raised?'monument':'half-raised monument'} to ${x.god}`:'the great temple',x:p.x,y:p.y+4.6});else places.push({kind:'work',name:['the baths','the arena','the forum'][x[0]],x:p.x,y:p.y+4.6})});
 const taverns=new Set(s.taverns);
 for(const h of s.hearths){const [id,make,size,done]=h;let k=floor(rnd(id,s.cell)*N);while(taken[k])k=(k+1)%N;taken[k]=true;const p=plots[k],r=make<0?1.7:clamp(1.5+sqrt(max(size,1))*.36,1.9,3),q={id,x:p.x,y:p.y,r,door:[p.x-r*.35,p.y+r*.95+.7],make,done,tavern:taverns.has(id),col:DYES[floor(rnd(id,4)*DYES.length)]};
  homes.set(id,q);things.push({y:p.y+r*.6,x:p.x,kind:'home',home:q});stop(p.x,p.y+r*.05,r*.92)}
 /* What stands about by a door: pots, a heap of wood, a basket, a rack of drying fish or hides. */
 for(const q of homes.values())if(q.done>=1||q.make<0)for(let i=0;i<3;i++){const v=rnd(q.id,i+20);if(v<.3)continue;const side=i===1?-1:1,x=q.x+side*(q.r+1.1+i*.35),y=q.y+q.r*(.55+.28*i);things.push({y,x,kind:'prop',what:floor(v*97)%4,k:q.id+i})}
 things.push({y:.4,x:0,kind:'fire'});stop(0,0,1.1);places.push({kind:'fire',name:'the fire in the middle of the camp',x:0,y:1.6});
 /* Fields and flocks lie outside, away from the water. */
 const fields=[];{const spots=[];for(let ring=0;ring<3;ring++){const d=R+9+ring*11,n=floor(TAU*d/14);for(let k=0;k<n;k++){const a=k/n*TAU+ring*.3,x=d*cos(a),y=d*sin(a)*.95;if(dry(x,y,7))spots.push([x,y])}}
  const used=new Set;for(const [id,,,,,own] of s.hearths){if(!own.length||used.size>=spots.length)continue;let k=floor(rnd(id,71)*spots.length);while(used.has(k))k=(k+1)%spots.length;used.add(k);const [x,y]=spots[k],n=own.reduce((t,f)=>t+f[0],0),sown=own.find(f=>f[1]!=null);fields.push({id,x,y,w:clamp(5+n*.8,6,11),h:7,sown:sown?sown[1]:null,tilt:(rnd(id,72)-.5)*.16})}}
 const inField=(x,y)=>fields.some(f=>abs(x-f.x)<f.w/2+1.2&&abs(y-f.y)<f.h/2+1.2);
 const beasts=[];for(const [id,,,,,,herd] of s.hearths)herd.forEach((n,kind)=>{for(let i=0;i<min(ceil(n/4),5)&&beasts.length<90;i++)beasts.push({id,kind,i})});
 const pens=[];for(let k=0;k<40&&pens.length<6;k++){const a=rnd(s.cell,k+200)*TAU,x=(R+24)*cos(a),y=(R+24)*sin(a);if(dry(x,y,6)&&!inField(x,y))pens.push([x,y])}if(!pens.length)pens.push([0,R*.5]);
 beasts.forEach((b,k)=>{const p=pens[floor(rnd(b.id,81)*pens.length)];b.x=p[0]+(rnd(b.id,b.i+90+b.kind*7)-.5)*17;b.y=p[1]+(rnd(b.id,b.i+130+b.kind*7)-.5)*13;b.k=k});
 /* The wall, with a gate to every side; whoever goes in or out goes through one. */
 const wall=s.wall>=8?{r:R,stone:s.era>=3||s.wall>=120,gates:[0,1,2,3,4,5].map(i=>i*PI/3+.52)}:null,gap=a=>wall.gates.some(g=>abs(atan2(sin(a-g),cos(a-g)))<2.7/R);
 if(wall){const n=ceil(TAU*R/1.7);for(let i=0;i<n;i++){const a=i/n*TAU;if(gap(a))continue;const x=R*cos(a),y=R*sin(a);if(sea(x,y)>-1)continue;things.push({y,x,kind:'stake',i});stop(x,y,.95)}}
 const woods=WOODS[s.terrain]??.1,trees=[];for(let gy=-B;gy<B;gy+=6)for(let gx=-B;gx<B;gx+=6){const i=round(gx/6),j=round(gy/6),x=gx+rnd(i*131+7,j+s.cell)*5,y=gy+rnd(i,j*137+s.cell)*5,d=hypot(x,y);if(d<R+3||!dry(x,y,2)||inField(x,y))continue;const v=rnd(i+s.cell,j*7+3),thick=woods*(d>R+27?1.5:.55);
  if(v<thick){const r=1.7+rnd(i,j+40)*1.1;things.push({y,x,kind:'tree',r,k:i*77+j});stop(x,y-.2,.75);trees.push([x,y])}else if((s.terrain===HILLS||s.terrain===MOUNTAIN)&&v>.86){const r=.8+rnd(j,i)*1.3;things.push({y,x,kind:'rock',r,k:i+j*31});stop(x,y,r*.8)}else if(v>.6&&s.terrain!==DESERT)things.push({y,x,kind:'tuft',k:i*3+j,r:.6})}
 const mine=homes.get(s.people.find(p=>p.id===s.who)?.hearth);
 for(const q of homes.values()){const own=q===mine,row=s.hearths.find(h=>h[0]===q.id)[7];places.push(q.make>=0&&q.done<1?own?{kind:'home',name:'where your house is going up',x:q.door[0],y:q.door[1]}:null:{kind:'door',home:q.id,own,open:row?.open??own,why:row?.why,name:own?q.make<0?'your tent':'your house':`${row?.head?`${row.head}’s`:'this'} ${q.make<0?'tent':'house'}`,x:q.door[0],y:q.door[1]})}
 for(let i=places.length;i--;)if(!places[i])places.splice(i,1);
 for(const q of homes.values())if(q.tavern)places.push({kind:'tavern',name:'the tavern',x:q.door[0],y:q.door[1]});
 const own=fields.find(f=>f.id===mine?.id);if(own)places.push({kind:'field',name:'your field',x:own.x,y:own.y,r:own.w/2});
 /* A signpost by each way out, to the camps it leads to. */
 const outs=[];{const bySide=new Map;for(const way of s.roads||[]){const l=bySide.get(way.side)||[];bySide.set(way.side,l);l.push(way)}for(const [side,l] of bySide)l.forEach((way,i)=>{const [ux,uy]=SIDES[side]??[0,1],a=atan2(uy,ux)+(i-(l.length-1)/2)*min(.3,9/R);for(let d=R+7;d>R-12;d-=1.5){const x=d*cos(a),y=d*sin(a);if(!dry(x,y,1.5)||inField(x,y))continue;outs.push([x,y]);places.push({kind:'road',way,name:s.own===false?'the way home':`the way to ${way.place??`a camp of ${way.people==='outcasts'?'':'the '}${way.people}`}`,x,y:y+1.5});things.push({kind:'bit',what:'sign',x,y});stop(x,y,.6);break}})}
 /* The squares, 1.5 paces to a side. Open are those with nothing standing on them that can be walked to from the fire, so nobody is ever sent where there is no way. */
 const H=ceil(B/SQ)+1,n=2*H+1,free=new Uint8Array(n*n),open=new Uint8Array(n*n),grid={H,n,open,came:new Int32Array(n*n),shut:new Uint32Array(n*n),turn:0,nearest:new Map};
 for(let j=1;j<n-1;j++)for(let i=1;i<n-1;i++)free[j*n+i]=dry((i-H)*SQ,(j-H)*SQ,0)?1:0;
 for(const [x,y,r] of stops){const m=r+.2;for(let j=ceil((y-m)/SQ);j*SQ<=y+m;j++)for(let i=ceil((x-m)/SQ);i*SQ<=x+m;i++)if(abs(i)<=H&&abs(j)<=H&&hypot(i*SQ-x,j*SQ-y)<m)free[(j+H)*n+i+H]=0}
 {const q=[(H+1)*n+H];open[q[0]]=1;while(q.length){const u=q.pop();for(const d of [1,-1,n,-n])if(free[u+d]&&!open[u+d]){open[u+d]=1;q.push(u+d)}}}
 /* Every doorstep and every place to go to is a square that can be stood on. */
 for(const q of homes.values())q.mat=centre(grid,snap(grid,...q.door));for(const p of places)[p.x,p.y]=centre(grid,snap(grid,p.x,p.y));
 return {s,R,B,homes,things,places,fields,beasts,trees,wall,sea,river,dry,grid,paint:paint(s,R,B,{sea,river,homes,outs})}}

/* ---- The squares ---- */

const square=(g,x,y)=>clamp(round(y/SQ)+g.H,0,g.n-1)*g.n+clamp(round(x/SQ)+g.H,0,g.n-1);
const centre=(g,u)=>[(u%g.n-g.H)*SQ,(floor(u/g.n)-g.H)*SQ];
/* The open square nearest to a spot. */
function snap(g,x,y){const u=square(g,x,y);if(g.open[u])return u;const had=g.nearest.get(u);if(had!=null)return had;
 const ui=u%g.n,uj=floor(u/g.n);let best=(g.H+1)*g.n+g.H,least=1/0,last=g.n;
 for(let k=1;k<=last;k++)for(let j=max(0,uj-k);j<=min(g.n-1,uj+k);j++)for(let i=max(0,ui-k);i<=min(g.n-1,ui+k);i+=abs(j-uj)===k||i===ui+k?1:max(1,ui+k-i)){const v=j*g.n+i;if(!g.open[v])continue;const d=hypot(i-ui,j-uj);if(d<least){least=d;best=v;last=min(last,ceil(d))}}
 g.nearest.set(u,best);return best}
/* The shortest way over open squares, last square first. No step is ever aslant, so a square is either on the way or two steps' detour: those
   on the way are tried first and the rest are kept for when they run out. */
function way(g,from,to,upFirst){if(from===to)return [];const {n,open,came,shut}=g,turn=++g.turn,ti=to%n,tj=floor(to/n),left=u=>abs(u%n-ti)+abs(floor(u/n)-tj),steps=upFirst?[1,-1,n,-n]:[n,-n,1,-1];let now=[from,-1],later=[];
 while(now.length||later.length){if(!now.length){now=later;later=[]}const back=now.pop(),u=now.pop();if(shut[u]===turn)continue;shut[u]=turn;came[u]=back;
  if(u===to){const path=[];for(let v=u;v!==from;v=came[v])path.push(v);return path}
  const h=left(u);for(const d of steps){const v=u+d;if(open[v]&&shut[v]!==turn)(left(v)<h?now:later).push(v,u)}}
 return []}
/* Go so many paces along the way; what is left over comes back. Whoever has set out for a square always gets there. */
function go(a,by){while(by>0){if(a.next==null){if(!a.path?.length)break;a.next=a.path.pop()}const [x,y]=centre(L.grid,a.next),dx=x-a.x,dy=y-a.y,side=abs(dx)>1e-6,d=abs(side?dx:dy),s=min(by,d);
  if(d>1e-6){a.dir=side?[dx<0?-1:1,0]:[0,dy<0?-1:1];if(side){a.face=a.dir[0];a.x+=a.face*s}else a.y+=a.dir[1]*s;a.step+=s;by-=s}
  if(abs(x-a.x)+abs(y-a.y)<1e-6){a.x=x;a.y=y;a.next=null}}return by}
const settle=a=>{[a.x,a.y]=centre(L.grid,snap(L.grid,a.x,a.y));a.path=a.next=a.goal=null};

/* The ground, inked a piece at a time as it comes into view. */
const PIECE=128;
function paint(s,R,B,{sea,river,homes,outs}){
 /* paths worn from door to door and so in to the fire: each joins whichever neighbour's makes the shorter walk */
 const q=3,n=ceil(2*B*q),C=sheet(n,n),c=C.getContext('2d',{willReadFrequently:true}),ways=[{x:0,y:0,far:0}];c.setTransform(q,0,0,q,B*q,B*q);c.strokeStyle='#000';c.lineCap='round';c.lineWidth=1.5;
 for(const h of [...homes.values(),...outs.map((door,i)=>({door,id:900+i}))].sort((a,b)=>hypot(...a.door)-hypot(...b.door))){const [x,y]=h.door;let to=ways[0],least=1/0;for(const w of ways){const s=hypot(w.x-x,w.y-y)*1.25+w.far;if(s<least){least=s;to=w}}ways.push({x,y,far:least*.8});const bend=(rnd(h.id,30)-.5)*.5,dx=to.x-x,dy=to.y-y;c.beginPath();c.moveTo(x,y);c.quadraticCurveTo(x+dx/2-dy*bend,y+dy/2+dx*bend,to.x,to.y);c.stroke();c.beginPath();c.ellipse(x,y,1.7,1,0,0,TAU);c.fill()}
 const worn=c.getImageData(0,0,n,n).data,base=GROUND[s.terrain]??GROUND[0],pieces=new Map;
 return (i,j)=>{const key=i+'/'+j;let P=pieces.get(key);if(P)return P;if(pieces.size>160)pieces.delete(pieces.keys().next().value);P=sheet(PIECE,PIECE);pieces.set(key,P);const d=P.getContext('2d'),im=d.createImageData(PIECE,PIECE),D=im.data;
  for(let b=0;b<PIECE;b++)for(let a=0;a<PIECE;a++){const gx=i*PIECE+a,gy=j*PIECE+b,x=gx/A,y=gy/A,t=dither(gx,gy)-.5,broad=noise(x*.13,y*.13,3),fine=noise(x*.9,y*.9,8),w=sea(x,y),v=river(x,y);let set=base,l=1.5+broad*1.3+fine*.8+t*.7;
   if(w>0||v<2.2){set=WATER;l=w>0?(w<.35?3.4:2.7-w/5+fine*.6+t):(v>1.9?3.4:1.9+fine+t*.8);if(l<3&&rnd(gx>>3,gy)<.02)l+=1}
   else if(w>-5+fine*1.5||v<3.2+fine*.5){set=SAND;l=1.7+fine*1.3+t*.6}
   else{const mi=floor((x+B)*q),mj=floor((y+B)*q),way=mi>=0&&mj>=0&&mi<n&&mj<n?worn[(mj*n+mi)*4+3]/255:0,tread=max(way*.95,1.35-hypot(x,y*1.15)/8.5)+fine*.3+broad*.15;
    if(tread>.5){set=EARTH;l=1.6+fine*1.2+t*.7;if(tread<.62)l=.4;if(rnd(gx>>1,gy>>1)<.012)l=3}
    else{/* blades of grass, a dark dot under a light one */const u=rnd(gx>>1,(gy>>2)+77);if(s.terrain!==DESERT&&u<.035)l=gy&2?.2:3.2}}
   const k=set[clamp(floor(l),0,3)],o=(b*PIECE+a)*4;D[o]=k[0];D[o+1]=k[1];D[o+2]=k[2];D[o+3]=255}
  d.putImageData(im,0,0);return P}}

/* ---- The people ---- */

/* Where the hour finds someone: a spot, how far about it they wander, and whether they are indoors. */
function spot(a){
 const p=a.p,h=(clock+a.early+24)%24,home=O.homes.get(p.hearth),door=home?.mat??[0,3],some=(l,seed)=>l.length?l[floor(rnd(p.id,seed)*l.length)]:null;
 if(h<6||h>=21.5)return [door[0],door[1],.1,true];
 if(p.day==='bed')return [door[0],door[1],.1,true];
 if(h<7.2)return [...door,1.8];
 if(h>=17.5){const inn=p.age>=16&&rnd(p.id,61)<.3&&[...O.homes.values()].find(x=>x.tavern);if(inn)return [inn.door[0],inn.door[1]+1,2.6];if(rnd(p.id,62)<.3)return [door[0],door[1],.1,true];return [0,0,6.5]}
 switch(p.day){
  case 'play':return [...door,p.age<5?2.5:9];
  case 'tavern':case 'craft':case 'write':return [...door,1.4];
  case 'forge':return [door[0]+1.4,door[1],.7];
  case 'temple':{const t=O.places.find(x=>x.kind==='temple');return t?[t.x,t.y,2]:[0,0,4]}
  case 'guard':{const g=O.wall&&some(O.wall.gates,63);return g!=null&&g!==false?[(O.R-2)*cos(g),(O.R-2)*sin(g),1.6]:[0,0,9]}
  case 'herd':{const b=O.beasts.find(x=>x.id===p.hearth)??some(O.beasts,64);return b?[b.x,b.y,4]:[...door,5]}
  case 'field':{const f=O.fields.find(x=>x.id===p.hearth)??some(O.fields,65);return f?[f.x,f.y,min(f.w,f.h)*.42]:[...door,4]}
  default:{const t=some(O.trees,66);return t?[t[0]+1.5,t[1]+1,3.5]:[...door,7]}}}

/* A square of their own to stand on, as near the spot as there is room. */
function stand(g,x,y,r,held){let to=snap(g,x,y);if(r>=1)for(let i=0;i<16;i++){const t=Math.random()*TAU,k=(r+i*.4)*sqrt(Math.random());to=snap(g,x+k*cos(t),y+k*sin(t));if(!held.has(to))break}held.add(to);return to}
/* How long someone keeps to one place before they shift: a minute or two, less for children at play. */
const linger=p=>p.day==='play'?25+Math.random()*50:50+Math.random()*110;

function gather(s,fresh){const had=folk,g=L.grid,held=new Set([square(g,me.x,me.y)]);folk=new Map;
 for(const p of s.people){if(p.id===s.who||p.age<2)continue;const old=!fresh&&had.get(p.id);if(old){old.p=p;settle(old);held.add(square(g,old.x,old.y));folk.set(p.id,old)}}
 for(const p of s.people){if(p.id===s.who||p.age<2||folk.has(p.id))continue;const a={p,early:(rnd(p.id,5)-.5)*4,face:rnd(p.id,6)<.5?-1:1,dir:[0,1],step:0,wait:Math.random()*linger(p)},[x,y,r]=spot(a);a.at=snap(g,x,y);[a.x,a.y]=centre(g,stand(g,x,y,r,held));settle(a);folk.set(p.id,a)}}

/* Everyone goes about the day, and for the most part stays where the day has put them. Whoever is being walked up to, or stands within reach,
   waits. No more than one in twelve are on their way at once: the rest stay where they are until somebody arrives. The dead of night goes by
   sixteen times as fast. */
function live(dt){clock=(clock+dt*24/DAY*(clock>=23.5||clock<4?16:1))%24;if(within!=null)return rest();const talking=on?.talking?.(),g=L.grid;let held=null,room=max(2,ceil(folk.size/12));for(const a of folk.values())if(a.moving)room--;
 for(const a of folk.values()){const [x,y,r,inside]=spot(a),at=snap(g,x,y),id=a.p.id,pace=(a.p.age<10?2.7:a.p.age>60?1.6:2.3)*(a.path?.length>16?1.5:1);
  a.in=!!inside&&a.next==null&&square(g,a.x,a.y)===at;if(a.in){a.goal=a.path=null;a.moving=false;continue}
  if(bout?.foe===id){a.goal=a.path=a.next=null;a.moving=false;continue}
  if(talking===id||me.goal?.who===id||!a.moving&&!inside&&hypot(a.x-me.x,a.y-me.y)<2.4){a.goal=a.path=null;a.moving=a.next!=null;go(a,pace*dt);if(!a.moving){a.dir=[0,1];a.face=me.x<a.x?-1:me.x>a.x?1:a.face}continue}
  if(a.at!==at)a.goal=a.path=null;
  if(a.goal==null&&a.next==null){if((a.wait-=dt)>0&&a.at===at||room<=0){a.moving=false;continue}
   room--;if(!held){held=new Set([square(g,me.x,me.y)]);for(const b of folk.values())if(!b.in)held.add(b.goal??square(g,b.x,b.y))}
   const to=stand(g,x,y,r,held);a.at=at;a.goal=to;a.path=way(g,square(g,a.x,a.y),to,Math.random()<.5)}
  a.moving=true;if(go(a,pace*dt)>0||a.next==null&&!a.path?.length){a.goal=a.path=null;a.moving=false;a.dir=[0,1];a.wait=linger(a.p)}}}

/* ---- Under a roof ---- */

/* The room of a household: beds along the wall, the hearth in the middle, what it has put by on the left, and its goods hung on the wall. */
function chamber(id){const h=O.homes.get(id),row=S.hearths.find(x=>x[0]===id),has=row[7]??{},all=S.people.filter(p=>p.hearth===id),beds=clamp(ceil(all.length/2),1,5),half=clamp(max(round(h.r*1.5),beds+1),3,6),q=3,H=9,n=2*H+1,open=new Uint8Array(n*n);
 const make=h.make<0?'tent':h.make===0?'hut':S.era>=4&&h.make===2?'iron':S.era===2?'brick':'house',things=[],places=[],own=S.people.find(p=>p.id===S.who)?.hearth===id,at=(i,j)=>[i*SQ,j*SQ],shut=(i,j)=>open[(j+H)*n+i+H]=0,put=(what,i,j,more)=>{const [x,y]=at(i,j);things.push({kind:'bit',what,x,y:y+.6,...more});shut(i,j)};
 for(let j=-q;j<=q;j++)for(let i=-half;i<=half;i++)open[(j+H)*n+i+H]=1;
 const berths=[];let loom=0;for(let k=0;k<beds;k++){const i=-half+2*k,[x,y]=at(i,1-q);things.push({kind:'bed',x,y:y+.6,k});shut(i,-q);shut(i,1-q);berths.push([x,y+.6])}
 put('fire',0,0);things.at(-1).kind='fire';things.at(-1).y=.3;
 const jars=clamp(ceil((has.food??4)/3),has.food===0?0:1,4);for(let k=0;k<jars;k++)put(k%2?'sack':'jar',-half+(k>>1),k%2?1:2);
 put('chest',half,-1);put('table',half-1,2);shut(half,2);shut(half-2,2);if((has.goods||[]).some(g=>/wool|garment/.test(g[0]))&&2*beds<2*half-1){put('loom',half-1,-q);loom=2}
 places.push({kind:'out',name:'the door',x:0,y:q*SQ,r:-1},{kind:'stores',name:own?'what you have put by':'what they have put by',home:id,x:half*SQ,y:-SQ+1,r:-.4});if(own)places.push({kind:'home',name:'your hearth',x:0,y:.6,r:-.3},{kind:'bed',name:'your bed',x:berths[0][0],y:berths[0][1]+1,r:-.4});
 return {s:S,R:q*SQ,B:8,homes:new Map,things,places,fields:[],beasts:[],wall:null,berths,half,q,make,loom,goods:(has.goods||[]).slice(0,half-(loom?1:0)),col:h.col,back:sprites.room(make,half,q,h.col),grid:{H,n,open,came:new Int32Array(n*n),shut:new Uint32Array(n*n),turn:0,nearest:new Map}}}
/* Those of the household who are in: asleep or sick in bed, or by the fire. */
function rest(){let k=0,f=0;abed=S.people.filter(p=>p.hearth===within&&p.id!==S.who&&p.age>=2).map(p=>{const a=folk.get(p.id)??{p,early:0},h=(clock+(a.early||0)+24)%24;if(!spot({p,early:a.early||0})[3])return null;const lies=p.day==='bed'||h<6||h>=21.5;if(lies&&k<2*L.berths.length){const [x,y]=L.berths[k>>1],side=k++%2;return {p,x:x+(side?.24:-.24),y,lies:true,dir:[0,1],face:1,step:0}}
  const spots=[[-1,1],[1,1],[-1,-1],[1,-1],[-2,0],[2,0],[0,-1],[-2,1],[2,1],[2,-1]],[i,j]=spots[f++%spots.length];return {p,x:i*SQ,y:j*SQ,dir:[0,1],face:i<0?1:-1,step:0}}).filter(Boolean)}
const about=()=>within!=null?abed:folk.values();
function enter(id){if(!O?.homes.has(id)||within!=null)return;within=id;L=chamber(id);rest();[me.x,me.y]=[0,L.q*SQ];me.dir=[0,-1];cam=null;aim=hover=null;settle(me);keys.clear()}
function outside(){if(within==null)return;const h=O.homes.get(within);within=null;abed=[];L=O;[me.x,me.y]=h?.mat??[0,3];me.dir=[0,1];cam=null;aim=hover=null;settle(me);keys.clear()}

/* ---- The one who is played ---- */

const PRESSED={ArrowLeft:[-1,0],a:[-1,0],ArrowRight:[1,0],d:[1,0],ArrowUp:[0,-1],w:[0,-1],ArrowDown:[0,1],s:[0,1]};
/* A tap is one square; a key held goes on, and of two held the later one leads. A step once begun is finished before anything else is heeded. */
function steer(dt){const g=L.grid;let by=PLAYER*dt;me.moving=false;if(bout)return void(me.goal=me.path=me.next=me.push=null);
 for(let i=0;i<4&&by>0;i++){if(me.next==null){const dir=me.push||PRESSED[[...keys].pop()],at=square(g,me.x,me.y);me.push=null;
   if(dir){me.goal=me.path=null;me.dir=dir;if(dir[0])me.face=dir[0];const v=at+dir[0]+dir[1]*g.n;if(within!=null&&dir[1]>0&&at===square(g,0,L.q*SQ))return outside();if(!g.open[v])return;me.next=v}
   else if(me.goal){const o=me.goal,a=o.who!=null&&(within!=null?abed.find(b=>b.p.id===o.who):folk.get(o.who));if(o.who!=null){if(!a||a.in)return void(me.goal=me.path=null);
      if(abs(a.x-me.x)+abs(a.y-me.y)<SQ*1.4){const dx=a.x-me.x,dy=a.y-me.y;me.goal=me.path=null;if(abs(dx)+abs(dy)>.1)me.dir=abs(dx)>abs(dy)?[Math.sign(dx),0]:[0,Math.sign(dy)];if(me.dir[0])me.face=me.dir[0];return on.reach({who:a.p.id,name:a.p.name})}
      const to=snap(g,a.x,a.y);if(to!==o.to||!me.path?.length){o.to=to;me.path=way(g,at,to)}}
     else if(o.to==null){o.to=snap(g,o.x,o.y);me.path=way(g,at,o.to)}
     if(!me.path.length){me.goal=null;if(o.place)on.reach(told(o.place));return}}
   else return}
  me.moving=true;const rest=me.path;me.path=me.next==null?[rest.pop()]:null;by=go(me,by);me.path=rest}}

/* Whom or what is within reach, the eight squares about: people before places, and whoever is faced before whoever is not. */
const told=p=>({place:p.kind,name:p.name,home:p.home,own:p.own,open:p.open,why:p.why,way:p.way});
function reachable(){let best=null,d=2.4;if(bout)return null;for(const a of about()){if(a.in)continue;const x=a.x-me.x,y=a.y-me.y,far=hypot(x,y),k=far-(far>.1?.5*(x*me.dir[0]+y*me.dir[1])/far:0);if(far<2.4&&k<d){d=k;best={who:a.p.id,name:a.p.name}}}
 if(!best){let least=1/0;for(const p of L.places){const k=hypot(p.x-me.x,p.y-me.y)-(p.r??0);if(k<2.2&&k<least){least=k;best=told(p)}}}
 return best}

/* ---- Drawing ---- */

/* Light round a fire, falling off in steps. */
const glows=new Map;function glow(r){let G=glows.get(r);if(G)return G;G=sheet(2*r,2*r);glows.set(r,G);const c=G.getContext('2d'),im=c.createImageData(2*r,2*r);for(let y=0;y<2*r;y++)for(let x=0;x<2*r;x++){const k=1-hypot(x-r+.5,y-r+.5)/r;if(k>0)im.data.set([255,170,84,floor(k*5+dither(x,y))*26],(y*2*r+x)*4)}c.putImageData(im,0,0);return G}
/* A fight, a round at a time: whoever struck lunges, whoever was hit flinches and pales, and what came of it stands over them for a moment. */
const CAME={hit:['Hit!','#c9303a'],miss:['Missed','#5a5048'],blocked:['Blocked','#2f6f9e'],down:['Down!','#c9303a'],yielded:['Yields','#5a5048']};
function clash(c,{a,p,mine},{X,Y,put,shade,now}){const b=bout,side=mine?'me':'them',t=calm?1:clamp((performance.now()-b.since)/900,0,1),mv=b.last?.find(l=>l[0]===side),other=b.last?.find(l=>l[0]!==side),dir=mine?b.side:-b.side,late=mine?0:.45,q=clamp((t-late)/.4,0,1),struck=clamp((t-(mine?.45:0)-.18)/.4,0,1);
 const lunge=mv&&/strike|heavy/.test(mv[1])?round(sin(PI*q)*(mv[1]==='heavy'?9:6)):0,hurt=other&&/hit|down/.test(other[2])&&struck>0&&struck<1,mid=X(a.x)-dir*4,x=mid+dir*lunge+(hurt?(floor(struck*8)&1?2:-2):0),y=Y(a.y),down=b.done&&(b.done==='won')!==!!mine&&t>.6,C=sprites.person({...p,babies:null},'side',mv&&q>0&&q<1?1:0,mine,down?null:'club');shade(x,y,8,2);
 if(down){c.save();c.translate(x,y-5);c.rotate(-dir*PI/2);c.drawImage(C,-C.ax,-C.ay+14);c.restore()}else put(C,x,y+1,dir<0);
 if(hurt){c.globalAlpha=.55;c.fillStyle='#fff6e0';for(let i=0;i<5;i++)c.fillRect(x-7+floor(rnd(i,b.round)*14),y-26+floor(rnd(i+9,b.round)*18),3,3);c.globalAlpha=1}
 const [hp,full,wind,most]=b[side],bar=(k,top,col)=>{c.fillStyle=sprites.LINE;c.fillRect(mid-13,top,26,4);c.fillStyle='#5a4a40';c.fillRect(mid-12,top+1,24,2);c.fillStyle=col;c.fillRect(mid-12,top+1,round(24*clamp(k,0,1)),2)};bar(hp/max(1,full),y-45,hp/full>.35?'#6fbf4a':'#e0453a');bar(wind/max(1,most),y-40,'#e8c14a');
 if(mv&&t>late+.15&&t<1){const [say,col]=CAME[mv[2]]??[mv[2],'#5a5048'];put(sprites.word(say,col),mid-dir*8,y-50-round(q*6))}}
/* The foe stands on the next square, whichever side is free. */
function square_up(s){const was=bout;bout=s.bout??null;if(!bout)return;const g=L.grid,free=d=>g.open[square(g,me.x+d*SQ,me.y)],a=[...about()].find(a=>a.p.id===bout.foe),p=a?.p??was?.a.p??S.people.find(p=>p.id===bout.foe);if(!p){bout=null;return}
 bout.side=was?.foe===bout.foe?was.side:free(1)?1:free(-1)?-1:1;bout.since=was&&was.foe===bout.foe&&was.round===bout.round&&was.done===bout.done?was.since:performance.now();if(!was)settle(me);bout.a={p,x:me.x+bout.side*SQ,y:me.y,dir:[-bout.side,0],face:-bout.side,step:0};me.face=bout.side;me.dir=[bout.side,0];if(a&&within==null){a.x=bout.a.x;a.y=bout.a.y;a.goal=a.path=a.next=null;a.wait=30;a.at=square(g,...centre(g,snap(g,...spot(a).slice(0,2))))}}
const HEART=['.RR.RR.','RRRRRRR','RRRRRRR','.RRRRR.','..RRR..','...R...'],ARROW=['RRRRRRRRR','.RRRRRRR.','..RRRRR..','...RRR...','....R....'];

function draw(){const c0=cv.getContext('2d'),dpr=cv.width/max(1,cv.clientWidth);
 Z=max(1,round(clamp(min(cv.width,cv.height)/(26*A),2,8)*zoomed));K=A*Z;
 const W=ceil(cv.width/Z),H=ceil(cv.height/Z);if(!low||low.width!==W||low.height!==H)low=sheet(W,H);const c=low.getContext('2d');
 const halfW=W/2/A,halfH=H/2/A,edge=L.B-1,down=on.talking()!=null?halfH*.55:0,to=[halfW<edge?clamp(me.x,halfW-edge,edge-halfW):0,halfH<edge?clamp(me.y-.8,halfH-edge,edge-halfH)+down:down];cam=cam&&!calm&&hypot(cam[0]-to[0],cam[1]-to[1])<20?[mix(cam[0],to[0],.14),mix(cam[1],to[1],.14)]:to;
 const left=round(cam[0]*A-W/2),up=round(cam[1]*A-H/2),X=x=>round(x*A)-left,Y=y=>round(y*A)-up,seen=(x,y,m=5)=>abs(x-cam[0])<halfW+m&&abs(y-cam[1])<halfH+m;
 const put=(C,x,y,flip)=>{if(flip){c.save();c.translate(x,y);c.scale(-1,1);c.drawImage(C,-C.ax,-C.ay);c.restore()}else c.drawImage(C,x-C.ax,y-C.ay)},rows=(R,x,y,col)=>{for(const [d,k] of [[1,'#fbf0d2'],[0,col]]){c.fillStyle=k;R.forEach((r,j)=>[...r].forEach((ch,i)=>{if(ch!=='.')c.fillRect(x+i-d,y+j-d,1+2*d,1+2*d)}))}};
 c.setTransform(1,0,0,1,0,0);c.globalAlpha=1;c.imageSmoothingEnabled=false;
 if(L.back){c.fillStyle='#1b1418';c.fillRect(0,0,W,H);put(L.back,X(0),Y(0));L.goods.forEach(([name],k)=>put(sprites.good(name),X((L.half-k-(L.loom?2.6:0))*SQ),Y(-L.q*SQ)-14))}
 else for(let j=floor(up/PIECE);j*PIECE<up+H;j++)for(let i=floor(left/PIECE);i*PIECE<left+W;i++)c.drawImage(L.paint(i,j),i*PIECE-left,j*PIECE-up);
 for(const f of L.fields)if(seen(f.x,f.y,9))put(sprites.field(round(f.w*A),round(f.h*A),f.sown==null?null:round(clamp(f.sown/5,0,1)*4)/4,f.id),X(f.x),Y(f.y));
 /* The squares that can be walked on, the one pointed at and the one made for. */
 const G=L.grid,box=(u,col,frame)=>{const [x,y]=centre(G,u),a=X(x)-8,b=Y(y)-8;c.fillStyle=col;if(!frame)return c.fillRect(a,b,16,16);c.fillRect(a,b,16,1);c.fillRect(a,b+15,16,1);c.fillRect(a,b+1,1,14);c.fillRect(a+15,b+1,1,14)},[i0,i1,j0,j1]=[cam[0]-halfW,cam[0]+halfW,cam[1]-halfH,cam[1]+halfH].map(v=>clamp(round(v/SQ)+G.H,0,G.n-1));
 c.fillStyle='rgba(50,36,24,.11)';for(let j=j0;j<=j1;j++)for(let i=i0;i<=i1;i++)if(G.open[j*G.n+i]){const [x,y]=centre(G,j*G.n+i),a=X(x)-8,b=Y(y)-8;c.fillRect(a,b,16,1);c.fillRect(a,b+1,1,15)}
 if(aim!=null&&G.open[aim])box(aim,'rgba(255,248,226,.28)');box(square(G,me.x,me.y),'rgba(201,48,58,.2)');if(me.goal&&me.goal.who==null&&me.goal.to!=null)box(me.goal.to,'#fbf0d2',true);
 const all=[];for(const t of L.things)if(seen(t.x,t.y,6))all.push(t);for(const b of L.beasts)if(seen(b.x,b.y))all.push({y:b.y,x:b.x,kind:'beast',b});
 for(const a of about())if(!a.in&&a.p.id!==bout?.foe&&seen(a.x,a.y,3))all.push({y:a.lies?a.y+.01:a.y,kind:a.lies?'lies':'who',a,p:a.p});all.push({y:me.y,kind:bout?'bout':'who',a:me,p:self,mine:true});if(bout)all.push({y:me.y+.01,kind:'bout',a:bout.a,p:bout.a.p});all.sort((a,b)=>a.y-b.y);
 let mark=null;const tops=[],now=calm?0:performance.now(),shade=(x,y,w,h)=>put(sprites.shadow(w,h),x,y);
 for(const t of all){const x=t.x!=null?X(t.x):0,y=Y(t.y);switch(t.kind){
  case 'who':{const {a,p,mine}=t,ax=X(a.x),way=a.dir?.[0]?'side':a.dir?.[1]<0?'back':'front',at=a.moving&&!calm?[1,0,2,0][floor(a.step*1.7)&3]:0,tool=!mine&&!a.moving&&clock>7&&clock<18&&['field','guard','herd','forge'].includes(p.day)?p.day:null,C=sprites.person(p,way,at,mine,tool);shade(ax,y,p.age<13?5:7,2);put(C,ax,y+1,(a.face||1)<0);const top=y-C.top-2;
   if(mine)mark=()=>rows(ARROW,ax-4,top-7+(floor(now/400)&1),'#c9303a');else{if(p.mark==='kin')rows(HEART,ax-3,top-7,'#2f9a6c');else if(p.mark==='asks'||p.mark==='foe')put(sprites.word(p.mark==='asks'?'?':'!','#c9303a'),ax,top);tops.push([a,top-(p.mark&&p.mark!=='you'?10:0)])}break}
  case 'lies':{const {a,p}=t,ax=X(a.x),C=sprites.person({...p,babies:null},'front',0,false,null);c.save();c.beginPath();c.rect(ax-9,y-40,18,24);c.clip();put(C,ax,y-31+C.top);c.restore();put(sprites.blanket(L.col,0),X(L.berths.find(b=>abs(b[0]-a.x)<.5)[0]),y);tops.push([a,y-34]);break}
  case 'bout':clash(c,t,{X,Y,put,shade,now});break;
  case 'bed':put(sprites.bed(L.col,t.k),x,y);break;
  case 'bit':shade(x,y,t.what==='table'?15:8,2);put(sprites.bit(t.what),x,y+1);break;
  case 'home':{const h=t.home;shade(X(h.x)+3,Y(h.y+h.r*.85),round(h.r*A*1.08),4);put(sprites.dwelling(h,S.era),X(h.x),Y(h.y+h.r*.85));break}
  case 'tree':shade(x+1,y,round(t.r*6),3);put(sprites.tree(t.r,t.k,S.terrain),x,y+1);break;
  case 'tuft':put(sprites.tuft(t.k,S.terrain),x,y);break;
  case 'rock':put(sprites.rock(t.r,t.k),x,y+4);break;
  case 'prop':put(sprites.prop(t.what,t.k),x,y+1);break;
  case 'stake':put(sprites.stake(!!L.wall.stone,t.i),x,y+3);break;
  case 'beast':{const b=t.b;shade(x,y,b.kind?9:6,2);put(sprites.beast(b.kind>0,b.k,rnd(b.k,3)<.5),x+(calm?0:round(sin(now/2600+b.k*1.7)*2)),y+1);break}
  case 'fire':put(sprites.fire(calm?0:floor(now/140)%4),x,y);break;
  case 'work':put(sprites.work(...t.what),x,Y(t.at.y)+30);break;
  case 'shrine':put(sprites.shrine(!!t.what.raised),x,Y(t.at.y)+30);break}}
 /* The hour of the day, and fires against the dark. */
 const dark=clock<5||clock>=21.5?1:clock<7?(7-clock)/2:clock>18.5?(clock-18.5)/3:0;if(dark>0){const k=round(dark*6)/6;c.globalCompositeOperation='multiply';const m=L.back?.6:1;c.fillStyle=`rgb(${[255-165*k*m,255-150*k*m,255-85*k*m].map(round)})`;c.fillRect(0,0,W,H);c.globalCompositeOperation='lighter';const lit=(x,y,r,q)=>{c.globalAlpha=q*k;c.drawImage(glow(r),x-r,y-r)};lit(X(0),Y(0)-4,120,.8);for(const h of L.homes.values())if(h.done>=1&&seen(h.x,h.y))lit(X(h.door[0]),Y(h.door[1]-.8),28,h.tavern?.9:.55);c.globalAlpha=1;c.globalCompositeOperation='source-over'}
 /* Names of those close by, of whoever is pointed at, and of what can be reached. */
 const boxes=[];if(!bout)for(const [a,top] of tops.sort((a,b)=>(b[0].p.id===near?.who)-(a[0].p.id===near?.who)||hypot(a[0].x-me.x,a[0].y-me.y)-hypot(b[0].x-me.x,b[0].y-me.y))){const chosen=a.p.id===near?.who||a.p.id===hover;if(!chosen&&(boxes.length>=6||hypot(a.x-me.x,a.y-me.y)>7))continue;const C=sprites.word(a.p.name,chosen?'#a92a1d':undefined),half=C.width/2+1,x=round(half*2<W?clamp(X(a.x),half,W-half):W/2);if(!chosen&&boxes.some(b=>abs(b[0]-x)<(b[2]+C.width)/2+2&&abs(b[1]-top)<12))continue;boxes.push([x,top,C.width]);put(C,x,top)}
 if(near?.place){const p=L.places.find(p=>p.kind===near.place&&p.name===near.name&&p.home===near.home);if(p&&p.kind!=='fire')put(sprites.word(p.name[0].toUpperCase()+p.name.slice(1),'#a92a1d'),X(p.x),Y(p.y)+20)}
 /* Whoever stands in front, it can be seen where you are. */
 mark?.();
 c0.setTransform(1,0,0,1,0,0);c0.imageSmoothingEnabled=false;c0.drawImage(low,0,0,W*Z,H*Z)}

/* ---- What the page asks of it ---- */

const hour=()=>clock<5||clock>=22?'Night':clock<7?'Dawn':clock<11.5?'Morning':clock<13.5?'Midday':clock<17.5?'Afternoon':clock<20?'Evening':'Dusk';
/* The camp as the world has it now. Whoever walks stays where they are, unless they have moved to another. */
function show(s){const from=S?.cell,fresh=!S||s.cell!==cell||s.who!==S.who,room=fresh?null:within,at=[me.x,me.y];cell=s.cell;if(s.who!==self?.id)self=null;self=s.people.find(p=>p.id===s.who)??s.self??self??{id:s.who,age:25,woman:false,name:'',day:'',mark:'you'};S=s;
 for(const p of [...s.people,self])p.babies=null;for(const b of s.people)if(b.on!=null){const p=b.on===s.who?self:s.people.find(p=>p.id===b.on);if(p)(p.babies??=[]).push(b)}
 within=null;L=O=lay(s);
 if(room!=null)[me.x,me.y]=O.homes.get(room)?.mat??[0,3];
 if(fresh){const h=O.homes.get(self.hearth),road=O.places.find(p=>p.kind==='road'&&(p.way.cell===from||s.own===false));[me.x,me.y]=from!=null&&road?[road.x,road.y]:h?.mat??[0,3];cam=null;if(from==null)clock=7;me.dir=[0,1]}
 gather(s,fresh);aim=null;settle(me);if(room!=null&&O.homes.has(room)){const c=cam;enter(room);[me.x,me.y]=at;cam=c;settle(me)}square_up(s)}
/* Let so many seconds go by and draw what is there. */
function step(dt){if(!S||!atlas.fit(cv,2))return;live(dt);steer(dt);const n=on.talking()!=null?near:reachable();if(n?.who!==near?.who||n?.place!==near?.place||n?.name!==near?.name||n?.home!==near?.home){near=n;on.near(n)}draw()}
const point=e=>{const r=cv.getBoundingClientRect(),k=cv.width/r.width;return [((e.clientX-r.left)*k-cv.width/2)/K+cam[0],((e.clientY-r.top)*k-cv.height/2)/K+cam[1]]};
const under=(x,y)=>{let best=null,d=1.5;for(const a of about()){if(a.in)continue;const k=hypot(a.x-x,a.y-.75-y);if(k<d){d=k;best=a}}return best};
/* `calls`: near(what) as something comes into reach, reach(what) when it is walked up to, talking() with whom, leave(). */
function hold(canvas,calls,quiet){cv=canvas;on=calls;calm=quiet;
 cv.addEventListener('pointerdown',e=>{if(!S||!cam||e.button)return;const [x,y]=point(e),a=under(x,y),h=!a&&within==null&&[...L.homes.values()].find(h=>abs(h.x-x)<h.r&&y<h.y+h.r*.9&&y>h.y-h.r*1.1),p=!a&&(h?L.places.find(p=>p.home===h.id||p.x===h.door[0]&&p.y===h.door[1]):L.places.find(p=>hypot(p.x-x,p.y-1-y)<(within!=null?1.2:2)));me.goal=a?{who:a.p.id,x:a.x,y:a.y}:p?{place:p,x:p.x,y:p.y+(p.kind==='fire'?.4:.2)}:{x,y}});
 cv.addEventListener('pointermove',e=>{if(!S||!cam||e.pointerType==='touch')return;const [x,y]=point(e),a=under(x,y);hover=a?.p.id??null;aim=square(L.grid,x,y);cv.style.cursor=a?'pointer':''});
 cv.addEventListener('wheel',e=>{e.preventDefault();zoomed=clamp(zoomed*Math.exp(-clamp(e.deltaY*(e.deltaMode===1?30:1),-160,160)*.0018),.55,2.2)},{passive:false});
 cv.addEventListener('pointerleave',()=>hover=aim=null);
 const name=e=>e.key.length===1?e.key.toLowerCase():e.key;
 cv.addEventListener('keydown',e=>{if(e.ctrlKey||e.metaKey||e.altKey||e.key==='Tab')return;const k=name(e);if(PRESSED[k]){if(!e.repeat)me.push=PRESSED[k];keys.add(k)}else if((k==='e'||k==='Enter'||k===' ')){if(near&&!e.repeat)on.reach(near)}else if(k==='Escape')within!=null&&on.talking()==null?outside():on.leave();else if('+=-0'.includes(k))zoomed=k==='0'?1:clamp(zoomed*(k==='-'?.85:1.18),.55,2.2);else return;e.preventDefault();e.stopPropagation()});
 cv.addEventListener('keyup',e=>keys.delete(name(e)));cv.addEventListener('blur',()=>keys.clear())}
const close=()=>{S=L=O=within=bout=self=null;abed=[];near=hover=aim=me.push=null;keys.clear();folk.clear()};
/* Say where everything is, for a test. */
const seen=()=>({me:{...me},near,clock,cam,K,R:L?.R,scene:S,within,fight:bout,folk:[...about()].map(a=>({id:a.p.id,x:a.x,y:a.y,in:!!a.in,moving:!!a.moving})),places:L?.places});
return {hold,show,step,close,enter,outside,hour,seen,set:h=>clock=h,put:(x,y)=>{me.x=x;me.y=y;settle(me)},open:(x,y)=>!!L.grid.open[square(L.grid,x,y)]}})();
