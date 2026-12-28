/* THE CAMP ON FOOT, seen from above. `living/ground.rs` says who lives in the camp, in which house, and what each does by day; this lays
   it out, draws it with the pens of map.js and lets one of them be walked about. Nothing here reaches the world: a day goes round and
   round while the month stands still, and what is done with anybody goes through the page like any other deed.
   Everything is reckoned in paces, with the hearth in the middle of the camp at 0, 0, and everybody walks on squares: up, down, left or right, never aslant. The same camp is always laid out the same way. */
const walk=(()=>{
const {tree,tent,leanTo,house,roundHut,mudbrickHouse,bronzeHouse,ironHouse,goat,hearth,work,stones,tuft,rnd,noise,sheet}=atlas.art;
const {PI,sin,cos,abs,min,max,sqrt,floor,round,ceil,hypot,atan2}=Math,TAU=2*PI,clamp=(x,a,b)=>max(a,min(b,x)),mix=(a,b,k)=>a+(b-a)*k;
const INK='#33241a',RED='#a92a1d',SANS='system-ui,"Segoe UI",Roboto,"Helvetica Neue",Arial,sans-serif';
const PLAINS=0,FOREST=1,HILLS=2,MOUNTAIN=3,DESERT=4;
/* Which way each side of a parcel faces, as map.js counts them. */
const SIDES=[-60,0,60,120,180,240].map(a=>[cos(a*PI/180),sin(a*PI/180)]);
const GROUND=[[186,190,134],[150,170,112],[196,184,138],[190,180,156],[228,204,150]],WOODS=[.10,.62,.2,.16,.03];
const DYES=['#8a4b32','#a8763e','#6d7b46','#4f6d7a','#8c6a86','#b08d57','#7a5a44','#94834f','#5f7f68','#a35d4c'],SKINS=['#c98f63','#b77d53','#a56f49','#d3a077'];
const DAY=1920,PLAYER=6.5,SQ=1.5;

/* How near the eye is, by the wheel or + and -. */
let zoomed=1;
let S=null,L=null,cv=null,on=null,folk=new Map,me={x:0,y:3,face:1,step:0,goal:null,path:null,next:null,push:null,dir:[0,1]},clock=8,cam=null,near=null,keys=new Set,hover=null,aim=null,K=22,calm=false,cell=null;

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
 for(const q of homes.values())if(q.done>=1||q.make<0)for(let i=0;i<3;i++){const v=rnd(q.id,i+20);if(v<.3)continue;const side=i===1?-1:1,x=q.x+side*(q.r+.55+i*.35),y=q.y+q.r*(.55+.28*i);things.push({y,x,kind:'prop',what:floor(v*97)%4,k:q.id+i})}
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
 if(mine)places.unshift({kind:'home',name:mine.make<0?'your tent':mine.done<1?'where your house is going up':'your house',x:mine.door[0],y:mine.door[1]});
 for(const q of homes.values())if(q.tavern)places.push({kind:'tavern',name:'the tavern',x:q.door[0],y:q.door[1]});
 const own=fields.find(f=>f.id===mine?.id);if(own)places.push({kind:'field',name:'your field',x:own.x,y:own.y,r:own.w/2});
 /* The squares, 1.5 paces to a side. Open are those with nothing standing on them that can be walked to from the fire, so nobody is ever sent where there is no way. */
 const H=ceil(B/SQ)+1,n=2*H+1,free=new Uint8Array(n*n),open=new Uint8Array(n*n),grid={H,n,open,came:new Int32Array(n*n),shut:new Uint32Array(n*n),turn:0,nearest:new Map};
 for(let j=1;j<n-1;j++)for(let i=1;i<n-1;i++)free[j*n+i]=dry((i-H)*SQ,(j-H)*SQ,0)?1:0;
 for(const [x,y,r] of stops){const m=r+.2;for(let j=ceil((y-m)/SQ);j*SQ<=y+m;j++)for(let i=ceil((x-m)/SQ);i*SQ<=x+m;i++)if(abs(i)<=H&&abs(j)<=H&&hypot(i*SQ-x,j*SQ-y)<m)free[(j+H)*n+i+H]=0}
 {const q=[(H+1)*n+H];open[q[0]]=1;while(q.length){const u=q.pop();for(const d of [1,-1,n,-n])if(free[u+d]&&!open[u+d]){open[u+d]=1;q.push(u+d)}}}
 /* Every doorstep and every place to go to is a square that can be stood on. */
 for(const q of homes.values())q.mat=centre(grid,snap(grid,...q.door));for(const p of places)[p.x,p.y]=centre(grid,snap(grid,p.x,p.y));
 return {s,R,B,homes,things,places,fields,beasts,trees,wall,sea,river,dry,grid,paint:paint(s,R,B,{sea,river,fields,homes})}}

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

/* The ground itself, painted small and drawn large, which leaves it soft like a wash. */
function paint(s,R,B,{sea,river,fields,homes}){
 const q=B>120?1.5:B>80?2.5:3,n=ceil(2*B*q),C=sheet(n,n),c=C.getContext('2d'),im=c.createImageData(n,n),base=GROUND[s.terrain]??GROUND[0],D=im.data,put=(o,r,g,b)=>{D[o]=r;D[o+1]=g;D[o+2]=b;D[o+3]=255};
 for(let j=0;j<n;j++)for(let i=0;i<n;i++){const x=i/q-B,y=j/q-B,o=(j*n+i)*4,f=noise(x*.11,y*.11,3)*9+noise(x*.6,y*.6,8)*5,w=sea(x,y),v=river(x,y);
  if(w>0){const k=min(1,w/14);put(o,mix(168,118,k)+f*.4,mix(204,164,k)+f*.4,mix(198,170,k)+f*.4)}
  else if(v<2.2)put(o,142+f*.4,180+f*.4,182+f*.4);
  else{const trod=clamp(1.15-hypot(x,y)/(R*.95)+f*.012,0,.72),sand=clamp(1+w/5,0,1)*.85,mud=clamp(1-(v-2.2)/2,0,1)*.4;let [r,g,b]=base;r=mix(r,205,trod);g=mix(g,180,trod);b=mix(b,136,trod);r=mix(r,232,sand);g=mix(g,214,sand);b=mix(b,166,sand);r=mix(r,150,mud);g=mix(g,140,mud);b=mix(b,96,mud);put(o,r+f,g+f,b+f)}}
 c.putImageData(im,0,0);c.setTransform(q,0,0,q,B*q,B*q);
 /* paths worn from door to door and so in to the fire: each joins whichever neighbour's makes the shorter walk */
 const ways=[{x:0,y:0,far:0}];c.strokeStyle='rgba(150,118,74,.3)';c.lineCap='round';c.lineWidth=.7;
 for(const h of [...homes.values()].sort((a,b)=>hypot(...a.door)-hypot(...b.door))){const [x,y]=h.door;let to=ways[0],least=1/0;for(const w of ways){const s=hypot(w.x-x,w.y-y)*1.25+w.far;if(s<least){least=s;to=w}}ways.push({x,y,far:least*.8});const bend=(rnd(h.id,30)-.5)*.5,dx=to.x-x,dy=to.y-y;c.beginPath();c.moveTo(x,y);c.quadraticCurveTo(x+dx/2-dy*bend,y+dy/2+dx*bend,to.x,to.y);c.stroke()}
 return C}

/* ---- The people ---- */

/* Where the hour finds someone: a spot, how far about it they wander, and whether they are indoors. */
function spot(a){
 const p=a.p,h=(clock+a.early+24)%24,home=L.homes.get(p.hearth),door=home?.mat??[0,3],some=(l,seed)=>l.length?l[floor(rnd(p.id,seed)*l.length)]:null;
 if(h<6||h>=21.5)return [door[0],door[1],.1,true];
 if(p.day==='bed')return [door[0]+1.2,door[1],.3];
 if(h<7.2)return [...door,1.8];
 if(h>=17.5){const inn=p.age>=16&&rnd(p.id,61)<.3&&[...L.homes.values()].find(x=>x.tavern);if(inn)return [inn.door[0],inn.door[1]+1,2.6];if(rnd(p.id,62)<.3)return [...door,2.2];return [0,0,6.5]}
 switch(p.day){
  case 'play':return [...door,p.age<5?2.5:9];
  case 'tavern':case 'craft':case 'write':return [...door,1.4];
  case 'forge':return [door[0]+1.4,door[1],.7];
  case 'temple':{const t=L.places.find(x=>x.kind==='temple');return t?[t.x,t.y,2]:[0,0,4]}
  case 'guard':{const g=L.wall&&some(L.wall.gates,63);return g!=null&&g!==false?[(L.R-2)*cos(g),(L.R-2)*sin(g),1.6]:[0,0,9]}
  case 'herd':{const b=L.beasts.find(x=>x.id===p.hearth)??some(L.beasts,64);return b?[b.x,b.y,4]:[...door,5]}
  case 'field':{const f=L.fields.find(x=>x.id===p.hearth)??some(L.fields,65);return f?[f.x,f.y,min(f.w,f.h)*.42]:[...door,4]}
  default:{const t=some(L.trees,66);return t?[t[0]+1.5,t[1]+1,3.5]:[...door,7]}}}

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
function live(dt){clock=(clock+dt*24/DAY*(clock>=23.5||clock<4?16:1))%24;const talking=on?.talking?.(),g=L.grid;let held=null,room=max(2,ceil(folk.size/12));for(const a of folk.values())if(a.moving)room--;
 for(const a of folk.values()){const [x,y,r,inside]=spot(a),at=snap(g,x,y),id=a.p.id,pace=(a.p.age<10?2.7:a.p.age>60?1.6:2.3)*(a.path?.length>16?1.5:1);
  a.in=!!inside&&a.next==null&&square(g,a.x,a.y)===at;if(a.in){a.goal=a.path=null;a.moving=false;continue}
  if(talking===id||me.goal?.who===id||!a.moving&&!inside&&hypot(a.x-me.x,a.y-me.y)<2.4){a.goal=a.path=null;a.moving=a.next!=null;go(a,pace*dt);if(!a.moving){a.dir=[0,1];a.face=me.x<a.x?-1:me.x>a.x?1:a.face}continue}
  if(a.at!==at)a.goal=a.path=null;
  if(a.goal==null&&a.next==null){if((a.wait-=dt)>0&&a.at===at||room<=0){a.moving=false;continue}
   room--;if(!held){held=new Set([square(g,me.x,me.y)]);for(const b of folk.values())if(!b.in)held.add(b.goal??square(g,b.x,b.y))}
   const to=stand(g,x,y,r,held);a.at=at;a.goal=to;a.path=way(g,square(g,a.x,a.y),to,Math.random()<.5)}
  a.moving=true;if(go(a,pace*dt)>0||a.next==null&&!a.path?.length){a.goal=a.path=null;a.moving=false;a.dir=[0,1];a.wait=linger(a.p)}}}

/* ---- The one who is played ---- */

const PRESSED={ArrowLeft:[-1,0],a:[-1,0],ArrowRight:[1,0],d:[1,0],ArrowUp:[0,-1],w:[0,-1],ArrowDown:[0,1],s:[0,1]};
/* A tap is one square; a key held goes on, and of two held the later one leads. A step once begun is finished before anything else is heeded. */
function steer(dt){const g=L.grid;let by=PLAYER*dt;me.moving=false;
 for(let i=0;i<4&&by>0;i++){if(me.next==null){const dir=me.push||PRESSED[[...keys].pop()],at=square(g,me.x,me.y);me.push=null;
   if(dir){me.goal=me.path=null;me.dir=dir;if(dir[0])me.face=dir[0];const v=at+dir[0]+dir[1]*g.n;if(!g.open[v])return;me.next=v}
   else if(me.goal){const o=me.goal,a=o.who!=null&&folk.get(o.who);if(o.who!=null){if(!a||a.in)return void(me.goal=me.path=null);
      if(abs(a.x-me.x)+abs(a.y-me.y)<SQ*1.4){const dx=a.x-me.x,dy=a.y-me.y;me.goal=me.path=null;if(abs(dx)+abs(dy)>.1)me.dir=abs(dx)>abs(dy)?[Math.sign(dx),0]:[0,Math.sign(dy)];if(me.dir[0])me.face=me.dir[0];return on.reach({who:a.p.id,name:a.p.name})}
      const to=snap(g,a.x,a.y);if(to!==o.to||!me.path?.length){o.to=to;me.path=way(g,at,to)}}
     else if(o.to==null){o.to=snap(g,o.x,o.y);me.path=way(g,at,o.to)}
     if(!me.path.length){me.goal=null;if(o.place)on.reach({place:o.place.kind,name:o.place.name});return}}
   else return}
  me.moving=true;const rest=me.path;me.path=me.next==null?[rest.pop()]:null;by=go(me,by);me.path=rest}}

/* Whom or what is within reach, the eight squares about: people before places, and whoever is faced before whoever is not. */
function reachable(){let best=null,d=2.4;for(const a of folk.values()){if(a.in)continue;const x=a.x-me.x,y=a.y-me.y,far=hypot(x,y),k=far-(far>.1?.5*(x*me.dir[0]+y*me.dir[1])/far:0);if(far<2.4&&k<d){d=k;best={who:a.p.id,name:a.p.name}}}
 if(!best)for(const p of L.places){const k=hypot(p.x-me.x,p.y-me.y);if(k<(p.r??0)+2.2){best={place:p.kind,name:p.name};break}}
 return best}

/* ---- Drawing ---- */

function person(c,a,p,x,y,mine){const s=K,grown=p.age>=16,h=(p.age<16?mix(.62,1.45,p.age/16):p.age>65?1.45:p.woman?1.52:1.62)*s,px=max(1,s/22),walkd=a.moving?sin(a.step*3.1):0,bob=a.moving&&!calm?abs(walkd)*h*.03:0,f=a.face||1,lw=max(.8*px,h*.035);
 const dye=mine?RED:DYES[floor(rnd(p.id,4)*DYES.length)],skin=SKINS[floor(rnd(p.id,3)*SKINS.length)],hair=p.age>=55?'#cfc6b6':p.age>=42?'#7d6a58':['#2c1d14','#3f2a1b','#1f1713'][floor(rnd(p.id,2)*3)];
 c.fillStyle='rgba(40,28,14,.24)';c.beginPath();c.ellipse(x,y,h*.24,h*.09,0,0,TAU);c.fill();c.lineCap=c.lineJoin='round';y-=bob;
 c.strokeStyle=skin;c.lineWidth=h*.085;c.beginPath();for(const d of [-1,1]){c.moveTo(x+d*h*.07,y-h*.3);c.lineTo(x+d*h*.075+walkd*d*h*.11,y-(walkd*d>0?h*.03:0))}c.stroke();
 const hem=grown&&p.woman?h*.1:h*.27,w=h*.17;c.strokeStyle=INK;c.lineWidth=lw;
 c.beginPath();c.moveTo(x-w*.8,y-h*.7);c.quadraticCurveTo(x,y-h*.77,x+w*.8,y-h*.7);c.lineTo(x+w*(grown&&p.woman?1.25:1.05),y-hem);c.lineTo(x-w*(grown&&p.woman?1.25:1.05),y-hem);c.closePath();c.fillStyle=dye;c.fill();c.stroke();
 c.beginPath();c.moveTo(x-w*.95,y-h*.44);c.lineTo(x+w*.95,y-h*.44);c.lineWidth=h*.035;c.stroke();
 /* arms, and what the day puts in their hands */
 c.strokeStyle=skin;c.lineWidth=h*.07;c.beginPath();for(const d of [-1,1]){c.moveTo(x+d*w*.85,y-h*.65);c.lineTo(x+d*w*1.25-walkd*d*h*.05,y-h*.4)}c.stroke();
 if(!mine&&!a.moving&&['field','guard','herd','forge'].includes(p.day)&&clock>7&&clock<18){const hx=x+f*w*1.3;c.strokeStyle='#6b4a2b';c.lineWidth=h*.04;c.beginPath();c.moveTo(hx,y);c.lineTo(hx,y-h*(p.day==='guard'?1.25:.95));c.stroke();if(p.day!=='herd'){c.strokeStyle=INK;c.lineWidth=h*.07;c.beginPath();if(p.day==='guard'){c.moveTo(hx,y-h*1.25);c.lineTo(hx,y-h*1.38)}else{c.moveTo(hx,y-h*.95);c.lineTo(hx+f*h*.13,y-h*.9)}c.stroke()}}
 c.strokeStyle=INK;c.lineWidth=lw;const hy=y-h*.85,r=h*.125;if(p.woman&&p.age>6){c.fillStyle=hair;c.beginPath();c.ellipse(x-f*r*.7,hy+r*.55,r*.62,r*1.45,f*.18,0,TAU);c.fill()}
 c.beginPath();c.arc(x,hy,r,0,TAU);c.fillStyle=skin;c.fill();c.stroke();c.beginPath();c.arc(x,hy,r*1.06,PI*(f>0?.8:1.12),PI*(f>0?1.88:2.2));c.quadraticCurveTo(x-f*r*.1,hy-r*.35,x+cos(PI*(f>0?.8:1.12))*r,hy+sin(PI*(f>0?.8:1.12))*r);c.closePath();c.fillStyle=hair;c.fill();
 if(a.dir?.[1]<0){c.beginPath();c.arc(x,hy,r,0,TAU);c.fillStyle=hair;c.fill();c.stroke()}
 else if(!p.woman&&p.age>=25&&rnd(p.id,9)<.65){c.beginPath();c.arc(x+f*r*.2,hy+r*.3,r*.72,.08*PI,.92*PI);c.fill()}
 if(p.chief){c.strokeStyle='#e3b341';c.lineWidth=h*.045;c.beginPath();c.moveTo(x-r,hy-r*.45);c.lineTo(x+r,hy-r*.45);c.stroke()}
 const top=y-h*1.12;if(mine){const t=top-h*.1;c.beginPath();c.moveTo(x,t);c.lineTo(x-h*.12,t-h*.19);c.lineTo(x+h*.12,t-h*.19);c.closePath();c.fillStyle=RED;c.fill();c.strokeStyle='#f8edd3';c.lineWidth=1.5*px;c.stroke()}
 else if(p.mark==='asks'||p.mark==='foe'||p.mark==='kin'){c.font=`700 ${max(12,h*.36)}px ${SANS}`;c.textAlign='center';c.textBaseline='alphabetic';c.lineWidth=3*px;c.strokeStyle='#f8edd3';const m=p.mark==='asks'?'?':p.mark==='foe'?'!':'•';c.strokeText(m,x,top);c.fillStyle=p.mark==='kin'?'#2b7d5d':RED;c.fillText(m,x,top)}
 return top}

function dwelling(c,h,x,y){const r=h.r*K,px=max(1,K/22),era=S.era,make=h.make;c.save();
 if(make>=0&&h.done<1){/* posts and a heap of what it will be built of */c.strokeStyle='#6b4a2b';c.lineWidth=r*.09;c.lineCap='round';c.beginPath();for(const [a,b] of [[-.8,.5],[.8,.5],[-.8,-.3],[.8,-.3]]){c.moveTo(x+a*r,y+b*r);c.lineTo(x+a*r,y+b*r-r*(.3+.6*h.done))}c.stroke();c.fillStyle='#c2a673';c.beginPath();c.ellipse(x+r*.1,y+r*.35,r*.45,r*.2,0,0,TAU);c.fill();c.restore();return}
 c.fillStyle='rgba(40,28,14,.2)';c.beginPath();c.ellipse(x+r*.18,y+r*.62,r*1.15,r*.28,0,0,TAU);c.fill();
 if(make<0)(era===0&&h.id%3===1?leanTo:tent)(c,x,y,r,h.col,px);else if(make===0)(era===0?leanTo:roundHut)(c,x,y,r,h.col,px,false);else (make===2&&era>=4?ironHouse:era>=3?bronzeHouse:era===2?mudbrickHouse:house)(c,x,y,r,h.col,px);
 if(h.tavern){const a=x+r*1.05,b=y+r*.55;c.strokeStyle='#6b4a2b';c.lineWidth=r*.07;c.beginPath();c.moveTo(a,b);c.lineTo(a,b-r*1.3);c.lineTo(a+r*.4,b-r*1.3);c.stroke();c.fillStyle='#4f7a43';c.beginPath();c.arc(a+r*.34,b-r*1.08,r*.2,0,TAU);c.fill();c.strokeStyle=INK;c.lineWidth=r*.04;c.stroke()}
 c.restore()}

function draw(){const c=cv.getContext('2d'),W=cv.width,H=cv.height,dpr=W/max(1,cv.clientWidth),px=max(1,K/22);
 K=clamp(min(cv.clientWidth,cv.clientHeight)/36,13,26)*zoomed*dpr;
 const halfW=W/2/K,halfH=H/2/K,edge=L.B-1,low=on.talking()!=null?halfH*.55:0,to=[halfW<edge?clamp(me.x,halfW-edge,edge-halfW):0,halfH<edge?clamp(me.y-.8,halfH-edge,edge-halfH)+low:low];cam=cam&&!calm&&hypot(cam[0]-to[0],cam[1]-to[1])<20?[mix(cam[0],to[0],.14),mix(cam[1],to[1],.14)]:to;
 const X=x=>(x-cam[0])*K+W/2,Y=y=>(y-cam[1])*K+H/2,seen=(x,y,m=5)=>abs(x-cam[0])<halfW+m&&abs(y-cam[1])<halfH+m;
 c.setTransform(1,0,0,1,0,0);c.fillStyle='#d9cfb0';c.fillRect(0,0,W,H);c.imageSmoothingEnabled=true;c.drawImage(L.paint,X(-L.B),Y(-L.B),2*L.B*K,2*L.B*K);c.lineCap=c.lineJoin='round';
 for(const f of L.fields){if(!seen(f.x,f.y,9))continue;c.save();c.translate(X(f.x),Y(f.y));c.rotate(f.tilt);const w=f.w*K,h=f.h*K,ripe=f.sown==null?0:clamp(f.sown/5,0,1);c.fillStyle=f.sown==null?'#a98a5c':'#9c8250';c.beginPath();c.roundRect(-w/2,-h/2,w,h,K*.5);c.fill();c.strokeStyle='rgba(70,48,24,.4)';c.lineWidth=px;c.stroke();
  for(let r=-h/2+K*.6;r<h/2-K*.2;r+=K*.75){c.strokeStyle='rgba(80,56,28,.35)';c.lineWidth=K*.1;c.beginPath();c.moveTo(-w/2+K*.4,r);c.lineTo(w/2-K*.4,r);c.stroke();if(f.sown!=null){c.strokeStyle=ripe>.7?'#d3b04a':ripe>.3?'#93a24a':'#8fa95c';c.lineWidth=max(1,K*.07);c.beginPath();for(let a=-w/2+K*.5;a<w/2-K*.3;a+=K*.36){c.moveTo(a,r);c.lineTo(a+K*.04,r-K*(.12+.38*ripe))}c.stroke()}}c.restore()}
 /* The squares that can be walked on, the one pointed at and the one made for. */
 const G=L.grid,box=u=>{const [x,y]=centre(G,u);c.rect(X(x-SQ/2),Y(y-SQ/2),SQ*K,SQ*K)},[i0,i1,j0,j1]=[cam[0]-halfW,cam[0]+halfW,cam[1]-halfH,cam[1]+halfH].map(v=>clamp(round(v/SQ)+G.H,0,G.n-1));
 c.beginPath();for(let j=j0;j<=j1;j++)for(let i=i0;i<=i1;i++)if(G.open[j*G.n+i])box(j*G.n+i);c.strokeStyle='rgba(70,48,24,.13)';c.lineWidth=px;c.stroke();
 if(aim!=null&&G.open[aim]){c.beginPath();box(aim);c.fillStyle='rgba(255,248,226,.3)';c.fill()}
 c.beginPath();box(square(G,me.x,me.y));c.fillStyle='rgba(169,42,29,.13)';c.fill();
 if(me.goal&&me.goal.who==null&&me.goal.to!=null){c.beginPath();box(me.goal.to);c.strokeStyle='rgba(169,42,29,.75)';c.lineWidth=2*px;c.stroke()}
 const all=[];for(const t of L.things)if(seen(t.x,t.y,6))all.push(t);for(const b of L.beasts)if(seen(b.x,b.y))all.push({y:b.y,x:b.x,kind:'beast',b});
 for(const a of folk.values())if(!a.in&&seen(a.x,a.y,3))all.push({y:a.y,kind:'who',a});all.push({y:me.y,kind:'me'});all.sort((a,b)=>a.y-b.y);
 const mine=S.people.find(p=>p.id===S.who),tops=[];
 for(const t of all){const x=t.x!=null?X(t.x):0,y=Y(t.y);switch(t.kind){
  case 'who':tops.push([t.a,person(c,t.a,t.a.p,X(t.a.x),y)]);break;
  case 'me':person(c,me,mine,X(me.x),y,true);break;
  case 'home':dwelling(c,t.home,X(t.home.x),Y(t.home.y));break;
  case 'tree':tree(c,x,y,t.r*K*.8,t.k,px);break;
  case 'tuft':c.strokeStyle='rgba(84,100,48,.75)';c.fillStyle='rgba(84,100,48,.75)';tuft(c,x,y,t.r*K*.7,t.k,px);break;
  case 'rock':c.beginPath();for(let i=0;i<7;i++){const a=i/7*TAU,r=t.r*K*(.75+.35*rnd(t.k,i));c.lineTo(x+cos(a)*r,y-t.r*K*.25+sin(a)*r*.68)}c.closePath();c.fillStyle='#a79d8a';c.fill();c.strokeStyle=INK;c.lineWidth=1.2*px;c.stroke();break;
  case 'prop':{c.strokeStyle=INK;c.lineWidth=px;c.fillStyle='rgba(40,28,14,.18)';c.beginPath();c.ellipse(x,y,K*.5,K*.16,0,0,TAU);c.fill();
   if(t.what===0)for(const [d,r] of [[-.24,.3],[.26,.22]]){c.beginPath();c.moveTo(x+(d-r*.45)*K,y-r*2*K);c.lineTo(x+(d+r*.45)*K,y-r*2*K);c.quadraticCurveTo(x+(d+r*1.5)*K,y-r*.8*K,x+(d+r*.4)*K,y);c.lineTo(x+(d-r*.4)*K,y);c.quadraticCurveTo(x+(d-r*1.5)*K,y-r*.8*K,x+(d-r*.45)*K,y-r*2*K);c.closePath();c.fillStyle=rnd(t.k,1)<.5?'#b5673c':'#c98a55';c.fill();c.stroke()}
   else if(t.what===1)for(const [a,b] of [[-.35,0],[0,0],[.35,0],[-.17,.3],[.18,.3]]){c.beginPath();c.arc(x+a*K,y-(b+.17)*K,K*.18,0,TAU);c.fillStyle='#a9794a';c.fill();c.stroke();c.beginPath();c.arc(x+a*K,y-(b+.17)*K,K*.07,0,TAU);c.stroke()}
   else if(t.what===2){c.beginPath();c.ellipse(x,y-K*.26,K*.42,K*.3,0,0,PI);c.lineTo(x-K*.42,y-K*.26);c.fillStyle='#c4a05c';c.fill();c.stroke();c.beginPath();c.ellipse(x,y-K*.28,K*.42,K*.15,0,0,TAU);c.fillStyle='#93a24a';c.fill();c.stroke()}
   else{c.strokeStyle='#6b4a2b';c.lineWidth=K*.09;c.beginPath();c.moveTo(x-K*.7,y);c.lineTo(x-K*.7,y-K*1.1);c.lineTo(x+K*.7,y-K*1.1);c.lineTo(x+K*.7,y);c.stroke();c.fillStyle='#b98f66';c.strokeStyle=INK;c.lineWidth=px;for(const a of [-.4,0,.4]){c.beginPath();c.ellipse(x+a*K,y-K*.78,K*.11,K*.3,0,0,TAU);c.fill();c.stroke()}}break}
  case 'stake':{const h=K*(L.wall.stone?1.5:1.9),w=K*(L.wall.stone?.92:.4);c.strokeStyle=INK;c.lineWidth=1.1*px;c.fillStyle=L.wall.stone?(t.i%2?'#c2b8a2':'#cfc6b2'):(t.i%2?'#8a6238':'#9a7044');if(L.wall.stone){c.beginPath();c.rect(x-w,y-h,2*w,h);c.fill();c.stroke();if(t.i%2){c.beginPath();c.rect(x-w*.6,y-h-K*.35,w*1.2,K*.35);c.fill();c.stroke()}}else for(const d of [-1,1]){const a=x+d*w;c.beginPath();c.moveTo(a-w*.9,y);c.lineTo(a-w*.9,y-h);c.lineTo(a,y-h-K*.3);c.lineTo(a+w*.9,y-h);c.lineTo(a+w*.9,y);c.closePath();c.fill();c.stroke()}break}
  case 'beast':{const b=t.b,s=calm?0:sin(performance.now()/2600+b.k*1.7);goat(c,X(b.x+s*.7),y,K*(b.kind?.62:.42),px,b.kind>0,rnd(b.k,3)<.5);break}
  case 'fire':hearth(c,x,y,K*1.25,px);if(!calm){const f=performance.now()/90;c.fillStyle='rgba(232,122,40,.85)';c.beginPath();c.moveTo(x-K*.34,y);c.quadraticCurveTo(x-K*.3,y-K*.6,x+sin(f)*K*.1,y-K*(1+.2*sin(f*1.7)));c.quadraticCurveTo(x+K*.34,y-K*.5,x+K*.34,y);c.fill();c.fillStyle='#ffd56a';c.beginPath();c.ellipse(x,y-K*.16,K*.17,K*.3,0,0,TAU);c.fill()}break;
  case 'work':c.save();work(c,x,Y(t.at.y),K*30,px,t.what[0],t.what[1],t.what[2]);c.restore();break;
  case 'shrine':c.save();stones(c,x,Y(t.at.y)+K,K*26,t.what.raised?1:.5,px);c.restore();break}}
 /* The hour of the day, and fires against the dark. */
 const dark=clock<5||clock>=21.5?1:clock<7?(7-clock)/2:clock>18.5?(clock-18.5)/3:0;if(dark>0){c.fillStyle=`rgba(24,28,66,${.5*dark})`;c.fillRect(0,0,W,H);c.globalCompositeOperation='lighter';const glow=(x,y,r,k)=>{const g=c.createRadialGradient(x,y,0,x,y,r);g.addColorStop(0,`rgba(255,170,70,${k*dark})`);g.addColorStop(1,'rgba(255,140,40,0)');c.fillStyle=g;c.fillRect(x-r,y-r,2*r,2*r)};glow(X(0),Y(0),K*12,.6);for(const h of L.homes.values())if(h.done>=1&&seen(h.x,h.y))glow(X(h.door[0]),Y(h.door[1]-.8),K*2.6,h.tavern?.65:.35);c.globalCompositeOperation='source-over'}
 /* Names of those close by, of whoever is pointed at, and of what can be reached. */
 const tag=(s,x,y,strong)=>{const z=max(12*dpr,K*.5);c.font=`${strong?700:500} ${z}px ${SANS}`;c.textAlign='center';c.textBaseline='bottom';c.lineWidth=z*.28;c.strokeStyle='rgba(248,237,211,.92)';c.strokeText(s,x,y);c.fillStyle=INK;c.fillText(s,x,y)};
 const boxes=[];for(const [a,top] of tops.sort((a,b)=>(b[0].p.id===near?.who)-(a[0].p.id===near?.who)||hypot(a[0].x-me.x,a[0].y-me.y)-hypot(b[0].x-me.x,b[0].y-me.y))){const chosen=a.p.id===near?.who||a.p.id===hover;if(!chosen&&(boxes.length>=6||hypot(a.x-me.x,a.y-me.y)>7))continue;const x=X(a.x),y=top-(a.p.mark&&a.p.mark!=='you'?K*.62:K*.12);if(!chosen&&boxes.some(b=>abs(b[0]-x)<K*3.2&&abs(b[1]-y)<K*.8))continue;boxes.push([x,y]);tag(a.p.name,x,y,chosen)}
 if(near?.place){const p=L.places.find(p=>p.kind===near.place&&p.name===near.name);if(p&&p.kind!=='fire')tag(p.name[0].toUpperCase()+p.name.slice(1),X(p.x),Y(p.y)+K*1.1,true)}}

/* ---- What the page asks of it ---- */

const hour=()=>clock<5||clock>=22?'Night':clock<7?'Dawn':clock<11.5?'Morning':clock<13.5?'Midday':clock<17.5?'Afternoon':clock<20?'Evening':'Dusk';
/* The camp as the world has it now. Whoever walks stays where they are, unless they have moved to another. */
function show(s){const fresh=!S||s.cell!==cell||s.who!==S.who;cell=s.cell;S=s;L=lay(s);gather(s,fresh);if(fresh){const h=L.homes.get(s.people.find(p=>p.id===s.who)?.hearth);[me.x,me.y]=h?.mat??[0,3];cam=null;clock=7;me.dir=[0,1]}aim=null;settle(me)}
/* Let so many seconds go by and draw what is there. */
function step(dt){if(!S||!atlas.fit(cv,2))return;live(dt);steer(dt);const n=on.talking()!=null?near:reachable();if(n?.who!==near?.who||n?.place!==near?.place||n?.name!==near?.name){near=n;on.near(n)}draw()}
const point=e=>{const r=cv.getBoundingClientRect(),k=cv.width/r.width;return [((e.clientX-r.left)*k-cv.width/2)/K+cam[0],((e.clientY-r.top)*k-cv.height/2)/K+cam[1]]};
const under=(x,y)=>{let best=null,d=1.5;for(const a of folk.values()){if(a.in)continue;const k=hypot(a.x-x,a.y-.75-y);if(k<d){d=k;best=a}}return best};
/* `calls`: near(what) as something comes into reach, reach(what) when it is walked up to, talking() with whom, leave(). */
function hold(canvas,calls,quiet){cv=canvas;on=calls;calm=quiet;
 cv.addEventListener('pointerdown',e=>{if(!S||!cam||e.button)return;const [x,y]=point(e),a=under(x,y),p=!a&&L.places.find(p=>hypot(p.x-x,p.y-1-y)<2.4);me.goal=a?{who:a.p.id,x:a.x,y:a.y}:p?{place:p,x:p.x,y:p.y+(p.kind==='fire'?.4:.2)}:{x,y}});
 cv.addEventListener('pointermove',e=>{if(!S||!cam||e.pointerType==='touch')return;const [x,y]=point(e),a=under(x,y);hover=a?.p.id??null;aim=square(L.grid,x,y);cv.style.cursor=a?'pointer':''});
 cv.addEventListener('wheel',e=>{e.preventDefault();zoomed=clamp(zoomed*Math.exp(-clamp(e.deltaY*(e.deltaMode===1?30:1),-160,160)*.0018),.55,2.2)},{passive:false});
 cv.addEventListener('pointerleave',()=>hover=aim=null);
 const name=e=>e.key.length===1?e.key.toLowerCase():e.key;
 cv.addEventListener('keydown',e=>{if(e.ctrlKey||e.metaKey||e.altKey||e.key==='Tab')return;const k=name(e);if(PRESSED[k]){if(!e.repeat)me.push=PRESSED[k];keys.add(k)}else if((k==='e'||k==='Enter'||k===' ')){if(near&&!e.repeat)on.reach(near)}else if(k==='Escape')on.leave();else if('+=-0'.includes(k))zoomed=k==='0'?1:clamp(zoomed*(k==='-'?.85:1.18),.55,2.2);else return;e.preventDefault();e.stopPropagation()});
 cv.addEventListener('keyup',e=>keys.delete(name(e)));cv.addEventListener('blur',()=>keys.clear())}
const close=()=>{S=L=null;near=hover=aim=me.push=null;keys.clear();folk.clear()};
/* Say where everything is, for a test. */
const seen=()=>({me:{...me},near,clock,cam,K,R:L?.R,folk:[...folk.values()].map(a=>({id:a.p.id,x:a.x,y:a.y,in:!!a.in,moving:!!a.moving})),places:L?.places});
return {hold,show,step,close,hour,seen,set:h=>clock=h,put:(x,y)=>{me.x=x;me.y=y;settle(me)},open:(x,y)=>!!L.grid.open[square(L.grid,x,y)]}})();
