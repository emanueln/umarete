/* The map: one hand-inked sheet, set in coloured dots like a game of old, for the live view and the chronicle alike.

   atlas(ctx, view, options) draws a view of the world (the JSON of live.rs, or as much of it as there is) on a canvas and
   says whether it wants to be called again for the next frame, because something on it still moves. All options may be left out:
     layers    which layers to show, as {terrain, politics, faiths, tongues, trade, density}: true or false (see atlas.LAYERS)
     you       the parcel where whoever the reader is living as has their camp
     picked    the id of the people picked out, cell the parcel, gang the id of the gang
     colour    a people's colour, as (tribe) => any solid CSS colour; atlas.colour if left out
     people    a Map from id to tribe, to colour those who are no longer in the view
     fast      whether time runs so fast that nothing should glide, still whether nothing may move at all
     fights, heists, strikes   what to act out: [{e, b, start, ms, march}], [{j, tribe, start, ms}] and [{c, toll, start, ms}]
   atlas.fit(canvas) sizes a canvas to its box, atlas.hold(canvas, {pick, over, scrolls}) lets it be dragged, pinched and
   scrolled closer, atlas.at(canvas, clientX, clientY) is the parcel under a point, atlas.zoom(canvas, times) and
   atlas.whole(canvas) move closer, away or back to the whole sheet, atlas.key(view, layer) lists the colours of a layer and
   atlas.mark(name, size) draws one of the map's symbols by itself, both for a key beside it, and atlas.reach(canvas, parcel) moves
   the sheet until that parcel can be seen.

   What never changes (coast, relief, woods, rivers) is inked once and kept until the sheet is moved; what changes from month
   to month (borders, fields, roads) goes on a second sheet over it; only camps, ships, banners and fights are drawn anew for
   every frame. Every wobble comes from the place it is at, never from chance, so nothing shimmers. */
const atlas=(()=>{
const INK='#33241a',PAPER='#eedfbd',PALE='#f8edd3',GOLD='#e3b341',BLOOD='#a92a1d',WATER='#8fb4b4';
const SERIF='"Iowan Old Style","Palatino Linotype",Palatino,"Book Antiqua","URW Palladio L",Georgia,"Times New Roman",serif';
const PLAINS=0,FOREST=1,HILLS=2,MOUNTAIN=3,DESERT=4,SEA=5;
const LAYERS=[['terrain','Terrain'],['politics','Politics'],['faiths','Faiths'],['tongues','Tongues'],['trade','Trade & roads'],['density','Population']];
const SHOWN={terrain:true,politics:true,faiths:false,tongues:false,trade:true,density:false};
const {PI,sin,cos,abs,min,max,sqrt,floor,round,ceil,hypot,atan2}=Math,TAU=2*PI,clamp=(x,a,b)=>max(a,min(b,x)),mix=(a,b,k)=>a+(b-a)*k;

/* Pigments: the peoples of one root in shades of one family, as in the lists beside the map. */
const PIGMENTS=[['#2c5f98','#6b9dc4','#25456f','#3b8a9e','#5666ad','#8b9fce'],['#b4432a','#dc8644','#7c2f25','#cf6a4b','#a35f2c','#e0a35c'],['#2b7d5d','#7fa448','#1d5647','#54a283','#5f7d2f','#a0b46d'],['#8a3b79','#bb7aa6','#5b2b5a','#a84c6c','#735095','#c592b4'],
 ['#d6a81c','#efd06a','#a57c10','#c9b03c','#e6bb45','#8f7420'],['#1f9c9c','#74c7c0','#12696d','#39b3a0','#4a8f9c','#a3d6d0'],['#5b3a26','#94704f','#3d2a20','#7a5540','#a88a6b','#6b4a3a'],['#e2719a','#f2a9c0','#c04f7c','#d98a9c','#ee8fb0','#b8637f']];
const colour=t=>t.outcast?'#78746c':PIGMENTS[t.root%PIGMENTS.length][t.shade%6];
/* Who stands at the top of the chain of tribute a people is in: whoever pays nobody, or nobody who is still there. A chain that
   comes round on itself is headed by the largest in the ring (the first founded, if they are as large), so that all who hang from it agree. */
function overlord(T,t){const chain=[t];for(;;){const lord=chain.at(-1).lord,next=lord&&T.get(lord[0]);if(!next)return chain.at(-1);const at=chain.indexOf(next);if(at>=0)return chain.slice(at).reduce((a,b)=>(b.people||0)>(a.people||0)||(b.people||0)===(a.people||0)&&b.id<a.id?b:a);chain.push(next)}}
/* How strongly the land of a tributary is washed, beside that of whoever it is washed in the colour of. */
const FAINT=.65;
const ERAS=['Stone Age','Neolithic','Copper Age','Bronze Age','Iron Age'];
const eraOf=t=>ERAS.indexOf(t?.era);
/* Villagers and foragers know whose ground they are on, but nobody walks its bounds: their land has no line round it until the age of copper. */
const unbounded=t=>t.era==='Stone Age'||t.era==='Neolithic';
/* What a polity is called in its current age, singular and plural. */
const BY_ERA=[['band','bands'],['tribe','tribes'],['people','peoples'],['realm','realms'],['state','states']];
const polityNoun=t=>t?.polity??BY_ERA[t?.era_id]??['people','peoples'];
/* Colours for faiths and tongues, told apart from the peoples' by being laid on as washes. */
const WASHES=['#c0392b','#2f6fa8','#d19a1f','#3d8b57','#7d4b9a','#c96a2b','#2a8f92','#a8527c','#6f7f2a','#5a5fae','#8a5a34','#4d7f9e'];

/* Where people have many gods, a view lists every faith there has been, the oldest first. Each gets its colour as it is founded, the one then least used among
   those not merged away, so that it keeps it as long as it lives, whatever becomes of the others. A people is striped with a second god who has this share. */
const STRIPED=.25,dyed=new WeakMap;
function godColour(faiths,id){let h=dyed.get(faiths);if(!h){dyed.set(faiths,h=new Map);for(const f of faiths){const used=WASHES.map(()=>0),from=(f.id-1)%WASHES.length;for(const o of faiths){if(o===f)break;if(o.merged==null||o.merged>=f.founded)used[h.get(o.id)]++}let best=from;for(let i=1;i<WASHES.length;i++){const j=(from+i)%WASHES.length;if(used[j]<used[best])best=j}h.set(f.id,best)}}return WASHES[h.get(id)??0]}

/* Chance that is always the same for the same place. */
const hash=n=>{n=Math.imul(n^n>>>16,0x45d9f3b);n=Math.imul(n^n>>>13,0x45d9f3b);return ((n^n>>>16)>>>0)/4294967296};
const rnd=(a,b=0)=>hash(Math.imul(a|0,374761393)+Math.imul(b|0,668265263)+1013904223|0);
const noise=(x,y,s=0)=>{const i=floor(x),j=floor(y),a=x-i,b=y-j,p=a*a*(3-2*a),q=b*b*(3-2*b),h=(i,j)=>rnd(i+s*57,j-s*31);return mix(mix(h(i,j),h(i+1,j),p),mix(h(i,j+1),h(i+1,j+1),p),q)*2-1};
const sheet=(w,h)=>{const c=document.createElement('canvas');c.width=max(1,ceil(w));c.height=max(1,ceil(h));return c};

/* The sheet is inked as ever and then set in dots, `z` by `z` on the screen, in a small number of shades that give way to one another in a
   checked pattern. Whatever has to be read is written over it afterwards. */
const BAYER=[0,8,2,10,12,4,14,6,3,11,1,9,15,7,13,5].map(v=>(v+.5)/16-.5),STEP=22,DOT=2;
function dots(c,st,z){const C=c.canvas,w=ceil(C.width/z),h=ceil(C.height/z),S=st.dots=st.dots?.width===w&&st.dots.height===h?st.dots:sheet(w,h),d=S.getContext('2d',{willReadFrequently:true});d.imageSmoothingEnabled=true;d.imageSmoothingQuality='high';d.drawImage(C,0,0,w*z,h*z,0,0,w,h);const im=d.getImageData(0,0,w,h),D=im.data;
 for(let y=0,o=0;y<h;y++)for(let x=0;x<w;x++,o+=4){const t=BAYER[(y&3)*4+(x&3)]*STEP*.45,m=(D[o]+D[o+1]+D[o+2])/3;for(let i=0;i<3;i++)D[o+i]=round((m+(D[o+i]-m)*1.25+t)/STEP)*STEP;D[o+3]=255}
 d.putImageData(im,0,0);c.save();c.setTransform(1,0,0,1,0,0);c.globalAlpha=1;c.imageSmoothingEnabled=false;c.drawImage(S,0,0,w*z,h*z);c.restore()}

/* ---- The lie of the land ---- */

/* The parcels: hexes stand pointy side up with the odd rows half a hex to the right, side i runs from corner i to the next and
   faces neighbour i, as in land.rs. Everything is reckoned in parcels, one wide. */
const EVEN=[[0,-1],[1,0],[0,1],[-1,1],[-1,0],[-1,-1]],ODD=[[1,-1],[1,0],[1,1],[0,1],[-1,0],[0,-1]],SQUARE=[[0,-1],[1,0],[0,1],[-1,0]];
function grid(S,hex){const R=hex?1/sqrt(3):.5,row=hex?sqrt(3)/2:1,sides=hex?6:4,N=S*S;
 const shape=hex?[[0,-R],[.5,-R/2],[.5,R/2],[0,R],[-.5,R/2],[-.5,-R/2]]:[[-.5,-.5],[.5,-.5],[.5,.5],[-.5,.5]];
 const X=new Float64Array(N),Y=new Float64Array(N),next=new Int32Array(N*sides);
 for(let c=0;c<N;c++){const x=c%S,r=floor(c/S);X[c]=x+.5+(hex?.5*(r%2):0);Y[c]=R+r*row;(hex?r%2?ODD:EVEN:SQUARE).forEach(([dx,dy],i)=>{const a=x+dx,b=r+dy;next[c*sides+i]=a>=0&&b>=0&&a<S&&b<S?b*S+a:-1})}
 const corner=(c,i)=>{const [a,b]=shape[i%sides];return [X[c]+a,Y[c]+b]},name=([x,y])=>round(x*2)*4096+round(hex?y/(R/2):y*2);
 /* the parcel a point is in, or -1 */
 const at=(x,y)=>{const r=round((y-R)/row);let best=-1,near=1e9;for(let q=r-1;q<=r+1;q++){if(q<0||q>=S)continue;const p=round(x-.5-(hex?.5*(q%2):0));for(let a=p-1;a<=p+1;a++){if(a<0||a>=S)continue;const c=q*S+a,d=hex?hypot(x-X[c],y-Y[c]):max(abs(x-X[c]),abs(y-Y[c]));if(d<near){near=d;best=c}}}return near<=(hex?R+.02:.52)?best:-1};
 return {S,N,hex,R,row,sides,X,Y,next,corner,name,at,across:(c,i)=>next[c*sides+i],w:hex?S+.5:S,h:hex?(S-1)*row+2*R:S}}

/* A line drawn by hand through some corners: the zigzag eased, the rest wandering by where it is. */
const drift=(x,y,s)=>[noise(x*1.1+7,y*1.1,s)*.085,noise(x*1.1,y*1.1+9,s+1)*.085];
function smooth(pts,closed,s,fine=7,rough=1,wild=0){const n=pts.length,at=i=>pts[closed?(i+n)%n:clamp(i,0,n-1)],eased=pts.map((p,i)=>{const far=1+wild,[dx,dy]=drift(p[0],p[1],s).map(d=>d*far);if(!closed&&(i===0||i===n-1))return [p[0]+dx,p[1]+dy];const a=at(i-1),b=at(i+1);return [.5*p[0]+.25*(a[0]+b[0])+dx,.5*p[1]+.25*(a[1]+b[1])+dy]});
 const e=i=>eased[closed?(i+n)%n:clamp(i,0,n-1)],out=[];
 for(let i=0;i<(closed?n:n-1);i++){const [a,b,c,d]=[e(i-1),e(i),e(i+1),e(i+2)];for(let k=0;k<fine;k++){const t=k/fine,t2=t*t,t3=t2*t,p=q=>.5*(2*b[q]+(c[q]-a[q])*t+(2*a[q]-5*b[q]+4*c[q]-d[q])*t2+(3*b[q]-a[q]-3*c[q]+d[q])*t3),x=p(0),y=p(1),f=rough*(closed?1:min(1,(i*fine+k)/fine,(( n-1-i)*fine-k)/fine));
  out.push([x+(noise(x*2.3,y*2.3,s+6)*.075*wild+noise(x*4,y*4,s+2)*.032+noise(x*10,y*10,s+3)*(.013+.012*wild))*f,y+(noise(x*2.3+50,y*2.3,s+7)*.075*wild+noise(x*4+50,y*4,s+4)*.032+noise(x*10,y*10+50,s+5)*(.013+.012*wild))*f])}}
 if(!closed)out.push(e(n-1));return out}
/* Lines through points, bent at each so that no corner shows. */
function trace(path,pts,closed){const n=pts.length;if(n<2)return path;const m=(a,b)=>[(a[0]+b[0])/2,(a[1]+b[1])/2];
 if(closed){path.moveTo(...m(pts[n-1],pts[0]));for(let i=0;i<n;i++)path.quadraticCurveTo(...pts[i],...m(pts[i],pts[(i+1)%n]));path.closePath()}
 else{path.moveTo(...pts[0]);for(let i=1;i<n-1;i++)path.quadraticCurveTo(...pts[i],...m(pts[i],pts[i+1]));path.lineTo(...pts[n-1])}return path}

/* The lines between parcels that are told apart by a label, joined end to end: chains from one meeting of three to the next, or
   all the way round. Those on either side of a line share it to the hair. */
function lines(G,label,out){const nodes=new Map(),edges=[],node=p=>{const k=G.name(p);let q=nodes.get(k);if(!q)nodes.set(k,q={k,p,e:[]});return q};
 for(let c=0;c<G.N;c++)for(let i=0;i<G.sides;i++){const n=G.across(c,i),a=label[c],b=n<0?out:label[n];if(a===b||n>=0&&n<c)continue;const e={a:node(G.corner(c,i)),b:node(G.corner(c,i+1)),r:a,l:b,done:false};e.a.e.push(e);e.b.e.push(e);edges.push(e)}
 const chains=[],plain=q=>q.e.length===2,walk=(q,e)=>{const c={nodes:[q],r:e.a===q?e.r:e.l,l:e.a===q?e.l:e.r,closed:false};for(;;){e.done=true;q=e.a===q?e.b:e.a;if(q===c.nodes[0]&&plain(q)){c.closed=true;break}c.nodes.push(q);if(!plain(q))break;const f=q.e.find(x=>!x.done);if(!f)break;e=f}chains.push(c)};
 for(const q of nodes.values())if(!plain(q))for(const e of q.e)if(!e.done)walk(q,e);
 for(const e of edges)if(!e.done)walk(e.a,e);
 return chains}
/* The outline of everything with one label, put together from its chains. */
function outline(chains,label){const path=new Path2D,left=[];for(const c of chains){if(c.r!==label&&c.l!==label)continue;const pts=c.r===label?c.pts:[...c.pts].reverse();if(c.closed)trace(path,pts,true);else left.push({a:(c.r===label?c.nodes[0]:c.nodes.at(-1)).k,b:(c.r===label?c.nodes.at(-1):c.nodes[0]).k,pts})}
 while(left.length){let c=left.pop();const from=c.a,all=[...c.pts];while(c.b!==from){const i=left.findIndex(x=>x.a===c.b);if(i<0)break;c=left.splice(i,1)[0];all.push(...c.pts.slice(1))}path.moveTo(...all[0]);for(const p of all)path.lineTo(...p);path.closePath()}
 return path}

/* Everything about a land that stays as it is for as long as the world lasts. */
function survey(v){const G=grid(v.side,!!v.hex),terrain=v.terrain?.length?v.terrain:new Array(G.N).fill(PLAINS),seed=floor(hash(v.seed|0)*997),wet=terrain.map(t=>t===SEA?0:1);
 const shore=lines(G,wet,0),coast=new Path2D,outer=new Path2D;for(const c of shore){/* with the land always on the same hand, so that a lake is left open */const pts=c.nodes.map(q=>q.p);if(c.r!==1)pts.reverse();trace(coast,smooth(pts,c.closed,seed,9,1,1),c.closed);trace(outer,smooth(pts,c.closed,seed,4,1,1),c.closed)}
 const g={G,terrain,seed,coast,outer,rivers:rivers(G,v,terrain,seed)};
 /* where there is dry land, to keep trees out of the water */
 const q=16,m=1,M=sheet((G.w+2*m)*q,(G.h+2*m)*q),c=M.getContext('2d',{willReadFrequently:true});c.setTransform(q,0,0,q,m*q,m*q);c.fill(coast);c.globalCompositeOperation='destination-out';c.lineCap='round';for(const r of g.rivers)for(const [x,y,w] of r){c.beginPath();c.arc(x,y,w*.5+.05,0,TAU);c.fill()}
 const dry=c.getImageData(0,0,M.width,M.height).data;g.dry=(x,y)=>{const i=floor((x+m)*q),j=floor((y+m)*q);return i>=0&&j>=0&&i<M.width&&j<M.height&&dry[(j*M.width+i)*4+3]>127};g.inland=(x,y,r)=>g.dry(x,y)&&g.dry(x-r,y)&&g.dry(x+r,y)&&g.dry(x,y-r)&&g.dry(x,y+r);
 g.kind=(x,y)=>{const c=G.at(x+noise(x*1.7,y*1.7,seed+20)*.22,y+noise(x*1.7+30,y*1.7,seed+21)*.22);return c<0?SEA:terrain[c]};
 paintGround(g,v);g.glyphs=new Map;return g}

/* Rivers run along the sides of parcels. From the mouth up, every stretch knows how far it is from the spring, and so how wide it is. */
function rivers(G,v,terrain,seed){const nodes=new Map,node=p=>{const k=G.name(p);let q=nodes.get(k);if(!q)nodes.set(k,q={k,p,to:[],sea:null});return q};if(!v.rivers?.length)return [];
 v.rivers.forEach((m,c)=>{for(let i=0;i<G.sides;i++){const n=G.across(c,i);if(!(m>>i&1)||n>=0&&n<c)continue;const a=node(G.corner(c,i)),b=node(G.corner(c,i+1));a.to.push(b);b.to.push(a)}});
 if(!nodes.size)return [];
 for(let c=0;c<G.N;c++)if(terrain[c]===SEA)for(let i=0;i<G.sides;i++){const q=nodes.get(G.name(G.corner(c,i)));if(q)q.sea=[G.X[c],G.Y[c]]}
 /* a mouth is where a loose end meets the sea; failing that, any end at the edge will do */
 const ends=[...nodes.values()].filter(q=>q.to.length===1),mouths=ends.filter(q=>q.sea),seen=new Set,out=[];
 for(const mouth of [...mouths,...ends,...nodes.values()]){if(seen.has(mouth))continue;const up=new Map,order=[],stack=[mouth];seen.add(mouth);while(stack.length){const q=stack.pop();order.push(q);for(const p of q.to)if(!seen.has(p)){seen.add(p);up.set(p,q);stack.push(p)}}
  const flow=new Map;for(const q of [...order].reverse()){flow.set(q,(flow.get(q)||0)+1);const d=up.get(q);if(d)flow.set(d,(flow.get(d)||0)+flow.get(q))}
  for(const spring of order.filter(q=>q.to.length===1&&q!==mouth||order.length===1)){const run=[];for(let q=spring;q;q=up.get(q))run.push(q);if(run.length<2)continue;run.reverse();
   const pts=smooth(run.map(q=>q.p),false,seed),wide=run.map(q=>.035+.115*sqrt(min(1,flow.get(q)/22))),n=pts.length-1,w=pts.map((_,i)=>{const t=i/n*(run.length-1),a=floor(t);return mix(wide[a],wide[min(a+1,wide.length-1)],t-a)*(i>n-8?(n-i)/9+.12:1)});
   const course=pts.map((p,i)=>[p[0],p[1],w[i]]);
   /* out through the shore, wider as it goes */
   if(mouth.sea){const [x,y]=pts[0],dx=mouth.sea[0]-x,dy=mouth.sea[1]-y,far=hypot(dx,dy)||1;for(let k=1;k<=5;k++)course.unshift([x+dx/far*k*.055,y+dy/far*k*.055,w[0]*(1+k*.16)])}
   course.reverse();course.sea=!!mouth.sea;out.push(course)}}
 return out}
/* A ribbon along a course, as wide as each point says. */
function ribbon(run,extra=0,times=1){const path=new Path2D,n=run.length,side=s=>run.map(([x,y,w],i)=>{const a=run[max(0,i-1)],b=run[min(n-1,i+1)],d=hypot(b[0]-a[0],b[1]-a[1])||1,h=(w*times/2+extra)*s;return [x-(b[1]-a[1])/d*h,y+(b[0]-a[0])/d*h]});const pts=[...side(1),...side(-1).reverse()];path.moveTo(...pts[0]);for(const p of pts)path.lineTo(...p);path.closePath();return path}

/* The ground as a wash: each kind of land in its own tone, running into the next, mottled, and shaded where it rises. The green
   of a good season is kept apart, to be laid over it in its time. */
const TONES=[null,[178,190,134],[208,190,136],[203,188,160],[239,213,154]],RISE=[.05,.14,.5,1.05,.12,0];
function paintGround(g,v){const {G,terrain,seed}=g,q=G.S>22?11:14,m=.7,w=ceil((G.w+2*m)*q),h=ceil((G.h+2*m)*q),top=max(...v.land||[1]),steppe=new Set(v.steppe||[]),tone=terrain.map((t,c)=>{const f=(v.land?.[c]??1)/top;return t===PLAINS?steppe.has(c)?[229,207,144]:[mix(218,160,f),mix(208,196,f),mix(136,102,f)]:TONES[t]});
 const high=new Float32Array(w*h),rgb=new Float32Array(w*h*3),lush=new Float32Array(w*h);
 for(let j=0;j<h;j++)for(let i=0;i<w;i++){const x0=i/q-m,y0=j/q-m,x=x0+noise(x0*1.6,y0*1.6,seed+20)*.2+noise(x0*5,y0*5,seed+22)*.06,y=y0+noise(x0*1.6+30,y0*1.6,seed+21)*.2+noise(x0*5+30,y0*5,seed+23)*.06,k=j*w+i;
  let c=G.at(x,y);if(c<0)c=G.at(clamp(x,.5,G.w-.6),clamp(y,.5,G.h-.5));if(c<0)continue;let all=0,r=0,gg=0,b=0,up=0,any=0,l=0;
  for(let s=-1;s<G.sides;s++){const n=s<0?c:G.across(c,s);if(n<0)continue;const d=(x-G.X[n])**2+(y-G.Y[n])**2,a=Math.exp(-d*9);any+=a;up+=a*RISE[terrain[n]];const t=tone[n];if(!t)continue;all+=a;r+=a*t[0];gg+=a*t[1];b+=a*t[2];if(terrain[n]===PLAINS)l+=a*(steppe.has(n)?.45:(v.land?.[n]??1)/top)}
  if(!all){rgb.set([232,216,176],k*3);continue}rgb[k*3]=r/all;rgb[k*3+1]=gg/all;rgb[k*3+2]=b/all;lush[k]=l/all;up/=any;const ridge=1-abs(noise(x0*2.6,y0*2.6,seed+24));high[k]=up*(.55+.6*ridge*ridge)+.05*noise(x0*3,y0*3,seed+25)}
 const A=sheet(w,h),B=sheet(w,h),a=A.getContext('2d'),b=B.getContext('2d'),im=a.createImageData(w,h),green=b.createImageData(w,h);
 for(let j=0;j<h;j++)for(let i=0;i<w;i++){const k=j*w+i,e=min(i+1,w-1)-k%w,s=j<h-1?w:0,up=(high[k+e]-high[k-(i?1:0)])+(high[k+s]-high[k-(j?w:0)]),blot=noise(i/q*.8,j/q*.8,seed+26)*7+noise(i/q*3.1,j/q*3.1,seed+27)*4,light=clamp(up*75,-46,26)+blot;for(let c=0;c<3;c++)im.data[k*4+c]=rgb[k*3+c]+light*(c===2?1.12:1);im.data[k*4+3]=255;green.data.set([178,200,128,lush[k]*200],k*4)}
 a.putImageData(im,0,0);b.putImageData(green,0,0);Object.assign(g,{ground:A,green:B,reach:[-m,-m,w/q,h/q]})}

/* ---- Paper ---- */
let grain=null,stain=null;
function paper(){if(grain)return;grain=sheet(256,256);const c=grain.getContext('2d'),im=c.createImageData(256,256);for(let k=0;k<65536;k++){const x=k%256,y=k>>8,v=252-rnd(k,1)*13-rnd(k>>1,y>>1)*7;im.data.set([v+3,v,v-6,255],k*4)}c.putImageData(im,0,0);
 c.lineWidth=.7;for(let i=0;i<70;i++){const x=rnd(i,2)*256,y=rnd(i,3)*256,a=rnd(i,4)*TAU,l=5+rnd(i,5)*14;c.strokeStyle=i%3?'rgba(120,86,44,.10)':'rgba(255,252,238,.35)';c.beginPath();c.moveTo(x,y);c.quadraticCurveTo(x+cos(a)*l*.5+2,y+sin(a)*l*.5-2,x+cos(a+.4)*l,y+sin(a+.4)*l);c.stroke()}
 stain=sheet(160,160);const d=stain.getContext('2d'),sm=d.createImageData(160,160);for(let k=0;k<25600;k++){const x=k%160/160,y=floor(k/160)/160,n=.5+.5*(noise(x*4,y*4,90)*.6+noise(x*9,y*9,91)*.3+noise(x*21,y*21,92)*.15),edge=max(abs(x-.5),abs(y-.5))*2;sm.data.set([126,84,38,clamp((n-.55)*60+max(0,edge-.76)*90,0,80)],k*4)}d.putImageData(sm,0,0)}

/* A stroke of the pen that swells and thins. */
function pen(c,pts,w0,w1,w2=w0){const n=pts.length;c.beginPath();const side=s=>{for(let k=0;k<n;k++){const i=s>0?k:n-1-k,a=pts[max(0,i-1)],b=pts[min(n-1,i+1)],d=hypot(b[0]-a[0],b[1]-a[1])||1,t=i/(n-1),w=(t<.5?mix(w0,w1,t*2):mix(w1,w2,t*2-1))/2*s;c.lineTo(pts[i][0]-(b[1]-a[1])/d*w,pts[i][1]+(b[0]-a[0])/d*w)}};side(1);side(-1);c.closePath();c.fill()}
const shape=(c,pts)=>{c.beginPath();for(const [x,y] of pts)c.lineTo(x,y);c.closePath()};

/* ---- What stands on the land ---- */

/* A peak: a jagged ridge, its lee side in shade and hatched, snow where it is high, fading out at the foot. */
function peak(c,x,y,w,h,k,px){const n=7,edge=(side,seed)=>Array.from({length:n+1},(_,i)=>{const t=i/n,j=i&&i<n?(rnd(seed,i)-.5):0;return [x+side*w*.5*(t**.86)+j*w*.07,y-h*(1-t)+j*h*.10]}),l=edge(-1,k),r=edge(1,k+7),spine=Array.from({length:6},(_,i)=>{const t=i/5;return [x+w*(.02+.13*t)+(i&&i<5?(i%2?1:-1)*w*(.045+.03*rnd(k,i+20)):0),y-h*(1-t*.98)]});
 const wash=(a,b)=>{const f=c.createLinearGradient(0,y-h,0,y);f.addColorStop(0,a);f.addColorStop(.6,a);f.addColorStop(1,b);return f};
 shape(c,[...l].reverse().concat(r.slice(1)));c.fillStyle=wash('#e6d8bb','rgba(222,206,172,.12)');c.fill();
 shape(c,[...spine,...[...r].reverse()]);c.fillStyle=wash('#a08f79','rgba(150,132,106,.12)');c.fill();
 /* snow */
 const t=.34+.1*rnd(k,40),cap=[[x,y-h]];for(let i=1;i<=2;i++)cap.push(r[i]);cap.push([x+w*.13,y-h*(1-t*.9)],[x+w*.06,y-h*(1-t*1.35)],[x,y-h*(1-t*.85)],[x-w*.07,y-h*(1-t*1.2)],[x-w*.13,y-h*(1-t*.75)]);cap.push(l[2],l[1]);shape(c,cap);c.fillStyle='rgba(255,252,243,.92)';c.fill();
 c.fillStyle=INK;const lw=max(px*.55,w*.011);
 for(let i=0;i<9;i++){const q=.16+i*.09,a=spine[min(5,floor(q*5))],sx=x+w*(.02+.13*q)+w*.03,sy=y-h*(1-q),l=min(1-q,.34)*(.7+.4*rnd(k,i+50));if(l>.05)pen(c,[[sx,sy],[sx+w*.21*l*1.1,sy+h*.42*l],[sx+w*.42*l*1.1,sy+h*.92*l]],lw*.9,lw*1.15,0)}
 for(let i=0;i<3;i++){const q=.42+i*.16+rnd(k,i+60)*.06,sx=x-w*.5*q*.55,sy=y-h*(1-q);pen(c,[[sx,sy],[sx-w*.05,sy+h*.1],[sx-w*.09,sy+h*.17]],lw*.8,lw*.7,0)}
 pen(c,spine,lw*1.4,lw,0);pen(c,l,lw*2,lw*1.6,lw*.5);pen(c,r,lw*2.4,lw*2.9,lw*.7)}
/* A rounded hill, hatched down its lee side. */
function hill(c,x,y,w,h,k,px){const pts=Array.from({length:13},(_,i)=>{const t=i/12;return [x+(t-.5)*w,y-h*sin(PI*(t*.94+.03))**.8*(1+(t-.5)*.18)+(rnd(k,i)-.5)*h*.05]}),f=c.createLinearGradient(x-w/2,y-h,x+w*.3,y);f.addColorStop(0,'rgba(226,213,160,.95)');f.addColorStop(.55,'rgba(196,180,122,.85)');f.addColorStop(1,'rgba(176,158,106,0)');shape(c,pts);c.fillStyle=f;c.fill();c.fillStyle='#4c3a22';const lw=max(px*.5,w*.013);
 for(let i=0;i<6;i++){const t=.56+i*.065,[a,b]=pts[round(t*12)],l=h*(.62-.07*i)*(.8+.3*rnd(k,i+30));pen(c,[[a,b+h*.05],[a+w*.035,b+l*.5],[a+w*.045,b+l]],lw*.9,lw*.8,0)}pen(c,pts,lw*.5,lw*2.1,lw*.6)}
/* Trees, to be stamped by the hundred: broad ones and firs. */
function tree(c,x,y,r,k,px){const lw=max(px*.5,r*.09);c.fillStyle='rgba(60,50,20,.20)';c.beginPath();c.ellipse(x+r*.35,y+r*.12,r*.95,r*.3,0,0,TAU);c.fill();c.strokeStyle='#3b2c18';c.lineWidth=lw*1.5;c.beginPath();c.moveTo(x,y+r*.12);c.lineTo(x,y-r*.6);c.stroke();c.lineWidth=lw;c.lineJoin='round';
 if(k%8<5){const tone=['#7f9a57','#8da563','#6f8d50','#97a860','#86985a'][k%5],blobs=[[-.52,-.75,.5],[.5,-.72,.5],[0,-1.25,.62],[-.05,-.72,.55]];c.beginPath();for(const [a,b,q] of blobs){c.moveTo(x+(a+q)*r,y+b*r);c.arc(x+a*r,y+b*r,q*r,0,TAU)}c.strokeStyle='#34401f';c.lineWidth=lw*2;c.stroke();c.fillStyle=tone;c.fill();c.fillStyle='rgba(40,58,24,.30)';c.beginPath();c.ellipse(x+r*.38,y-r*.7,r*.52,r*.62,.3,0,TAU);c.fill();c.fillStyle='rgba(240,238,180,.30)';c.beginPath();c.arc(x-r*.28,y-r*1.32,r*.3,0,TAU);c.fill()}
 else{c.beginPath();c.moveTo(x,y-r*2.15);for(const [a,b] of [[.42,-1.42],[.24,-1.4],[.64,-.8],[.36,-.8],[.82,-.12],[-.82,-.12],[-.36,-.8],[-.64,-.8],[-.24,-1.4],[-.42,-1.42]])c.lineTo(x+a*r,y+b*r);c.closePath();c.fillStyle=k%8<7?'#64835a':'#587650';c.fill();c.strokeStyle='#2b3a22';c.stroke();c.fillStyle='rgba(24,40,24,.34)';c.beginPath();c.moveTo(x,y-r*2.1);c.lineTo(x+r*.82,y-r*.12);c.lineTo(x+r*.08,y-r*.12);c.closePath();c.fill()}}
/* A dune: a long crest with its slip side hatched and stippled. */
function dune(c,x,y,w,k,px){const lw=max(px*.5,w*.013),pts=Array.from({length:11},(_,i)=>{const t=i/10;return [x+(t-.5)*w,y-w*.15*sin(PI*t)**1.3+w*.04*sin(t*5+k)]});c.fillStyle='rgba(255,240,196,.5)';shape(c,[...pts,[x+w*.2,y+w*.1],[x-w*.2,y+w*.08]]);c.fill();c.fillStyle='#8f6a34';pen(c,pts,lw*.4,lw*1.8,lw*.4);for(let i=0;i<8;i++){const [a,b]=pts[2+(i*7/8|0)],s=i*.11*w/3;pen(c,[[a+s*.2,b+w*.025],[a+w*.05+s*.2,b+w*(.07+.03*rnd(k,i))],[a+w*.10+s*.2,b+w*(.10+.05*rnd(k,i+9))]],lw*.7,lw*.6,0)}}
const tuft=(c,x,y,r,k,px)=>{const lw=max(px*.5,r*.14);for(let i=-1;i<2;i++)pen(c,[[x+i*r*.22,y],[x+i*r*.4,y-r*.6],[x+i*r*(.8+.2*rnd(k,i+3)),y-r*(1.2-.3*abs(i))]],lw,lw*.8,0)};

/* Where all of that stands, for as large as a parcel is on the screen: when it is small, trees are fewer and larger. Kept in the order it is drawn in, the far ones first. */
function growth(g,css){const r=[.062,.075,.095,.12,.15].find(r=>r*css>=3.1)||.18;if(g.glyphs.has(r))return g.glyphs.get(r);const {G,terrain,seed}=g,all=[];
 for(let c=0;c<G.N;c++){const x=G.X[c],y=G.Y[c],t=terrain[c],near=k=>{let n=0;for(let i=0;i<G.sides;i++)n+=terrain[G.across(c,i)]===k;return n};
  if(t===MOUNTAIN){const wild=near(MOUNTAIN);for(const [i,[dx,dy,w,h]] of [[.26,-.10,.52,.46],[-.24,-.02,.62,.62],[.1,.24,.66,.55+.05*wild]].entries()){const w1=w*(.9+.25*rnd(c,i+3));let a=x+dx+(rnd(c,i)-.5)*.14;const b=y+dy+(rnd(c,i+6)-.5)*.08;if(g.dry(a-w1*.35,b)&&g.dry(a+w1*.35,b))all.push(['peak',a,b,w1,h*(.88+.3*rnd(c,i+9)),c*13+i])}}
  if(t===HILLS)for(const [i,[dx,dy,w]] of [[.2,-.14,.42],[-.2,.02,.5],[.16,.25,.46]].entries()){const w1=w*(.85+.3*rnd(c,i+3)),a=x+dx+(rnd(c,i)-.5)*.16,b=y+dy+(rnd(c,i+6)-.5)*.1;if(g.dry(a-w1*.45,b)&&g.dry(a+w1*.45,b))all.push(['hill',a,b,w1,w1*.44,c*17+i])}
  if(t===DESERT){for(const [i,[dx,dy,w]] of [[-.12,-.18,.5],[.16,.1,.56],[-.2,.3,.36]].entries()){const a=x+dx+(rnd(c,i)-.5)*.2,b=y+dy+(rnd(c,i+5)-.5)*.12,w1=w*(.8+.35*rnd(c,i+8));if(g.inland(a,b,w1*.42))all.push(['dune',a,b,w1,0,c*19+i])}for(let i=0;i<12;i++){const a=x+(rnd(c,i+20)-.5)*1.05,b=y+(rnd(c,i+40)-.5)*1.05;if(g.inland(a,b,.03))all.push(['dot',a,b,.011,0,i])}}}
 /* woods on a lattice of their own, so that they run on from parcel to parcel */
 const step=r*1.72,firs=(x,y)=>noise(x*.7,y*.7,seed+30)>.12;
 for(let j=0;j*step*.62<G.h+1;j++)for(let i=0;i*step<G.w+1;i++){const x=(i+(j%2)*.5+(rnd(i,j)-.5)*.62)*step-.5,y=(j+(rnd(j,i+99)-.5)*.6)*step*.62-.3;if(g.kind(x,y)!==FOREST||!g.inland(x,y,r*.8)||rnd(i*3,j*5)<.07)continue;const k=floor(rnd(i,j+500)*5);all.push(['tree',x,y,r*(.86+.3*rnd(i+7,j)),0,firs(x,y)?5+k%3:k])}
 /* the odd tree and tufts of grass on open ground */
 const s=.31;for(let j=0;j*s<G.h;j++)for(let i=0;i*s<G.w;i++){const x=(i+rnd(i,j+60))*s,y=(j+rnd(j,i+61))*s,t=g.kind(x,y),c=G.at(x,y);if(t!==PLAINS||c<0||!g.inland(x,y,.09))continue;const q=rnd(i+9,j+62);if(q<.05)all.push(['tree',x,y,r*.92,0,floor(q*100)]);else if(q<(g.steppe?.has(c)?.75:.3))all.push(['tuft',x,y,.05,0,i*7+j])}
 all.sort((a,b)=>a[2]-b[2]);g.glyphs.set(r,all);return all}

/* ---- The sheets ---- */

const DEEP='#4f94bd',BANDS=[[1.12,'#5a9ec4','#4a8cb4'],[.8,'#67aacb','#5499bd'],[.53,'#7ab9d2','#62a5c4'],[.31,'#97cddb','#74b3cc'],[.14,'#c4e4e0','#8fc4d2']];
/* The land itself, as it is at this distance: the sea in rings, the ground, its rivers and all that stands on it. */
function layGround(st,show){const {W,H,k,ox,oy,g,px}=st,B=st.base=st.base?.width===W&&st.base.height===H?st.base:sheet(W,H),c=B.getContext('2d'),u=k,css=u/px,world=()=>c.setTransform(k,0,0,k,ox,oy),X=x=>x*k+ox,Y=y=>y*k+oy;paper();
 c.setTransform(1,0,0,1,0,0);c.globalAlpha=1;c.globalCompositeOperation='source-over';c.fillStyle=DEEP;c.fillRect(0,0,W,H);
 world();c.lineJoin=c.lineCap='round';for(const [d,fill,line] of BANDS){if(d*css>4){c.strokeStyle=line;c.lineWidth=2*d+max(px*.9,st.s*.016)/k;c.stroke(g.outer)}c.strokeStyle=fill;c.lineWidth=2*d;c.stroke(g.outer)}
 /* waves, where the sea is open */
 c.setTransform(1,0,0,1,0,0);c.fillStyle='#a5d3e4';const s=max(.62,13/css);for(let j=floor(-oy/k/s)-1;j*s*k+oy<H+u;j++)for(let i=floor(-ox/k/s)-1;i*s*k+ox<W+u;i++){const x=(i+.5*(j&1)+(rnd(i,j+70)-.5)*.5)*s,y=(j+(rnd(j,i+71)-.5)*.5)*s;if(rnd(i+5,j+72)<.4||[[0,0],[.55,0],[-.55,0],[0,.5],[0,-.5]].some(([a,b])=>g.dry(x+a,y+b)))continue;const l=max(4.5*px,u*.13),a=X(x),b=Y(y);pen(c,[[a-l,b],[a-l*.6,b-l*.26],[a-l*.15,b-l*.02],[a+l*.25,b-l*.28],[a+l*.75,b],[a+l,b-l*.1]],0,max(px*.8,l*.13),0)}
 if(st.rose)rose(c,X(st.rose[0]),Y(st.rose[1]),st.rose[2]*k,px);
 /* the land over a dark edge that is heavier to the south and east */
 world();c.strokeStyle='rgba(51,60,58,.35)';c.save();c.translate(.022,.03);c.lineWidth=max(3*px,st.s*.05)/k;c.stroke(g.coast);c.restore();
 c.fillStyle=PAPER;c.fill(g.coast);if(show.terrain){c.save();c.clip(g.coast);c.imageSmoothingEnabled=true;c.imageSmoothingQuality='high';c.drawImage(g.ground,...g.reach);c.restore()}
 c.strokeStyle=INK;c.lineWidth=max(1.25*px,st.s*.026)/k;c.stroke(g.coast);
 c.save();c.clip(g.coast);for(const r of g.rivers){c.fillStyle='#2f6f9e';c.fill(ribbon(r,max(.75*px,st.s*.014)/k))}for(const r of g.rivers){c.fillStyle='#5fa6cc';c.fill(ribbon(r));c.fillStyle='rgba(226,238,226,.55)';c.fill(ribbon(r.slice(4,-4),0,.34))}c.restore();
 /* where a river meets the sea nothing lies across it: its water runs out into the shallows */
 for(const r of g.rivers)if(r.sea)for(const [i,a] of [[-3,.9],[-5,1]]){const [x,y,w]=r.at(i),q=w*(i===-3?1.5:.95),f=c.createRadialGradient(x,y,q*.35,x,y,q);f.addColorStop(0,`rgba(95,166,204,${a})`);f.addColorStop(1,'rgba(95,166,204,0)');c.fillStyle=f;c.fillRect(x-q,y-q,2*q,2*q)}
 c.setTransform(1,0,0,1,0,0);if(show.terrain){const all=growth(g,css),stamps=new Map,stamp=(k,r)=>{const q=round(r*u*2)/2,id=k+'/'+q;let s=stamps.get(id);if(!s){s=sheet(q*3+4,q*3+4);tree(s.getContext('2d'),q*1.3+2,q*2.4+2,q,k,px);s.q=q;stamps.set(id,s)}return s};
  for(const [kind,x,y,w,h,n] of all){const a=X(x),b=Y(y);if(a<-u||b<-u||a>W+u||b>H+u*1.2)continue;
   if(kind==='tree'){const s=stamp(n,w);c.drawImage(s,round(a-s.q*1.3-2),round(b-s.q*2.4-2))}else if(kind==='peak')peak(c,a,b,w*u,h*u,n,px);else if(kind==='hill')hill(c,a,b,w*u,h*u,n,px);else if(kind==='dune')dune(c,a,b,w*u,n,px);else if(kind==='tuft'){c.fillStyle='rgba(98,98,44,.75)';tuft(c,a,b,w*u,n,px)}else{c.fillStyle='rgba(143,106,52,.7)';c.beginPath();c.arc(a,b,max(px*.6,w*u),0,TAU);c.fill()}}}
 c.globalCompositeOperation='multiply';c.fillStyle=c.createPattern(grain,'repeat');c.fillRect(0,0,W,H);c.globalCompositeOperation='source-over';c.drawImage(stain,0,0,W,H);
 /* the sea alone, to lay over whatever is painted across the shore */
 const S=st.sea=st.sea?.width===W&&st.sea.height===H?st.sea:sheet(W,H),d=S.getContext('2d');d.setTransform(1,0,0,1,0,0);d.globalCompositeOperation='copy';d.drawImage(B,0,0);d.globalCompositeOperation='destination-out';d.setTransform(k,0,0,k,ox,oy);d.fill(g.coast);d.globalCompositeOperation='source-over';d.lineJoin='round';d.strokeStyle=INK;d.lineWidth=max(1.25*px,st.s*.026)/k;d.stroke(g.coast);st.painted=st.greenFor=null}

/* A compass rose for an empty stretch of sea. */
function rose(c,x,y,r,px){c.save();c.translate(x,y);c.lineWidth=max(px*.7,r*.012);c.strokeStyle='#4d6c6c';c.globalAlpha=.8;for(const q of [.62,.68]){c.beginPath();c.arc(0,0,r*q,0,TAU);c.stroke()}
 for(let i=0;i<32;i++){const a=i*TAU/32;c.beginPath();c.moveTo(cos(a)*r*.62,sin(a)*r*.62);c.lineTo(cos(a)*r*.68,sin(a)*r*.68);c.stroke()}
 for(const [n,l,w,off] of [[4,.6,.12,PI/4],[4,.92,.15,0]])for(let i=0;i<n;i++){const a=off+i*TAU/n-PI/2,p=[cos(a)*r*l,sin(a)*r*l];for(const s of [-1,1]){c.beginPath();c.moveTo(0,0);c.lineTo(cos(a+s*PI/4)*r*w,sin(a+s*PI/4)*r*w);c.lineTo(...p);c.closePath();c.fillStyle=s<0?'#f1e6c8':'#54706e';c.fill();c.stroke()}}
 c.globalAlpha=1;c.fillStyle='#3d5b5c';c.font=`600 ${max(9*px,r*.26)}px ${SERIF}`;c.textAlign='center';c.textBaseline='alphabetic';c.fillText('N',0,-r*.98);c.restore()}

/* Who holds what, as outlines: one for each label, with every line shared by those on both sides. At the shore they reach out into the sea, and the shore cuts them off. */
function regions(g,label){const {G,terrain}=g,own=label.map((o,c)=>terrain[c]===SEA?-2:o),chains=lines(G,own,-2),push=new Map;
 for(let c=0;c<G.N;c++)for(let i=0;i<G.sides;i++){const k=G.name(G.corner(c,i));let p=push.get(k);if(!p)push.set(k,p=[0,0,0]);if(terrain[c]!==SEA){p[0]+=G.X[c];p[1]+=G.Y[c];p[2]++}}
 const borders=new Path2D,between=[];for(const c of chains){const wet=c.l===-2||c.r===-2,at=q=>{const [x,y]=q.p,s=push.get(q.k);if(!s||!s[2])return q.p;const dx=x-s[0]/s[2],dy=y-s[1]/s[2],d=hypot(dx,dy);return d<.1?q.p:[x+dx/d*.42,y+dy/d*.42]},touches=q=>q.e.some(e=>e.l===-2||e.r===-2);
  c.pts=smooth(c.nodes.map(q=>wet||touches(q)?at(q):q.p),c.closed,g.seed,wet?2:7,wet?0:1);if(!wet){trace(borders,c.pts,c.closed);between.push(c)}}
 const shapes=new Map;for(const o of new Set(own))if(o!==-2&&o!==-1)shapes.set(o,outline(chains,o));return {shapes,borders,between}}

const godsOf=(v,t)=>v.faiths&&t.gods?.length?t.gods:null;
/* The god a people worships most, and the one to stripe it with. */
const faithOf=(v,t)=>godsOf(v,t)?.[0][0]??(Array.isArray(t.faith)?t.faith[0]:t.faith??null),secondOf=(v,t)=>{const g=godsOf(v,t)?.[1];return g&&g[1]>=STRIPED?g[0]:null};
const beliefs=v=>[...new Set(v.tribes.map(t=>faithOf(v,t)).filter(f=>f!=null))].sort((a,b)=>a-b),speech=v=>[...new Set(v.tribes.map(t=>t.tongue).filter(Boolean))].sort();

/* Colour over the ground, which changes when land changes hands or the season turns: the green of the year, washes, how many live where, drought and borders. The sea goes on last, so that nothing has to keep to the shore. */
function layColour(st,v,o,show){const {W,H,k,ox,oy,g,px,T,s}=st,{G}=g,u=k,L=px>1.4?4:2,green=!show.terrain||!v.season?.length?0:o.fast?.35:round(g.lushness(v)*8)/8,dry=(v.drought||[]).some(d=>d>.05),key=[green,st.held.key,st.picked,JSON.stringify(show),show.politics&&(v.tribes||[]).map(t=>[t.id,st.colour(t),overlord(T,t).id,unbounded(t)]),show.faiths&&v.tribes.map(t=>[faithOf(v,t),secondOf(v,t)]),show.tongues&&v.tribes.map(t=>t.tongue),show.density&&v.tribes.map(t=>(t.camps||[]).map(c=>[c[0],c[1]])),dry&&v.drought].join('|');
 if(st.painted&&st.paintKey===key)return;st.paintKey=key;const D=st.painted=st.colours=st.colours?.width===W&&st.colours.height===H?st.colours:sheet(W,H),c=D.getContext('2d'),world=()=>c.setTransform(k,0,0,k,ox,oy),flat=()=>c.setTransform(1,0,0,1,0,0);
 /* the ground as it is in this season, kept until the season turns */
 if(st.greenFor!==green){st.greenFor=green;const t=st.turf=st.turf?.width===W&&st.turf.height===H?st.turf:sheet(W,H),d=t.getContext('2d');d.setTransform(1,0,0,1,0,0);d.globalAlpha=1;d.globalCompositeOperation='copy';d.drawImage(st.base,0,0);if(green){d.setTransform(k,0,0,k,ox,oy);d.globalCompositeOperation='multiply';d.globalAlpha=green;d.drawImage(g.green,...g.reach)}}
 flat();c.globalAlpha=1;c.globalCompositeOperation='copy';c.drawImage(st.turf,0,0);c.globalCompositeOperation='source-over';
 /* washes, much smaller than the sheet: they are soft */
 if(show.politics||show.faiths||show.tongues){const w=ceil(W/L),h=ceil(H/L),fit=q=>st[q]?.width===w&&st[q].height===h?st[q]:st[q]=sheet(w,h),F=fit('tint').getContext('2d'),M=fit('mask').getContext('2d'),half=x=>x.setTransform(k/L,0,0,k/L,ox/L,oy/L),wash=(r,hue,strength,band,hatch,stripes)=>{for(const x of [F,M]){x.setTransform(1,0,0,1,0,0);x.globalCompositeOperation='source-over';x.globalAlpha=1;x.clearRect(0,0,w,h)}
   half(F);for(const [o,path] of r.shapes){const [col,a]=hue(o);if(!col)continue;F.globalAlpha=a;F.fillStyle=col;F.fill(path)}
   /* stripes of a second colour, across the hatching of the tongues */
   if(stripes)for(const [i,path] of stripes.r.shapes){const col=stripes.hue(i);if(!col)continue;const q=max(6,round(14*px/L)),p=sheet(q,q),d=p.getContext('2d');d.strokeStyle=col;d.lineWidth=q*.3;d.beginPath();for(const n of [-1,0,1]){d.moveTo(n*q-1,-1);d.lineTo(n*q+q+1,q+1)}d.stroke();F.save();F.clip(path);F.setTransform(1,0,0,1,0,0);F.globalAlpha=1;F.fillStyle=F.createPattern(p,'repeat');F.fillRect(0,0,w,h);F.restore()}
   M.fillStyle='#000';if(hatch){const q=max(4,round(9*px/L)),p=sheet(q,q),d=p.getContext('2d');d.lineWidth=q*.42;d.beginPath();for(const i of [-1,0,1]){d.moveTo(i*q-1,q+1);d.lineTo(i*q+q+1,-1)}d.stroke();M.fillStyle=M.createPattern(p,'repeat')}
   M.globalAlpha=strength;M.fillRect(0,0,w,h);M.lineJoin='round';if(band){/* darker towards the edge of the land and of whoever holds it; the shore stays, so its share is kept */const deepen=(x,path,n)=>{for(let i=1;i<=n;i++){x.globalAlpha=(.018+.0085*i*12/n)*12/n;x.lineWidth=2*(.44-.396*i/n)*band*min(1,s/u*1.05);x.stroke(path)}},name='shore'+band,at=[w,h,k,ox,oy].join();if(st[name]?.at!==at){const S=st[name]=sheet(w,h),x=S.getContext('2d');S.at=at;half(x);x.lineJoin='round';deepen(x,g.outer,12)}M.globalAlpha=1;M.drawImage(st[name],0,0);half(M);deepen(M,r.borders,7)}half(M);
   M.globalAlpha=1;M.globalCompositeOperation='destination-out';for(const r of g.rivers)M.fill(ribbon(r));
   F.setTransform(1,0,0,1,0,0);F.globalAlpha=1;F.globalCompositeOperation='destination-in';F.drawImage(st.mask,0,0);
   c.globalCompositeOperation='multiply';c.globalAlpha=.7;c.drawImage(st.tint,0,0,w*L,h*L);c.globalCompositeOperation='source-over';c.globalAlpha=.5;c.drawImage(st.tint,0,0,w*L,h*L);c.globalAlpha=1};
  const byOwner=(name,of)=>{const list=of==='faith'?beliefs(v):speech(v),label=v.owner.map(o=>{const t=T.get(o),x=t?of==='faith'?faithOf(v,t):t.tongue:null;return x==null||x===''?-1:list.indexOf(x)}),key=label.join();if(st[name]?.key!==key)st[name]={key,...regions(g,label)};return st[name]};
  if(show.faiths){const all=beliefs(v),mixed=v.faiths&&[...new Set(v.tribes.map(t=>secondOf(v,t)).filter(f=>f!=null))];let stripes=null;
   if(mixed?.length){const label=v.owner.map(o=>{const t=T.get(o);return t?mixed.indexOf(secondOf(v,t)):-1}),key=label.join();if(st.beside?.key!==key)st.beside={key,...regions(g,label)};stripes={r:st.beside,hue:i=>i<0?null:godColour(v.faiths,mixed[i])}}
   wash(byOwner('faithful','faith'),i=>[v.faiths?i<0?null:godColour(v.faiths,all[i]):WASHES[i%WASHES.length],1],show.politics?.42:.5,.5,false,stripes)}
  if(show.tongues)wash(byOwner('spoken','tongue'),i=>[WASHES[(i+5)%WASHES.length],1],show.faiths||show.politics?.55:.42,0,show.faiths||show.politics);
  if(show.politics)wash(st.held,o=>{const t=T.get(o);if(!t)return [null,0];const top=overlord(T,t);return [st.colour(top),(top===t?1:FAINT)*(st.picked==null||st.picked===o||st.picked===top.id?1:.3)]},show.faiths||show.tongues?.04:st.picked==null?.24:.3,1)}
 if(show.density)crowds(st,v,c);
 /* a drought bakes the ground */
 if(dry){world();for(let n=0;n<G.N;n++)if(v.drought[n]>.05&&g.terrain[n]!==SEA){const f=c.createRadialGradient(G.X[n],G.Y[n],.1,G.X[n],G.Y[n],.82);f.addColorStop(0,`rgba(176,88,30,${min(.62,v.drought[n]*.85).toFixed(2)})`);f.addColorStop(1,'rgba(176,88,30,0)');c.fillStyle=f;c.fillRect(G.X[n]-.85,G.Y[n]-.85,1.7,1.7)}flat()}
 /* a people that pays another has a dotted border all round, and everyone else a line, once there is somebody to draw one */
 if(show.politics){world();c.lineJoin=c.lineCap='round';const line=new Path2D,dots=new Path2D,pays=o=>{const t=T.get(o);return !!t&&overlord(T,t)!==t},early=o=>{const t=T.get(o);return !t||unbounded(t)},bounds=new Path2D;for(const b of st.held.between){const dotted=pays(b.r)||pays(b.l);if(!dotted&&early(b.r)&&early(b.l))continue;for(const p of [bounds,dotted?dots:line])trace(p,b.pts,b.closed)}
  const run=(p,w,col,dash=[])=>{c.setLineDash(dash.map(x=>x/k));c.lineWidth=w/k;c.strokeStyle=col;c.stroke(p)};run(bounds,max(3.2*px,s*.066),'rgba(248,237,211,.34)');run(line,max(1.5*px,s*.029),'rgba(51,30,20,.92)');run(dots,max(2.4*px,s*.046),'rgba(51,30,20,.92)',[0,max(5.4*px,s*.105)]);c.setLineDash([]);flat()}
 else for(const r of [show.faiths&&st.faithful,show.tongues&&st.spoken])if(r){world();c.lineJoin=c.lineCap='round';c.lineWidth=max(px,s*.02)/k;c.strokeStyle='rgba(51,30,20,.6)';c.setLineDash([max(4*px,s*.08)/k,max(3*px,s*.06)/k]);c.stroke(r.borders);c.setLineDash([]);flat()}
 c.drawImage(st.sea,0,0)}
/* What changes from month to month: fields, roads, works, what is held sacred, what lies in the ground and what the land suffers. */
function layLand(st,v,o,show){layColour(st,v,o,show);const {W,H,k,ox,oy,g,px,s}=st,{G}=g,D=st.sheet=st.sheet?.width===W&&st.sheet.height===H?st.sheet:sheet(W,H),c=D.getContext('2d'),u=k,X=n=>G.X[n]*k+ox,Y=n=>G.Y[n]*k+oy,seen=n=>X(n)>-u&&Y(n)>-u&&X(n)<W+u&&Y(n)<H+u;
 c.setTransform(1,0,0,1,0,0);c.globalAlpha=1;c.globalCompositeOperation='copy';c.drawImage(st.painted,0,0);c.globalCompositeOperation='source-over';
 if(v.plots)fields(st,v,c);
 if(show.trade&&v.roads?.length)roads(st,v,c);
 for(const n of G.hex&&v.bridges?v.bridges.keys():[])if(v.bridges[n]&&seen(n))for(let i=0;i<6;i++){const m=G.across(n,i);if(v.bridges[n]>>i&1&&m>n&&show.trade)bridge(c,...spot(st,n,i),atan2(Y(m)-Y(n),X(m)-X(n)),s,px)}
 for(const n of G.hex&&v.mills?v.mills.keys():[])if(v.mills[n]>=1&&seen(n)){const i=[0,1,2,3,4,5].find(i=>v.rivers[n]>>i&1);if(i!=null){const [a,b]=spot(st,n,i);mill(c,mix(a,X(n),.24),mix(b,Y(n),.24),s,px,a<X(n))}}
 for(const n of v.aqueducts||[])if(seen(n))arches(c,X(n)-s*.42,Y(n)+s*.33,s,px);
 const faint=n=>st.picked!=null&&v.owner[n]!==st.picked?.4:1;
 for(const n of v.groves||[])if(seen(n)){c.globalAlpha=faint(n);grove(c,X(n),Y(n),s,px)}
 for(const [n,pct] of v.monuments||[])if(seen(n)){c.globalAlpha=faint(n);stones(c,X(n)-s*.3,Y(n)-s*.2,s,pct>=100,px)}
 /* each kind has its own side of the parcel, clear of the town, the standing stones and the aqueduct */
 for(const [n,kind,pct,done] of v.works||[])if(seen(n)){const [a,b]=WORKAT[kind],q=max(u,s*.8);c.globalAlpha=faint(n);work(c,X(n)+q*a,Y(n)+q*b,s,px,kind,pct,done)}
 c.globalAlpha=1;ruin(st,v,c);
 const tiny=u/px<17;for(const m of v.mines||[])if(seen(m[0])&&!(tiny&&!m[2]&&!m[3])){c.globalAlpha=faint(m[0])*(m[3]?.75:1);ore(c,X(m[0])+max(u,s*.8)*.3,Y(m[0])-max(u,s*.8)*.24,s,m,px)}
 c.globalAlpha=1;for(const h of v.hideouts||[])if(seen(h[3])){c.globalAlpha=st.picked!=null&&st.picked!==h[0]?.4:1;den(c,X(h[3])-max(u,s*.8)*.28,Y(h[3])+max(u,s*.8)*.24,s,px)}
 c.globalAlpha=1}
/* The middle of the side a river runs along, on the river as it is drawn. */
function spot(st,n,i){const {g,k,ox,oy}=st,{G}=g,a=G.corner(n,i),b=G.corner(n,i+1);let x=(a[0]+b[0])/2,y=(a[1]+b[1])/2,near=1e9,p=[x,y];for(const r of g.rivers)for(const q of r){const d=(q[0]-x)**2+(q[1]-y)**2;if(d<near){near=d;p=q}}return near<.12?[p[0]*k+ox,p[1]*k+oy]:[x*k+ox,y*k+oy]}

/* How many live where: a red glow, and a dot for every two people. */
function crowds(st,v,c){const {g,k,ox,oy,px,s}=st,{G}=g,n=new Float64Array(G.N);for(const t of v.tribes)for(const q of t.camps||[])n[q[0]]+=q[1];c.save();c.setTransform(k,0,0,k,ox,oy);c.fillStyle='rgba(243,230,198,.42)';c.fillRect(-1,-1,G.w+2,G.h+2);
 for(let i=0;i<G.N;i++)if(n[i]){const r=.62+.19*sqrt(n[i]/12),a=min(.8,.2+.075*sqrt(n[i])),f=c.createRadialGradient(G.X[i],G.Y[i],0,G.X[i],G.Y[i],r);f.addColorStop(0,`rgba(158,36,22,${a})`);f.addColorStop(.5,`rgba(196,82,36,${a*.55})`);f.addColorStop(1,'rgba(214,126,52,0)');c.fillStyle=f;c.fillRect(G.X[i]-r,G.Y[i]-r,2*r,2*r)}
 c.setTransform(1,0,0,1,0,0);c.fillStyle='rgba(92,16,10,.85)';for(let i=0;i<G.N;i++)for(let j=0;j<n[i]/2;j++){const a=rnd(i,j+80)*TAU,d=sqrt(rnd(i,j+81))*(.42+.02*min(18,n[i]/8));let x=G.X[i]+cos(a)*d,y=G.Y[i]+sin(a)*d*.95;if(!g.dry(x,y)){x=mix(G.X[i],x,.5);y=mix(G.Y[i],y,.5)}c.beginPath();c.arc(x*k+ox,y*k+oy,max(.9*px,s*.016),0,TAU);c.fill()}c.restore()}

/* Fields: strips of tilled ground round the houses, a patch for every few plots. */
function fields(st,v,c){const {g,k,ox,oy,px}=st,{G}=g,u=k,q=max(k,15*px),w=q*.2,h=q*.125,patch=[0,1,2,3,4,5].map(i=>{const p=sheet(w*1.5,w*1.5),d=p.getContext('2d'),t=(rnd(i,90)-.5)*.7;d.translate(p.width/2,p.height/2);d.rotate(t);d.transform(1,0,-.28,1,0,0);d.fillStyle=['#dfbc5a','#b9a552','#e6cb74','#a98a4c','#cfae4e','#9da75a'][i];d.strokeStyle='#6f5122';d.lineWidth=max(.6*px,q*.011);d.beginPath();d.rect(-w/2,-h/2,w,h);d.fill();d.stroke();d.lineWidth=max(.5*px,q*.009);d.globalAlpha=.6;d.beginPath();for(let j=1;j<4;j++){d.moveTo(-w/2,-h/2+j*h/4);d.lineTo(w/2,-h/2+j*h/4)}d.stroke();return p});
 for(let n=0;n<G.N;n++){const many=min(12,ceil((v.plots[n]||0)/4)),X=G.X[n]*k+ox,Y=G.Y[n]*k+oy;if(!many||X<-u||Y<-u||X>st.W+u||Y>st.H+u)continue;const from=rnd(n,91)*12|0,spots=[];for(let i=0;i<many;i++){const a=((from+i*5)%12+.3*rnd(n,i+92))*TAU/12;let d=.385+.05*rnd(n,i+110);while(d>.16&&!g.inland(G.X[n]+cos(a)*d,G.Y[n]+sin(a)*d*.92,.07))d-=.05;spots.push([X+cos(a)*d*u,Y+sin(a)*d*.92*u,rnd(n,i+130)*6|0])}
  spots.sort((a,b)=>a[1]-b[1]);for(const [x,y,i] of spots)c.drawImage(patch[i],round(x-patch[i].width/2),round(y-patch[i].height/2))}}

/* Paths worn between neighbouring parcels: dashed tracks, roads between two lines, and paved ones with their stones. Where three run close together the least worn is left out, so that they read as ways and not as a web. */
function roads(st,v,c){const {g,k,ox,oy,px}=st,{G}=g,u=k,s=st.s*.92,kind=new Map(v.roads.map(r=>[r[0],r])),near=n=>Array.from({length:G.sides},(_,i)=>G.across(n,i)).filter(m=>kind.has(m)),link=(a,b)=>min(kind.get(a)[2]??1,kind.get(b)[2]??1)+rnd(a+b,a*b%977)*1e-4,at=n=>{const q=st.at.has(n)?.06:.42;return [(G.X[n]+(rnd(n,141)-.5)*q)*k+ox,(G.Y[n]+(rnd(n,142)-.5)*q)*k+oy]};
 const mean=(a,b)=>[(a[0]+b[0])/2,(a[1]+b[1])/2],mid=(a,b)=>{const A=at(a),B=at(b);return [(A[0]+B[0])/2,(A[1]+B[1])/2]},ways=[new Path2D,new Path2D,new Path2D];
 for(const n of kind.keys()){const all=near(n).filter(m=>!near(n).some(x=>x!==m&&near(m).includes(x)&&link(n,x)>link(n,m)&&link(m,x)>link(n,m))),[x,y]=at(n),to=all.map(m=>[mid(n,m),min(kind.get(n)[1],kind.get(m)[1])-1]);
  if(!to.length){const p=ways[kind.get(n)[1]-1],a=rnd(n,140)*PI,q=u*.36;p.moveTo(x-cos(a)*q,y-sin(a)*q*.7);p.quadraticCurveTo(x+u*.06,y+u*.08,x+cos(a)*q,y+sin(a)*q*.7);continue}
  if(to.length===1){const p=ways[to[0][1]];p.moveTo(...to[0][0]);p.lineTo(x,y);continue}
  let best=2,two=[0,1];for(let i=0;i<to.length;i++)for(let j=0;j<i;j++){const [a,b]=[to[i][0],to[j][0]],z=((a[0]-x)*(b[0]-x)+(a[1]-y)*(b[1]-y))/(hypot(a[0]-x,a[1]-y)*hypot(b[0]-x,b[1]-y)||1);if(z<best){best=z;two=[i,j]}}
  const [a,b]=two.map(i=>to[i][0]),p=[x,y],m=mean(mean(a,p),mean(p,b));to.forEach(([e,i])=>{const w=ways[i];w.moveTo(...e);w.quadraticCurveTo(...mean(e,p),...m)})}
 c.lineCap=c.lineJoin='round';const run=(p,w,col,dash=[])=>{c.setLineDash(dash);c.lineWidth=w;c.strokeStyle=col;c.stroke(p)},[track,road,stone]=ways;
 run(track,max(2.4*px,s*.06),'rgba(248,237,211,.55)');run(track,max(1.2*px,s*.028),'#8a4b25',[max(3.4*px,s*.075),max(2.6*px,s*.06)]);
 run(road,max(2.8*px,s*.066),'#6b3516');run(road,max(1.3*px,s*.034),'#dda860');
 run(stone,max(4*px,s*.105),'#3f3a34');run(stone,max(2.4*px,s*.066),'#d9d2c0');c.lineCap='butt';run(stone,max(2.4*px,s*.066),'#8d8676',[max(px*.8,s*.018),max(2.6*px,s*.06)]);c.setLineDash([])}
/* A bridge: a planked deck between two rails, on arches. */
function bridge(c,x,y,a,s,px){const l=max(5.5*px,s*.15),w=max(2.6*px,s*.058);c.save();c.translate(x,y);if(abs(a)>PI/2)a+=PI;c.rotate(a);c.lineWidth=max(.7*px,s*.014);c.strokeStyle=INK;c.lineCap='butt';c.beginPath();c.moveTo(-l,w);c.quadraticCurveTo(0,w-l*.36,l,w);c.lineTo(l,-w);c.quadraticCurveTo(0,-w-l*.36,-l,-w);c.closePath();c.fillStyle='#c89b63';c.fill();c.stroke();c.beginPath();for(let i=-3;i<=3;i++){const t=i/4,b=-l*.18*(1-t*t);c.moveTo(t*l,-w+b);c.lineTo(t*l,w+b)}c.globalAlpha*=.6;c.stroke();c.restore()}
/* A water mill: a small house with its wheel in the river. */
function mill(c,x,y,s,px,left){const r=max(4.2*px,s*.1);c.save();if(left){c.translate(2*x,0);c.scale(-1,1)}house(c,x-r*.7,y-r*.2,r*.95,'#8a5a34',px);c.lineWidth=max(.8*px,r*.15);c.strokeStyle=INK;c.fillStyle='#e9d6ab';c.beginPath();c.arc(x+r*.75,y+r*.1,r*.78,0,TAU);c.fill();c.stroke();c.beginPath();for(let i=0;i<4;i++){const a=i*PI/4+.2;c.moveTo(x+r*.75-cos(a)*r,y+r*.1-sin(a)*r);c.lineTo(x+r*.75+cos(a)*r,y+r*.1+sin(a)*r)}c.lineWidth=max(.6*px,r*.1);c.stroke();c.restore()}
/* An aqueduct: a row of arches striding to the town, water along the top. */
function arches(c,x,y,s,px){const w=max(3.4*px,s*.095),h=w*1.25,n=4;c.lineWidth=max(.6*px,s*.012);c.strokeStyle=INK;c.fillStyle='#d8cfb9';c.beginPath();c.moveTo(x,y-h);c.lineTo(x+n*w,y-h);c.lineTo(x+n*w,y);for(let i=n-1;i>=0;i--){const a=x+i*w;c.lineTo(a+w*.84,y);c.lineTo(a+w*.84,y-h*.42);c.arc(a+w*.5,y-h*.42,w*.34,0,PI,true);c.lineTo(a+w*.16,y)}c.lineTo(x,y);c.closePath();c.fill();c.stroke();c.fillStyle='#5f97a3';c.fillRect(x,y-h-w*.12,n*w,w*.24);c.strokeRect(x,y-h-w*.12,n*w,w*.24)}
/* What the great of a town have built for everybody: 0 baths under a dome, 1 an arena round its sand, 2 a forum, a paved court before a colonnade, 3 a great temple under a gilded gable. One still going up stands as high as it has got, inside its scaffolding; a finished one of which less than half stands is broken off, with its stones lying about. */
const WORKAT=[[.08,.41],[.32,.32],[.37,-.09],[.03,-.41]];
function work(c,x,y,s,px,kind,pct,done){const r=max(4*px,s*.1),base=y+r*.8,fallen=done&&pct<50,paint=col=>{c.fillStyle=fallen?'#a89f8e':col;c.fill();c.stroke()},box=(a,b,w,h,col)=>{c.beginPath();c.rect(x+a*r,y+b*r,w*r,h*r);paint(col)},oval=(b,w,h,col)=>{c.beginPath();c.ellipse(x,y+b*r,w*r,h*r,0,0,TAU);paint(col)};
 c.save();c.lineWidth=max(.7*px,r*.11);c.strokeStyle=INK;c.lineJoin=c.lineCap='round';c.fillStyle='rgba(60,48,24,.22)';c.beginPath();c.ellipse(x+r*.15,base,r*1.5,r*.3,0,0,TAU);c.fill();c.save();
 if(!done){c.beginPath();c.rect(x-r*1.6,base-r*(.45+1.5*min(100,pct)/100),r*3.2,r*3);c.clip()}else if(fallen){shape(c,[[x-r*1.6,y+r*1.5],[x-r*1.6,y-r*.1],[x-r*.8,y-r*.6],[x-r*.35,y+r*.3],[x+r*.15,y-r*.05],[x+r*.6,y+r*.45],[x+r*1.6,y+r*.15],[x+r*1.6,y+r*1.5]]);c.clip()}
 if(kind===0){box(-1.1,-.05,2.2,.85,'#ead7ad');c.beginPath();c.arc(x,y-r*.05,r*.8,PI,TAU);c.closePath();paint('#c4d3cc');box(-.07,-1.1,.14,.25,GOLD);box(-.8,.28,1.6,.32,'#5f97a3')}
 else if(kind===1){oval(.25,1.3,.72,'#b9ad95');oval(-.05,1.3,.72,'#dcd2ba');oval(-.05,.75,.38,'#d9a85c');c.beginPath();for(const a of [-.85,-.3,.3,.85]){c.moveTo(x+a*r,y+r*(.72-.2*a*a));c.lineTo(x+a*r,y+r*(.9-.2*a*a))}c.stroke()}
 else if(kind===2){shape(c,[[x-r*.95,y+r*.15],[x+r*.95,y+r*.15],[x+r*1.35,base],[x-r*1.35,base]]);paint('#d9d2c0');c.beginPath();for(const a of [-.45,.45]){c.moveTo(x+a*r*.95,y+r*.15);c.lineTo(x+a*r*1.3,base)}c.moveTo(x-r*1.13,y+r*.47);c.lineTo(x+r*1.13,y+r*.47);c.stroke();for(const a of [-.95,-.38,.18,.75])box(a,-.6,.2,.75,'#efe6cf');box(-1.05,-.85,2.1,.27,'#b4643c')}
 else{box(-1.3,.55,2.6,.25,'#c9bfa8');for(const a of [-1,-.42,.16,.74])box(a,-.25,.26,.8,'#efe6cf');shape(c,[[x-r*1.25,y-r*.25],[x,y-r*1.1],[x+r*1.25,y-r*.25]]);paint(GOLD)}
 c.restore();
 if(!done){c.beginPath();for(const a of [-1.45,1.45]){c.moveTo(x+a*r,base);c.lineTo(x+a*r,y-r*1.15)}c.moveTo(x-r*1.6,y-r*.75);c.lineTo(x+r*1.6,y-r*.75);c.moveTo(x-r*1.45,base);c.lineTo(x-r*.85,y-r*.75);for(const [w,col] of [[max(2*px,r*.26),PALE],[max(px,r*.13),'#6b3f1c']]){c.lineWidth=w;c.strokeStyle=col;c.stroke()}}
 else if(fallen)for(const [a,b,w] of [[-1.3,.75,.26],[.95,.8,.3],[.45,.95,.2]]){c.beginPath();c.rect(x+a*r,y+b*r,w*r,w*r*.8);c.fillStyle='#cbc3b0';c.fill();c.stroke()}
 c.restore()}
/* A sacred grove: a ring of stones and trees that nobody touches. */
function grove(c,x,y,s,px){c.lineWidth=max(1.2*px,s*.026);c.strokeStyle='rgba(38,92,50,.85)';c.setLineDash([max(2*px,s*.045),max(2.4*px,s*.05)]);c.lineCap='round';c.beginPath();c.ellipse(x,y,s*.43,s*.38,0,0,TAU);c.stroke();c.setLineDash([]);const r=max(2.6*px,s*.062);for(const [dx,dy,k] of [[.26,.2,2],[.36,.27,6],[.24,.33,0],[.14,.29,5]])tree(c,x+dx*s,y+dy*s,r,k,px)}
/* Standing stones: a great trilithon between two smaller ones, capped with gold when whole. */
function stones(c,x,y,s,whole,px){const r=max(4.6*px,s*.115),a=c.globalAlpha;c.lineWidth=max(.7*px,r*.12);c.strokeStyle=INK;c.lineJoin='round';c.fillStyle='rgba(60,48,24,.22)';c.beginPath();c.ellipse(x+r*.15,y+r*.95,r*1.5,r*.3,0,0,TAU);c.fill();if(!whole)c.globalAlpha=a*.72;
 const slab=(dx,w,h,col)=>{shape(c,[[x+dx*r-w*r/2,y+r],[x+dx*r-w*r*.42,y+r-h*r],[x+dx*r+w*r*.4,y+r-h*r*.96],[x+dx*r+w*r/2,y+r]]);c.fillStyle=col;c.fill();c.stroke()};slab(-1.15,.4,.95,'#b4ab98');slab(1.2,.42,1.1,'#a79e8b');slab(-.45,.46,1.6,'#cbc3b0');slab(.45,.46,1.6,'#b9b09c');
 if(whole||a>0){shape(c,whole?[[x-r*.95,y-r*.6],[x-r*.85,y-r*1.05],[x+r*.88,y-r*1.02],[x+r*.95,y-r*.58]]:[[x-r*.95,y-r*.6],[x-r*.85,y-r*.98],[x+r*.2,y-r*.96],[x+r*.1,y-r*.58]]);c.fillStyle=whole?GOLD:'#cbc3b0';c.fill();c.stroke()}c.globalAlpha=a}
/* What lies in the ground: an uncut stone while untouched, a pit mouth with a pick once opened, crossed out when worked out. */
const ORE=['#c8662c','#5f7cb8','#4a525c','#eef1f2','#cfeeea'];
function ore(c,x,y,s,[,kind,opened,done],px){const lw=max(.7*px,s*.013);c.lineJoin=c.lineCap='round';c.strokeStyle=INK;c.lineWidth=lw;
 if(!opened&&!done){const r=max(2.5*px,s*.058);if(kind===4)for(const [a,b] of [[-.95,.1],[.2,.15],[-.4,-.85]]){c.beginPath();c.rect(x+a*r,y+b*r,r*.95,r*.9);c.fillStyle=ORE[4];c.fill();c.stroke()}else{shape(c,[[x-r*.2,y-r*1.15],[x+r*.75,y-r*.55],[x+r*.95,y+r*.45],[x+r*.1,y+r],[x-r*.95,y+r*.55],[x-r*.85,y-r*.5]]);c.fillStyle=ORE[kind];c.fill();c.stroke();c.beginPath();c.moveTo(x-r*.2,y-r*1.15);c.lineTo(x+r*.1,y-r*.1);c.lineTo(x+r*.95,y+r*.45);c.moveTo(x+r*.1,y-r*.1);c.lineTo(x-r*.95,y+r*.55);c.lineWidth=lw*.7;c.stroke()}return}
 const r=max(5*px,s*.125);c.fillStyle=done?'#b3aa98':'#a08a68';c.beginPath();c.moveTo(x-r*1.15,y+r*.8);c.quadraticCurveTo(x-r*.9,y-r*.9,x,y-r);c.quadraticCurveTo(x+r*.95,y-r*.9,x+r*1.15,y+r*.8);c.closePath();c.fill();c.stroke();c.beginPath();c.moveTo(x-r*.5,y+r*.8);c.lineTo(x-r*.42,y-r*.05);c.lineTo(x+r*.42,y-r*.05);c.lineTo(x+r*.5,y+r*.8);c.closePath();c.fillStyle='#21160f';c.fill();c.stroke();
 for(const [a,b] of [[-.98,.72],[-.7,.86],[-.82,.45]]){c.beginPath();c.arc(x+a*r,y+b*r,r*.27,0,TAU);c.fillStyle=ORE[kind];c.fill();c.stroke()}
 if(done)for(const [w,col] of [[lw*3.4,PALE],[lw*1.7,BLOOD]]){c.lineWidth=w;c.strokeStyle=col;c.beginPath();c.moveTo(x-r*.75,y-r*.65);c.lineTo(x+r*.75,y+r*.65);c.moveTo(x+r*.75,y-r*.65);c.lineTo(x-r*.75,y+r*.65);c.stroke()}
 else{c.beginPath();c.moveTo(x+r*.2,y+r*.95);c.lineTo(x+r*1.05,y-r*.45);c.lineWidth=lw*2.6;c.strokeStyle=PALE;c.stroke();c.lineWidth=lw*1.5;c.strokeStyle='#6b3f1c';c.stroke();c.beginPath();c.moveTo(x+r*.45,y-r*.75);c.quadraticCurveTo(x+r*1.15,y-r*.75,x+r*1.45,y-r*.05);c.lineWidth=lw*3;c.strokeStyle=PALE;c.stroke();c.lineWidth=lw*2;c.strokeStyle=INK;c.stroke()}}
/* A bandit hideout: a dark hooded tent with eyes in the door. */
function den(c,x,y,s,px){const r=max(5*px,s*.135);c.lineJoin='round';c.beginPath();c.moveTo(x-r,y+r*.7);c.quadraticCurveTo(x-r*.55,y-r*.7,x+r*.25,y-r);c.quadraticCurveTo(x+r*.6,y-r*.2,x+r,y+r*.7);c.closePath();c.lineWidth=max(2*px,r*.3);c.strokeStyle='rgba(248,237,211,.85)';c.stroke();c.fillStyle='#3a2b4a';c.fill();c.lineWidth=max(.7*px,r*.09);c.strokeStyle='#120c14';c.stroke();c.beginPath();c.moveTo(x-r*.45,y+r*.7);c.quadraticCurveTo(x,y-r*.6,x+r*.45,y+r*.7);c.closePath();c.fillStyle='#0d080c';c.fill();c.fillStyle='#ffd35a';for(const d of [-.16,.16]){c.beginPath();c.arc(x+d*r,y+r*.32,max(.7*px,r*.1),0,TAU);c.fill()}}
/* What struck lately: water, flames, cracked ground, ash round a burning mountain, or a wave on every parcel it reached, fading over the year; and the haze of a year without a summer. */
function ruin(st,v,c){const {g,k,ox,oy,px,s}=st,{G}=g,u=k;for(const [kind,at,hard,cells] of v.disasters||[]){if(kind<2)continue;c.save();if(kind===2){c.setTransform(k,0,0,k,ox,oy);c.clip(g.coast);c.setTransform(1,0,0,1,0,0)}c.globalAlpha=max(.2,1-(v.month-at)/12)*(.55+.45*hard);c.lineCap=c.lineJoin='round';
  for(const n of cells){const x=G.X[n]*k+ox,y=G.Y[n]*k+oy;
   if(kind===2){const f=c.createRadialGradient(x,y,u*.1,x,y,u*.62);f.addColorStop(0,'rgba(70,122,134,.75)');f.addColorStop(.75,'rgba(84,136,146,.5)');f.addColorStop(1,'rgba(84,136,146,0)');c.fillStyle=f;c.fillRect(x-u*.65,y-u*.65,u*1.3,u*1.3);for(const dy of [-.2,0,.2]){const w=u*(.3-abs(dy)*.5);c.beginPath();for(let j=0;j<=14;j++){const t=j/14;c.lineTo(x+(t-.5)*2*w,y+dy*u+sin(t*12+dy*9)*u*.03)}c.lineWidth=max(px,u*.026);c.strokeStyle='#eaf3ea';c.stroke()}}
   if(kind===3){const f=c.createRadialGradient(x,y,0,x,y,u*.6);f.addColorStop(0,'rgba(74,38,20,.6)');f.addColorStop(1,'rgba(74,38,20,0)');c.fillStyle=f;c.fillRect(x-u*.6,y-u*.6,u*1.2,u*1.2);for(const [dx,dy,h] of [[-.2,.1,.24],[.02,-.02,.32],[.22,.12,.24],[-.05,.26,.2]]){const a=x+u*dx,b=y+u*dy,q=max(s,u*.8)*h;for(const [z,col] of [[1,'#b8321c'],[.68,'#ec7a26'],[.38,'#ffd56a']]){c.beginPath();c.moveTo(a+q*.06*z,b-q*z);c.bezierCurveTo(a+q*.05*z,b-q*.6*z,a+q*.42*z,b-q*.45*z,a+q*.26*z,b-q*.08*z);c.quadraticCurveTo(a,b+q*.1*z,a-q*.26*z,b-q*.08*z);c.bezierCurveTo(a-q*.42*z,b-q*.5*z,a-q*.06*z,b-q*.55*z,a+q*.06*z,b-q*z);c.closePath();c.fillStyle=col;c.fill();if(z===1){c.lineWidth=max(.6*px,q*.03);c.strokeStyle='#5c1a10';c.stroke()}}}}
   if(kind===4){const pts=[[-.4,-.12],[-.2,.06],[-.07,-.08],[.1,.1],[.21,-.04],[.4,.09]].map(([a,b],i)=>[x+a*u,y+(b+(rnd(n,i+150)-.5)*.1)*u]);c.fillStyle='#24160f';pen(c,pts,0,max(3*px,u*.075),0);for(const [i,d] of [[1,1],[2,-1],[3,1],[4,-1]])pen(c,[pts[i],[pts[i][0]+u*.05,pts[i][1]+d*u*.1],[pts[i][0]+u*.03,pts[i][1]+d*u*.19]],max(1.4*px,u*.03),max(px,u*.018),0)}
   if(kind===5){const f=c.createRadialGradient(x,y,u*.1,x,y,u*.66);f.addColorStop(0,'rgba(48,42,44,.72)');f.addColorStop(.7,'rgba(66,60,60,.5)');f.addColorStop(1,'rgba(66,60,60,0)');c.fillStyle=f;c.fillRect(x-u*.68,y-u*.68,u*1.36,u*1.36);c.fillStyle='#d9d2c8';for(let i=0;i<9;i++){c.beginPath();c.arc(x+(rnd(n,i+170)-.5)*u*.85,y+(rnd(n,i+190)-.5)*u*.8,max(.7*px,u*.014),0,TAU);c.fill()}}
   if(kind===6){const f=c.createRadialGradient(x,y,u*.1,x,y,u*.64);f.addColorStop(0,'rgba(28,72,104,.8)');f.addColorStop(.75,'rgba(38,88,118,.55)');f.addColorStop(1,'rgba(38,88,118,0)');c.fillStyle=f;c.fillRect(x-u*.66,y-u*.66,u*1.32,u*1.32);const q=u*.3;c.beginPath();c.moveTo(x-q*1.2,y+q*.75);c.bezierCurveTo(x-q*.7,y+q*.5,x-q*.6,y-q*.9,x+q*.35,y-q*.85);c.bezierCurveTo(x+q*.95,y-q*.8,x+q*1.05,y-q*.15,x+q*.7,y+q*.05);c.bezierCurveTo(x+q*.75,y-q*.35,x+q*.2,y-q*.45,x+q*.1,y);c.bezierCurveTo(x+q*.05,y+q*.45,x+q*.6,y+q*.7,x+q*1.2,y+q*.75);c.closePath();c.fillStyle='#2f6f8f';c.fill();c.lineWidth=max(px,u*.026);c.strokeStyle='#eef6f2';c.stroke()}}
  if(kind===5&&cells.length){const x=G.X[cells[0]]*k+ox,y=G.Y[cells[0]]*k+oy,q=max(s,u*.8)*.42;c.fillStyle='rgba(58,52,56,.9)';for(const [a,b,r] of [[0,-.75,.26],[-.24,-1.05,.32],[.26,-1.1,.36],[0,-1.4,.42]]){c.beginPath();c.arc(x+a*q,y+b*q,r*q,0,TAU);c.fill()}
   c.beginPath();c.moveTo(x-q,y+q*.6);c.lineTo(x-q*.28,y-q*.5);c.lineTo(x+q*.28,y-q*.5);c.lineTo(x+q,y+q*.6);c.closePath();c.fillStyle='#4a3a36';c.fill();c.lineWidth=max(px,q*.07);c.strokeStyle='#1c1210';c.stroke();
   for(const [w,col] of [[.26,'#b8321c'],[.12,'#ffb03a']]){c.beginPath();c.moveTo(x,y-q*.5);c.quadraticCurveTo(x+q*.16,y-q*.1,x-q*.04,y+q*.12);c.quadraticCurveTo(x-q*.2,y+q*.35,x+q*.02,y+q*.55);c.lineWidth=q*w;c.strokeStyle=col;c.stroke()}}c.restore()}
 c.globalAlpha=1;if(v.dim>0){c.save();c.setTransform(k,0,0,k,ox,oy);c.fillStyle=`rgba(74,76,86,${(v.dim*.6).toFixed(2)})`;c.fill(g.coast);c.restore()}}

/* ---- Where people live ---- */

function tent(c,x,y,r,col,px){shape(c,[[x,y-r*1.1],[x+r,y+r*.65],[x-r,y+r*.65]]);c.fillStyle=col;c.fill();shape(c,[[x,y-r*1.1],[x-r*.25,y+r*.65],[x-r,y+r*.65]]);c.fillStyle='rgba(255,248,226,.38)';c.fill();shape(c,[[x+r*.02,y-r*.35],[x+r*.3,y+r*.65],[x-r*.25,y+r*.65]]);c.fillStyle='rgba(38,22,12,.8)';c.fill();c.lineJoin='round';c.lineWidth=max(.65*px,r*.13);c.strokeStyle=INK;c.beginPath();c.moveTo(x-r*.16,y-r*1.42);c.lineTo(x+r,y+r*.65);c.lineTo(x-r,y+r*.65);c.lineTo(x+r*.16,y-r*1.42);c.stroke()}
/* A Stone Age lean-to: hide roof slanted onto wooden props over a dark hollow. */
function leanTo(c,x,y,r,col,px){const lw=max(.6*px,r*.12);c.lineJoin='round';c.lineCap='round';c.strokeStyle=INK;c.lineWidth=lw;
 shape(c,[[x-r*.95,y+r*.62],[x-r*.72,y-r*.5],[x+r*.85,y-r*.15],[x+r*.95,y+r*.62]]);c.fillStyle='rgba(38,22,12,.76)';c.fill();
 shape(c,[[x-r*1.02,y+r*.56],[x-r*.78,y-r*.55],[x+r*.92,y-r*.18],[x+r*.52,y+r*.56]]);c.fillStyle='#c9ad7f';c.fill();c.stroke();
 shape(c,[[x-r*.86,y-r*.15],[x+r*.72,y+.1*r],[x+r*.56,y+r*.42],[x-r*.96,y+r*.22]]);c.fillStyle=col;c.fill();c.stroke();
 c.beginPath();c.moveTo(x-r*.72,y-r*.62);c.lineTo(x-r*.65,y+r*.68);c.moveTo(x+r*.8,y-r*.22);c.lineTo(x+r*.85,y+r*.68);c.lineWidth=max(.75*px,r*.14);c.stroke()}
/* A ring of hearth stones round a small fire. */
function hearth(c,x,y,r,px){const lw=max(.55*px,r*.1);c.strokeStyle=INK;c.lineWidth=lw;for(let i=0;i<7;i++){const a=i/7*TAU;c.beginPath();c.ellipse(x+cos(a)*r*.62,y+sin(a)*r*.44,r*.2,r*.14,a,0,TAU);c.fillStyle=i%2?'#8c8270':'#a89e8c';c.fill();c.stroke()}
 c.beginPath();c.ellipse(x,y,r*.34,r*.24,0,0,TAU);c.fillStyle='#d96824';c.fill();c.beginPath();c.ellipse(x,y-r*.04,r*.18,r*.13,0,0,TAU);c.fillStyle='#ffd56a';c.fill()}
/* A house seen from a corner: a gable, a long wall and a roof in its people's colour. */
function house(c,x,y,r,col,px){c.lineJoin='round';c.lineWidth=max(.6*px,r*.12);c.strokeStyle=INK;shape(c,[[x-r,y+r*.6],[x-r,y-r*.15],[x-r*.5,y-r*.9],[x,y-r*.15],[x+r,y-r*.15],[x+r,y+r*.6]]);c.fillStyle='#f1e2bf';c.fill();c.stroke();c.fillStyle='rgba(120,84,44,.28)';c.fillRect(x,y-r*.15,r,r*.75);shape(c,[[x-r*.5,y-r*.95],[x+r*.55,y-r*.95],[x+r*1.12,y-r*.1],[x+r*.06,y-r*.1]]);c.fillStyle=col;c.fill();c.stroke();if(r>3.2*px){c.fillStyle=INK;c.fillRect(x-r*.65,y+r*.1,r*.3,r*.5)}}
/* A Neolithic thatched round hut: wattle wall, straw cone and a coloured band. */
function roundHut(c,x,y,r,col,px,big){const lw=max(.6*px,r*.11),w=r*(big?1.08:.95),h=r*(big?.62:.52);c.lineJoin='round';c.lineCap='round';c.strokeStyle=INK;c.lineWidth=lw;
 c.beginPath();c.moveTo(x-w*.86,y+r*.55);c.lineTo(x-w*.86,y-h*.15);c.lineTo(x+w*.86,y-h*.15);c.lineTo(x+w*.86,y+r*.55);c.quadraticCurveTo(x,y+r*.78,x-w*.86,y+r*.55);c.closePath();c.fillStyle='#e8d5ae';c.fill();c.stroke();
 c.fillStyle='rgba(120,84,44,.26)';c.fillRect(x+w*.08,y-h*.15,w*.78,r*.66);
 if(r>3*px){c.fillStyle=INK;c.fillRect(x-w*.2,y+r*.08,w*.32,r*.48)}
 shape(c,[[x,y-r*(big?1.45:1.2)],[x+w*1.12,y-h*.02],[x,y+h*.22],[x-w*1.12,y-h*.02]]);c.fillStyle='#c9a653';c.fill();c.stroke();
 shape(c,[[x,y-r*(big?1.45:1.2)],[x+w*1.12,y-h*.02],[x,y+h*.22]]);c.fillStyle='rgba(104,72,28,.22)';c.fill();
 shape(c,[[x-w*.88,y-h*.18],[x+w*.88,y-h*.18],[x+w*1.04,y-h*.02],[x-w*1.04,y-h*.02]]);c.fillStyle=col;c.fill();c.stroke();
 if(r>3.6*px){c.beginPath();for(const d of [-.52,-.2,.18,.52]){c.moveTo(x,y-r*(big?1.35:1.12));c.lineTo(x+d*w*1.65,y-h*.05)}c.lineWidth=max(.4*px,r*.06);c.globalAlpha=.45;c.stroke();c.globalAlpha=1}
 if(big){const a=x,b=y-r*1.45;c.lineWidth=max(.6*px,r*.09);c.beginPath();c.moveTo(a,b);c.lineTo(a,b-r*.65);c.stroke();shape(c,[[a,b-r*.65],[a+r*.55,b-r*.48],[a,b-r*.3]]);c.fillStyle=col;c.fill();c.stroke()}}
/* A Copper Age mudbrick house: flat-roofed adobe box with shaded wall and trim. */
function mudbrickHouse(c,x,y,r,col,px){const lw=max(.6*px,r*.11);c.lineJoin='round';c.strokeStyle=INK;c.lineWidth=lw;
 c.beginPath();c.rect(x-r*.92,y-r*.42,r*1.84,r*1.02);c.fillStyle='#dab886';c.fill();c.stroke();
 c.fillStyle='rgba(108,72,36,.28)';c.fillRect(x+r*.12,y-r*.42,r*.8,r*1.02);
 shape(c,[[x-r*.98,y-r*.42],[x-r*.6,y-r*.78],[x+r*1.02,y-r*.78],[x+r*.92,y-r*.42]]);c.fillStyle='#ead2a6';c.fill();c.stroke();
 c.fillStyle=col;c.fillRect(x-r*.92,y-r*.42,r*1.84,r*.2);c.strokeRect(x-r*.92,y-r*.42,r*1.84,r*.2);
 if(r>3.2*px){c.fillStyle=INK;c.fillRect(x-r*.52,y+r*.06,r*.28,r*.54);c.fillRect(x+r*.32,y-r*.08,r*.22,r*.22)}}
/* A Bronze Age terraced mudbrick house: stepped upper storey over clay walls. */
function bronzeHouse(c,x,y,r,col,px){const lw=max(.6*px,r*.11);c.lineJoin='round';c.strokeStyle=INK;c.lineWidth=lw;
 c.beginPath();c.rect(x-r,y-r*.22,r*2,r*.84);c.fillStyle='#dfb982';c.fill();c.stroke();
 c.fillStyle='rgba(104,68,32,.3)';c.fillRect(x+r*.18,y-r*.22,r*.82,r*.84);
 c.beginPath();c.rect(x-r*.66,y-r*.88,r*1.32,r*.66);c.fillStyle='#edd0a0';c.fill();c.stroke();
 c.fillStyle='rgba(104,68,32,.26)';c.fillRect(x+r*.06,y-r*.88,r*.6,r*.66);
 c.fillStyle=col;c.fillRect(x-r*.68,y-r*.94,r*1.36,r*.2);c.strokeRect(x-r*.68,y-r*.94,r*1.36,r*.2);
 if(r>3.2*px){c.fillStyle=INK;c.fillRect(x-r*.55,y+r*.12,r*.28,r*.5);c.fillRect(x-r*.3,y-r*.56,r*.22,r*.22)}}
/* An Iron Age city block: cut stone facade under a pitched tiled roof. */
function ironHouse(c,x,y,r,col,px){const lw=max(.58*px,r*.11);c.lineJoin='round';c.strokeStyle=INK;c.lineWidth=lw;
 shape(c,[[x-r*.98,y+r*.6],[x-r*.98,y-r*.2],[x-r*.48,y-r*.92],[x+r*.02,y-r*.2],[x+r*.98,y-r*.2],[x+r*.98,y+r*.6]]);c.fillStyle='#e2dccc';c.fill();c.stroke();
 c.fillStyle='rgba(84,78,66,.26)';c.fillRect(x+r*.02,y-r*.2,r*.96,r*.8);
 shape(c,[[x-r*.48,y-r*.96],[x+r*.54,y-r*.96],[x+r*1.12,y-r*.12],[x+r*.02,y-r*.12]]);c.fillStyle=col;c.fill();c.stroke();
 if(r>3.6*px){c.beginPath();for(let i=1;i<=2;i++){const t=i/3;c.moveTo(mix(x-r*.48,x+r*.02,t),mix(y-r*.96,y-r*.12,t));c.lineTo(mix(x+r*.54,x+r*1.12,t),mix(y-r*.96,y-r*.12,t))}c.lineWidth=max(.38*px,r*.055);c.globalAlpha=.4;c.stroke();c.globalAlpha=1}
 if(r>3.2*px){c.fillStyle=INK;c.fillRect(x-r*.62,y+r*.12,r*.28,r*.48);c.fillRect(x+r*.3,y+.02*r,r*.22,r*.24)}}
/* The hall of a town: a long house with a tower and a flag. */
function hall(c,x,y,r,col,px,grand){house(c,x+r*.2,y,r,col,px);const w=r*.62,h=r*(grand?2.3:1.75);c.lineWidth=max(.65*px,r*.1);c.strokeStyle=INK;c.fillStyle='#e6d5af';c.beginPath();c.rect(x-r*1.15,y+r*.6-h,w,h);c.fill();c.stroke();c.fillStyle='rgba(120,84,44,.25)';c.fillRect(x-r*1.15+w*.6,y+r*.6-h,w*.4,h);shape(c,[[x-r*1.28,y+r*.6-h],[x-r*1.15+w/2,y+r*.6-h-r*.8],[x-r*1.02+w,y+r*.6-h]]);c.fillStyle=col;c.fill();c.stroke();const a=x-r*1.15+w/2,b=y+r*.6-h-r*.75;c.beginPath();c.moveTo(a,b);c.lineTo(a,b-r*.85);c.stroke();shape(c,[[a,b-r*.85],[a+r*.75,b-r*.62],[a,b-r*.38]]);c.fillStyle=col;c.fill();c.stroke()}
/* A Copper Age adobe hall: broad flat-roofed compound with a parapet turret. */
function adobeHall(c,x,y,r,col,px,grand){const lw=max(.62*px,r*.1);c.lineJoin='round';c.strokeStyle=INK;c.lineWidth=lw;
 mudbrickHouse(c,x+r*.18,y+r*.06,r*1.05,col,px);const w=r*.72,h=r*(grand?1.95:1.55);c.beginPath();c.rect(x-r*1.12,y+r*.66-h,w,h);c.fillStyle='#e4c595';c.fill();c.stroke();
 c.fillStyle='rgba(108,72,36,.28)';c.fillRect(x-r*1.12+w*.58,y+r*.66-h,w*.42,h);c.fillStyle=col;c.fillRect(x-r*1.15,y+r*.66-h,w+r*.06,r*.2);c.strokeRect(x-r*1.15,y+r*.66-h,w+r*.06,r*.2);
 const a=x-r*1.12+w/2,b=y+r*.66-h;c.beginPath();c.moveTo(a,b);c.lineTo(a,b-r*.85);c.stroke();shape(c,[[a,b-r*.85],[a+r*.72,b-r*.64],[a,b-r*.4]]);c.fillStyle=col;c.fill();c.stroke()}
/* A Bronze Age ziggurat / temple platform citadel: receding mudbrick terraces and a shrine on top. */
function ziggurat(c,x,y,r,col,px,grand){const lw=max(.62*px,r*.1),base=y+r*.72;c.lineJoin='round';c.strokeStyle=INK;c.lineWidth=lw;
 const tier=(w,h,dy,fill)=>{c.beginPath();c.rect(x-w,dy-h,2*w,h);c.fillStyle=fill;c.fill();c.stroke();c.fillStyle='rgba(96,62,28,.28)';c.fillRect(x+w*.22,dy-h,w*.78,h)};
 tier(r*1.32,r*.65,base,'#c9a068');tier(r*.98,r*.62,base-r*.65,'#dbb882');tier(r*.64,r*(grand?.66:.5),base-r*1.27,'#edd09e');
 /* central stairway */
 shape(c,[[x-r*.22,base],[x-r*.14,base-r*1.27],[x+r*.14,base-r*1.27],[x+r*.22,base]]);c.fillStyle='#e8d5b0';c.fill();c.stroke();
 /* shrine roof in tribe colour with gold trim */
 const top=base-r*(grand?1.93:1.77);c.fillStyle=col;c.fillRect(x-r*.7,top,r*1.4,r*.24);c.strokeRect(x-r*.7,top,r*1.4,r*.24);
 c.fillStyle=GOLD;c.fillRect(x-r*.34,top-r*.12,r*.68,r*.12);c.strokeRect(x-r*.34,top-r*.12,r*.68,r*.12);
 const a=x,b=top-r*.12;c.beginPath();c.moveTo(a,b);c.lineTo(a,b-r*.75);c.stroke();shape(c,[[a,b-r*.75],[a+r*.72,b-r*.54],[a,b-r*.3]]);c.fillStyle=col;c.fill();c.stroke()}
/* An Iron Age fortified stone keep: twin crenellated turrets and pitched tiled hall. */
function citadel(c,x,y,r,col,px,grand){const lw=max(.62*px,r*.1),base=y+r*.68;c.lineJoin='round';c.strokeStyle=INK;c.lineWidth=lw;
 ironHouse(c,x,y+r*.04,r*1.04,col,px);
 for(const d of [-1.05,.62]){const tx=x+d*r,w=r*.46,h=r*(grand?2.15:1.72);c.beginPath();c.rect(tx,base-h,w,h);c.fillStyle='#ddd6c4';c.fill();c.stroke();c.fillStyle='rgba(76,72,62,.28)';c.fillRect(tx+w*.55,base-h,w*.45,h);
  c.beginPath();for(const m of [0,.38,.76]){c.rect(tx+m*w,base-h-r*.22,w*.24,r*.22)}c.fillStyle='#e6dfd0';c.fill();c.stroke()}
 const a=x-r*.82,b=base-r*(grand?2.37:1.94);c.beginPath();c.moveTo(a,b);c.lineTo(a,b-r*.85);c.stroke();shape(c,[[a,b-r*.85],[a+r*.78,b-r*.62],[a,b-r*.38]]);c.fillStyle=col;c.fill();c.stroke()}
/* Dwelling and centerpiece dispatch by tech era (fallback to classic shapes when era < 0). */
function eraDwelling(c,x,y,r,col,px,era,idx,settled){
 if(era===0)return idx%3===1?leanTo(c,x,y,r,col,px):tent(c,x,y,r,col,px);
 if(era===1)return roundHut(c,x,y,r,col,px,false);
 if(era===2)return mudbrickHouse(c,x,y,r,col,px);
 if(era===3)return bronzeHouse(c,x,y,r,col,px);
 if(era===4)return ironHouse(c,x,y,r,col,px);
 return settled?house(c,x,y,r,col,px):tent(c,x,y,r,col,px)}
function eraHall(c,x,y,r,col,px,era,town,grand){
 if(era===0)return town?tent(c,x,y-r*.1,r*1.12,col,px):hearth(c,x,y+r*.15,r*.68,px);
 if(era===1)return town?roundHut(c,x,y,r*1.05,col,px,true):roundHut(c,x,y+r*.08,r*.82,col,px,false);
 if(era===2)return town?adobeHall(c,x,y,r,col,px,grand):mudbrickHouse(c,x,y+r*.05,r*.85,col,px);
 if(era===3)return town?ziggurat(c,x,y,r,col,px,grand):bronzeHouse(c,x,y+r*.02,r*.88,col,px);
 if(era===4)return town?citadel(c,x,y,r,col,px,grand):ironHouse(c,x,y+r*.02,r*.88,col,px);
 return town?hall(c,x,y,r,col,px,grand):tree(c,x,y+r*.4/1.55,r*.72/1.55,1,px)}
/* Half of a wall round a place, the far half before the houses and the near one after them: stakes, palisade, adobe, mudbrick bastions, or stone with crenellated gatehouse. */
function wall(c,x,y,rx,ry,kind,near,px,r,era=-1){const a0=near?0:PI,at=t=>[x+cos(a0+t*PI)*rx,y+sin(a0+t*PI)*ry];c.lineJoin='round';c.strokeStyle=INK;
 if(kind<1||era!==4&&kind<2){const h=r*.8,dense=kind===1,n=max(8,round(rx*PI/max(2.6*px,r*(era===1?.32:.42))));c.lineCap='round';if(dense){c.beginPath();for(let i=0;i<=n;i++){const [a,b]=at(i/n);c.lineTo(a,b-h*.42)}c.lineWidth=max(1.2*px,r*.24);c.strokeStyle='#8a5f35';c.stroke()}for(const [w,col] of [[max(1.7*px,r*.3),INK],[max(.8*px,r*.15),era===1?'#a97642':'#b98850']]){c.lineWidth=w;c.strokeStyle=col;c.beginPath();for(let i=0;i<=n;i+=dense?1:1.7){const [a,b]=at(i/n);c.moveTo(a,b);c.lineTo(a,b-h)}c.stroke()}return}
 if(era===2){/* low adobe rampart */const h=r*.72,n=22;c.beginPath();for(let i=0;i<=n;i++)c.lineTo(...at(i/n));for(let i=n;i>=0;i--){const [a,b]=at(i/n);c.lineTo(a,b-h-(i%4===0?r*.12:0))}c.closePath();c.fillStyle=near?'#cfa977':'#b68f60';c.fill();c.lineWidth=max(.7*px,r*.11);c.stroke();
  if(near){const [a,b]=at(.5);c.beginPath();c.rect(a-r*.38,b-h*.65,r*.76,h*.7);c.fillStyle='#2a1b11';c.fill()}return}
 if(era===3){/* battered mudbrick wall with square bastion towers */const h=r*.92,n=24;c.beginPath();for(let i=0;i<=n;i++)c.lineTo(...at(i/n));for(let i=n;i>=0;i--){const [a,b]=at(i/n);c.lineTo(a,b-h)}c.closePath();c.fillStyle=near?'#d3b380':'#b79665';c.fill();c.lineWidth=max(.7*px,r*.11);c.stroke();
  c.beginPath();for(let i=0;i<n;i++){const [a,b]=at((i+.5)/n);if(i%2){c.moveTo(a,b-h);c.lineTo(a,b-h*1.18)}}c.lineWidth=max(1.2*px,r*.18);c.stroke();
  for(const t of near?[0,.3,.7,1]:[.28,.72]){const [a,b]=at(t),w=r*.42,q=h*1.45;c.beginPath();c.rect(a-w,b-q,2*w,q+r*.08);c.fillStyle='#dec08f';c.fill();c.lineWidth=max(.7*px,r*.11);c.stroke();c.fillStyle='rgba(104,68,32,.28)';c.fillRect(a+w*.18,b-q,w*.82,q);c.strokeRect(a-w,b-q,2*w,q+r*.08)}
  if(near){const [a,b]=at(.5);c.beginPath();c.rect(a-r*.4,b-h*.58,r*.8,h*.64);c.fillStyle='#2a1b11';c.fill()}return}
 const h=r*(era===4?1.02:.95),n=26;c.beginPath();for(let i=0;i<=n;i++)c.lineTo(...at(i/n));for(let i=n;i>=0;i--){const [a,b]=at(i/n);c.lineTo(a,b-h)}c.closePath();c.fillStyle=near?'#cfc6b0':'#b5ab94';c.fill();c.lineWidth=max(.7*px,r*.11);c.stroke();
 c.beginPath();for(let i=0;i<n;i++){const [a,b]=at((i+.5)/n);if(i%2){c.moveTo(a,b-h);c.lineTo(a,b-h*(era===4?1.24:1.22))}}c.lineWidth=max(1.3*px,r*.2);c.stroke();if(near&&r>4*px){c.beginPath();for(let i=0;i<n;i+=1.5){const [a,b]=at((i+.5)/n);c.moveTo(a-r*.12,b-h*(.35+.3*(i%2)));c.lineTo(a+r*.12,b-h*(.35+.3*(i%2)))}c.lineWidth=max(.4*px,r*.06);c.globalAlpha*=.5;c.stroke();c.globalAlpha*=2}
 for(const t of near?[0,.27,.73,1]:[.3,.7]){const [a,b]=at(t),w=r*.44,q=h*1.55;c.beginPath();c.rect(a-w,b-q,2*w,q+r*.1);c.fillStyle='#ddd4be';c.fill();c.lineWidth=max(.7*px,r*.11);c.stroke();c.fillStyle='rgba(90,72,48,.28)';c.fillRect(a+w*.15,b-q,w*.85,q);c.beginPath();for(const d of [-.75,0,.75]){c.moveTo(a+d*w,b-q);c.lineTo(a+d*w,b-q-r*.24)}c.lineWidth=max(1.2*px,r*.24);c.stroke()}
 if(near){const [a,b]=at(.5);if(era===4){/* crenellated twin-tower gatehouse */const gw=r*.56,gh=h*1.45;c.beginPath();c.rect(a-gw*1.25,b-gh,gw*.56,gh+r*.08);c.rect(a+gw*.69,b-gh,gw*.56,gh+r*.08);c.fillStyle='#e2dac6';c.fill();c.lineWidth=max(.7*px,r*.11);c.stroke();
   c.beginPath();c.rect(a-gw*.7,b-h*1.12,gw*1.4,h*1.12+r*.06);c.fillStyle='#cfc6b0';c.fill();c.stroke();
   c.beginPath();for(const d of [-1.12,-.78,-.28,.28,.78,1.12]){const top=abs(d)>.6?gh:h*1.12;c.moveTo(a+d*gw,b-top);c.lineTo(a+d*gw,b-top-r*.22)}c.lineWidth=max(1.2*px,r*.22);c.stroke()}
  c.beginPath();c.moveTo(a-r*.42,b+r*.05);c.lineTo(a-r*.42,b-h*.45);c.arc(a,b-h*.45,r*.42,PI,0);c.lineTo(a+r*.42,b+r*.05);c.closePath();c.fillStyle='#2a1b11';c.fill()}}
const goat=(c,x,y,r,px,cow,left)=>{const d=left?-1:1;c.strokeStyle=INK;c.lineWidth=max(.5*px,r*.2);if(r>1.7*px){c.beginPath();for(const a of [-.6,.6]){c.moveTo(x+a*r,y);c.lineTo(x+a*r,y+r*.95)}c.stroke()}c.beginPath();c.ellipse(x,y,r,r*.58,0,0,TAU);c.moveTo(x+d*r*1.5,y-r*.45);c.arc(x+d*r*1.1,y-r*.45,r*.4,0,TAU);c.stroke();c.fillStyle=cow?'#6b4326':'#fbf6e8';c.fill()};

/* How a place is laid out: how many houses are drawn and how large, how far it reaches, what stands round it. In small places a tent or house is about four people; large ones are drawn with fewer. */
function plan(p,css=60){const era=p.era??-1,huts=max(1,round(p.n/4)),town=p.tier===2,village=p.tier===1,n=min(huts<=12?huts:round(12+(huts-12)**.72),town?max(9,floor((css*.072)**2)):99),hole=town?2.2:village?2.4:era===0&&n>=2?1.2:0,most=town?.36:.33,gap=era===4&&town?1.56:1.72,r=min(town?.066:village?.074:.088,most/(gap*sqrt(n+hole))),R=n===1&&!hole?r*1.2:gap*r*sqrt(n+hole)+r*.5;
 return {n,r,R,hole,gap,town,village,era,settled:p.tier>0||2*p.farm>p.n,wall:p.fort<25?-1:town&&p.fort>=110?p.fort>=250?3:2:p.tier>0&&p.fort>=50?1:0}}
/* A camp, a village or a town, drawn once for as long as it stays as it is. */
function settlement(p,col,s,px,bare){const q=plan(p,s/px),size=ceil(s*1.5),C=sheet(size,size),c=C.getContext('2d'),x=size/2,y=size/2,r=q.r*s,R=q.R*s,squash=.74,out=q.wall>=0?R+r*(q.wall>1?.9:.7):R;
 const halo=c.createRadialGradient(x,y,out*.35,x,y,out+s*.13);halo.addColorStop(0,'rgba(238,222,180,.9)');halo.addColorStop(.5,'rgba(238,222,180,.66)');halo.addColorStop(1,'rgba(238,222,180,0)');if(!bare){c.save();c.translate(0,y*(1-.86));c.scale(1,.86);c.fillStyle=halo;c.fillRect(0,0,size,size);c.restore()}
 const beasts=[];for(const [k,[many,cow]] of [[p.goats,0],[p.cattle,1]].entries())for(let i=0;i<min(14,ceil(many/6));i++){const a=rnd(p.who+i,k*9+160)*TAU,d=out+s*(.035+.085*rnd(p.who+i,k*9+161));beasts.push([x+cos(a)*d,y+sin(a)*d*squash+s*.02,cow,rnd(i,p.who)<.5])}
 const herd=near=>{for(const [a,b,cow,l] of beasts)if(b>y===near)goat(c,a,b,max(1.15*px,s*(cow?.025:.018)),px,cow,l)};herd(false);
 if(q.wall===3)wall(c,x,y,out+r*1.25,(out+r*1.25)*squash,2,false,px,r*.9,q.era);if(q.wall>=0)wall(c,x,y+r*.2,out,out*squash,min(2,q.wall),false,px,r,q.era);
 if(q.village||q.era===0&&q.n>=2){const gfill=['#c4ad86','#93ad5c','#d7bd8e','#d2be96','#cfc9b9'][q.era]||'#93ad5c',gline=['#786244','#4f6230','#8f6d42','#7d623b','#756e62'][q.era]||'#4f6230',gr=q.village?1.85:1.2;c.beginPath();c.ellipse(x,y,r*gr,r*gr*squash,0,0,TAU);c.fillStyle=gfill;c.fill();c.lineWidth=max(.5*px,r*.08);c.strokeStyle=gline;c.stroke()}
 const spots=[];for(let i=0;i<q.n;i++){const a=(i-1)*2.39996+(p.who%7-3)*.14,d=q.gap*r*sqrt(i+q.hole+(q.hole?0:i?.25:0));spots.push([x+cos(a)*d,y+sin(a)*d*squash,0,i])}
 if(!q.hole&&q.n<4){const mx=spots.reduce((s,q)=>s+q[0],0)/q.n-x,my=spots.reduce((s,q)=>s+q[1],0)/q.n-y;for(const q of spots){q[0]-=mx;q[1]-=my}}
 if(q.town||q.village||q.era===0&&q.n>=2)spots.push([x,y+r*.25,1,0]);spots.sort((a,b)=>a[1]-b[1]);
 for(const [a,b,main,i] of spots)main?eraHall(c,a,b,r*1.55,col,px,q.era,q.town,q.wall>1):eraDwelling(c,a,b,r*.92,col,px,q.era,i+p.who,q.settled);
 if(q.wall>=0)wall(c,x,y+r*.2,out,out*squash,min(2,q.wall),true,px,r,q.era);if(q.wall===3)wall(c,x,y+r*.35,out+r*1.25,(out+r*1.25)*squash,2,true,px,r*.9,q.era);herd(true);
 /* drains, told by a well: brighter where they are good */
 if(p.san>=25){const a=x-s*.32,b=y+s*.25,w=max(2.6*px,s*.058);c.lineWidth=max(.7*px,w*.22);c.strokeStyle=INK;c.beginPath();c.rect(a-w,b-w*.2,2*w,w*1.1);c.fillStyle='#cfc6b0';c.fill();c.stroke();c.beginPath();c.ellipse(a,b-w*.2,w,w*.45,0,0,TAU);c.fillStyle=p.san>=75?'#27b9b4':'#2c7f83';c.fill();c.stroke();c.beginPath();c.moveTo(a-w*.9,b-w*.2);c.lineTo(a-w*.9,b-w*1.6);c.lineTo(a+w*.9,b-w*1.6);c.lineTo(a+w*.9,b-w*.2);c.stroke()}
 C.R=q.wall>=0?out+(q.wall===3?r*1.5:r*.3):R;return C}

/* The signs that hang over a place. How its people are ruled: a crown, a bench of nobles, a coin, a temple or a ring of camps. Who has banded together there: scales, an anvil, a scroll, a pair of rings. A shield for a house with horses, with a wheel for chariots. A mask for a boss. */
function sign(kind,b,px,big){const r=b/2,C=sheet(b+4*px,b+4*px),c=C.getContext('2d'),lw=max(.7*px,r*.13);c.translate(C.width/2,C.height/2);c.lineJoin=c.lineCap='round';c.strokeStyle=INK;c.lineWidth=lw;const ends=fill=>{c.lineWidth=lw+1.8*px;c.strokeStyle='rgba(248,237,211,.9)';c.stroke();c.lineWidth=lw;c.strokeStyle=INK;c.fillStyle=fill;c.fill();c.stroke()},poly=(pts,fill)=>{shape(c,pts.map(([x,y])=>[x*r,y*r]));ends(fill)},seg=(w,l)=>{c.beginPath();for(const [x,y,X,Y] of l){c.moveTo(x*r,y*r);c.lineTo(X*r,Y*r)}c.lineWidth=max(.6*px,w*r);c.strokeStyle=INK;c.stroke()};
 if(kind==='rule1'){poly([[-.95,.62],[-1,-.5],[-.48,.02],[0,-.85],[.48,.02],[1,-.5],[.95,.62]],GOLD);seg(.12,[[-.9,.32,.9,.32]]);c.fillStyle=BLOOD;for(const x of [-.5,0,.5]){c.beginPath();c.arc(x*r,.47*r,max(.5*px,.09*r),0,TAU);c.fill()}}
 else if(kind==='rule2'){c.beginPath();for(const d of [-.68,0,.68]){c.moveTo((d+.32)*r,-.3*r);c.arc(d*r,-.3*r,.32*r,0,TAU)}c.rect(-r,.2*r,2*r,.42*r);ends(GOLD)}
 else if(kind==='rule3'){c.beginPath();c.arc(0,0,.86*r,0,TAU);ends(GOLD);c.beginPath();c.arc(0,0,.56*r,0,TAU);c.lineWidth=lw*.7;c.stroke();seg(.14,[[0,-.32,0,.32],[-.22,0,.22,0]])}
 else if(kind==='rule4'){poly([[-1,-.18],[0,-.9],[1,-.18],[1,.02],[.78,.02],[.78,.5],[1,.5],[1,.78],[-1,.78],[-1,.5],[-.78,.5],[-.78,.02],[-1,.02]],GOLD);seg(.13,[[-.38,.08,-.38,.48],[0,.08,0,.48],[.38,.08,.38,.48]])}
 else if(kind==='rule5'){c.beginPath();for(let i=0;i<5;i++){const a=i/5*TAU-PI/2,x=cos(a)*.66*r,y=sin(a)*.66*r;c.moveTo(x+.27*r,y);c.arc(x,y,.27*r,0,TAU)}ends(GOLD)}
 else if(kind==='guild2'){poly([[0,-1],[1,0],[0,1],[-1,0]],GOLD);seg(.11,[[0,-.5,0,.45],[-.45,-.28,.45,-.28],[-.24,.48,.24,.48]]);c.fillStyle=INK;for(const d of [-.45,.45]){c.beginPath();c.arc(d*r,.02*r,.2*r,0,PI);c.fill()}}
 else if(kind==='guild0'){poly([[-.8,-.8],[.8,-.8],[.8,.8],[-.8,.8]],'#a9b3b6');shape(c,[[-.66,-.4],[.6,-.4],[.6,-.06],[.25,.02],[.2,.28],[.45,.55],[-.38,.55],[-.13,.28],[-.17,.02]].map(([x,y])=>[x*r,y*r]));c.fillStyle=INK;c.fill()}
 else if(kind==='guild3'){poly([[-.8,-.8],[.8,-.8],[.8,.8],[-.8,.8]],'#94402f');for(const d of [-.27,.27]){c.beginPath();c.arc(d*r,0,.35*r,0,TAU);c.lineWidth=max(.8*px,r*.15);c.strokeStyle=PALE;c.stroke()}}
 else if(kind==='guild1'){poly([[-.62,-.8],[.62,-.8],[.62,.8],[-.62,.8]],'#fbf0d2');seg(.24,[[-.78,-.8,.78,-.8],[-.78,.8,.78,.8]]);seg(.1,[[-.34,-.34,.34,-.34],[-.34,0,.34,0],[-.34,.34,.1,.34]])}
 else if(kind==='noble'||kind==='wheel'){c.beginPath();c.moveTo(-.76*r,-.82*r);c.lineTo(.76*r,-.82*r);c.lineTo(.76*r,.05*r);c.quadraticCurveTo(.6*r,.62*r,0,.98*r);c.quadraticCurveTo(-.6*r,.62*r,-.76*r,.05*r);c.closePath();ends('#6a3f8c');if(kind==='wheel'){c.strokeStyle='#ffd35a';c.lineWidth=max(.7*px,r*.13);c.beginPath();c.arc(0,-.05*r,.46*r,0,TAU);for(let i=0;i<3;i++){const a=i*PI/3;c.moveTo(-cos(a)*.46*r,(-.05-sin(a)*.46)*r);c.lineTo(cos(a)*.46*r,(-.05+sin(a)*.46)*r)}c.stroke()}else{c.fillStyle='#f2e4c2';c.beginPath();c.moveTo(-.3*r,.42*r);c.quadraticCurveTo(-.35*r,-.2*r,.02*r,-.55*r);c.lineTo(.42*r,-.1*r);c.lineTo(.3*r,.08*r);c.lineTo(.08*r,-.02*r);c.quadraticCurveTo(.02*r,.2*r,.22*r,.42*r);c.closePath();c.fill()}}
 else if(kind==='mask'){c.beginPath();c.moveTo(-r*.95,-r*.42);c.quadraticCurveTo(0,-r*.05,r*.95,-r*.42);c.quadraticCurveTo(r,r*.6,r*.43,r*.55);c.quadraticCurveTo(r*.15,r*.5,0,r*.15);c.quadraticCurveTo(-r*.15,r*.5,-r*.43,r*.55);c.quadraticCurveTo(-r,r*.6,-r*.95,-r*.42);c.closePath();ends('#1c1512');c.fillStyle=PALE;for(const d of [-1,1]){c.beginPath();c.ellipse(d*r*.43,r*.06,r*.22,r*.14,d*.2,0,TAU);c.fill()}}
 return C}
/* A market: a striped awning over a counter of goods. */
function stall(b,px){const C=sheet(b*1.3+2*px,b*1.2),c=C.getContext('2d'),x=C.width/2,w=b*1.1,y=b*.2,h=b*.32;c.lineWidth=max(.7*px,b*.05);c.strokeStyle=INK;c.lineJoin='round';c.fillStyle='#b98850';c.beginPath();c.rect(x-w*.42,y+h*1.9,w*.84,h*.85);c.fill();c.stroke();for(const [d,col] of [[-.24,'#c0492d'],[0,GOLD],[.24,'#6f8a4c']]){c.beginPath();c.arc(x+d*w,y+h*1.85,h*.3,0,TAU);c.fillStyle=col;c.fill();c.stroke()}c.beginPath();for(const d of [-.42,.42]){c.moveTo(x+d*w,y+h);c.lineTo(x+d*w,y+h*2.7)}c.stroke();
 for(let i=0;i<5;i++){const a=x-w/2+i*w/5;c.beginPath();c.moveTo(mix(a,x,.18),y);c.lineTo(mix(a+w/5,x,.18),y);c.lineTo(a+w/5,y+h);c.arc(a+w/10,y+h,w/10,0,PI);c.closePath();c.fillStyle=i%2?'#fbf2dc':'#2f6a93';c.fill();c.stroke()}return C}
/* A warband: a crimson pennant on a pole, tipped with gold when its captain is chief. */
function pennant(b,px,chief){const C=sheet(b*.9+4*px,b*1.35),c=C.getContext('2d'),x=C.width-2.5*px,y=C.height-px,h=b*1.12;c.lineCap=c.lineJoin='round';for(const [w,col] of [[max(2.6*px,b*.18),'rgba(248,237,211,.9)'],[max(1.1*px,b*.08),INK]]){c.lineWidth=w;c.strokeStyle=col;c.beginPath();c.moveTo(x,y);c.lineTo(x,y-h);c.stroke()}c.beginPath();c.moveTo(x,y-h*.97);c.quadraticCurveTo(x-b*.35,y-h*1.02,x-b*.8,y-h*.8);c.lineTo(x-b*.52,y-h*.7);c.lineTo(x-b*.74,y-h*.52);c.quadraticCurveTo(x-b*.35,y-h*.62,x,y-h*.46);c.closePath();c.fillStyle=BLOOD;c.fill();c.lineWidth=max(.7*px,b*.05);c.strokeStyle=INK;c.stroke();c.beginPath();c.arc(x,y-h,max(chief?1.9*px:1.3*px,b*(chief?.13:.085)),0,TAU);c.fillStyle=chief?'#ffd35a':'#a9713a';c.fill();c.stroke();return C}
/* Ships: one square sail on a boat, a broad hull and a striped sail on a merchantman, a low hull with oars and a red sail on a galley. */
function vessel(b,px,hull,col){const C=sheet(b*1.7+4*px,b*1.5+4*px),c=C.getContext('2d');c.translate(C.width/2,b*1.1+2*px);c.scale(b,b);c.lineJoin=c.lineCap='round';c.lineWidth=max(.8*px/b,.05);c.strokeStyle=INK;const w=[.44,.6,.74][hull],h=[.18,.28,.18][hull],a=[.26,.34,.28][hull];
 c.strokeStyle='rgba(248,252,244,.85)';c.beginPath();c.moveTo(-w-.08,h*.9);c.quadraticCurveTo(-w*.4,h*1.35,0,h*.95);c.quadraticCurveTo(w*.5,h*1.35,w+.1,h*.85);c.stroke();c.strokeStyle=INK;if(hull===2){c.beginPath();for(let i=-3;i<=3;i++){c.moveTo(i*.16,0);c.lineTo(i*.16-.1,.28)}c.stroke()}
 c.beginPath();c.moveTo(-w,-.1);c.quadraticCurveTo(-w*.75,h,0,h);c.quadraticCurveTo(w*.7,h,w,-.18);c.quadraticCurveTo(w*.5,-.02,0,-.02);c.quadraticCurveTo(-w*.6,-.02,-w,-.1);c.closePath();c.fillStyle='#8a5a30';c.fill();c.stroke();c.beginPath();c.moveTo(0,-.02);c.lineTo(0,-.9);c.stroke();
 const sail=()=>{c.beginPath();c.moveTo(-a,-.8);c.lineTo(a,-.8);c.quadraticCurveTo(a*1.25,-.5,a*.95,-.2);c.quadraticCurveTo(0,-.1,-a*.95,-.2);c.quadraticCurveTo(-a*.75,-.5,-a,-.8);c.closePath()};sail();c.fillStyle=hull===2?'#b8392a':'#fbf2dc';c.fill();if(hull===1){c.save();c.clip();c.fillStyle=col;for(const d of [-.72,.12])c.fillRect(d*a,-.9,.5*a,.9);c.restore()}sail();c.stroke();c.beginPath();c.moveTo(0,-.92);c.lineTo(.26,-.98);c.lineTo(0,-1.06);c.closePath();c.fillStyle=col;c.fill();c.stroke();return C}

/* ---- Names ---- */

/* A people's name on a ribbon, bent a little, its ends in their colour. */
function banner(name,f,col,px,strong){const M=sheet(1,1).getContext('2d'),font=`${strong?700:600} ${f}px ${SERIF}`,gap=f*.045;M.font=font;const wide=[...name].map(ch=>M.measureText(ch).width+gap),w=wide.reduce((a,b)=>a+b,0),pad=f*.55,tail=f*.85,h=f*1.42,sag=min(f*.34,w*.05),L=w+2*pad,C=sheet(L+2*tail+4*px,h+sag+f*.5+4*px),c=C.getContext('2d'),x0=(C.width-L)/2,y0=2*px+sag,at=t=>y0-sag*(1-(2*t-1)**2);c.lineJoin='round';c.strokeStyle=INK;c.lineWidth=max(.8*px,f*.06);
 for(const d of [-1,1]){const a=d<0?x0+f*.32:x0+L-f*.32,e=a+d*(tail+f*.2),y=y0+f*.34;shape(c,[[a,y],[e,y+f*.05],[e-d*f*.36,y+h*.52],[e,y+h],[a,y+h*.96]]);c.fillStyle=col;c.fill();c.fillStyle='rgba(40,24,12,.18)';c.fill();c.stroke();shape(c,[[a,y+h*.96],[a-d*f*.32,y0+h],[a,y0+h]]);c.fillStyle=INK;c.fill()}
 c.beginPath();for(let i=0;i<=16;i++)c.lineTo(x0+L*i/16,at(i/16));for(let i=16;i>=0;i--)c.lineTo(x0+L*i/16,at(i/16)+h);c.closePath();c.fillStyle='#f8eed6';c.fill();c.stroke();c.lineWidth=max(1.1*px,f*.1);c.strokeStyle=col;c.beginPath();for(const q of [.13,.87]){for(let i=0;i<=16;i++)c[i?'lineTo':'moveTo'](x0+L*i/16,at(i/16)+h*q)}c.globalAlpha=strong?1:.75;c.stroke();c.globalAlpha=1;
 c.font=font;c.fillStyle='#2b1c12';c.textBaseline='middle';c.textAlign='center';let x=x0+pad;[...name].forEach((ch,i)=>{const m=x+wide[i]/2,t=(m-x0)/L;c.save();c.translate(m,at(t)+h*.53);c.rotate(atan2(sag*4*(2*t-1),L));c.fillText(ch,0,0);c.restore();x+=wide[i]});C.box=[L+tail*1.6,h+sag];return C}

/* Where each name goes: on its own land, near the middle of the largest piece of it, off the houses if it can be, and never over another name. */
function placeNames(st,v,taken){const {k,ox,oy,px,g,s}=st,{G}=g,T=st.T,most=max(1,...v.tribes.map(t=>t.people||1)),out=[],edge=st.rim+4*px;
 const hits=(a,b)=>max(0,min(a[2],b[2])-max(a[0],b[0]))*max(0,min(a[3],b[3])-max(a[1],b[1]));
 const all=[...st.pieces].filter(([o])=>T.has(o)).map(([o,cells])=>[T.get(o),cells]).sort((a,b)=>(b[0].id===st.picked)-(a[0].id===st.picked)||(b[0].people||0)-(a[0].people||0)),done=[],were=st.were||new Map;st.were=new Map;
 for(const [t,cells] of all){const inView=cells.filter(c=>{const x=G.X[c]*k+ox,y=G.Y[c]*k+oy;return x>edge&&y>edge&&x<st.W-edge&&y<st.H-edge});if(!inView.length)continue;let mx=0,my=0;for(const c of inView){mx+=G.X[c];my+=G.Y[c]}mx/=inView.length;my/=inView.length;
  const full=clamp(s*.225/px,9.4,17)*(.88+.32*sqrt((t.people||1)/most))*(t.id===st.picked?1.12:1);let best=null;
  for(const f of [full,max(8.4,full*.8)]){const C=st.art(['banner',t.name,f.toFixed(1),st.colour(t),t.id===st.picked].join('|'),()=>banner(t.name,f*px,st.colour(t),px,t.id===st.picked)),[w,h]=C.box;
   const spots=inView.length>90?inView.filter((_,i)=>i%2===0):inView;for(const c of spots)for(const [i,[dx,dy]] of [[0,.48],[0,-.52],[.5,.02],[-.5,.02],[0,.82],[0,-.86]].entries()){if(i>3&&cells.length>3)continue;const X=(G.X[c]+dx)*k+ox,Y=(G.Y[c]+dy)*k+oy,box=[X-w/2,Y-h/2,X+w/2,Y+h/2];if(box[0]<edge||box[1]<edge||box[2]>st.W-edge||box[3]>st.H-edge||done.some(b=>hits(b,box)>0))continue;
    let cost=hypot(G.X[c]+dx-mx,G.Y[c]+dy-my)*.55+(i>3?.8:0);for(const b of taken){const a=hits(b,box);if(a)cost+=.4+2.6*a/(w*h)}for(const q of [-.45,0,.45]){const n=G.at((X+q*w-ox)/k,(Y-oy)/k);if(n<0||v.owner[n]!==t.id)cost+=n>=0&&v.owner[n]>=0?.55:.3}
    const id=c*8+i;if(were.get(t.id)===id)cost-=.7;if(!best||cost<best.cost)best={cost,id,C,x:X/1-ox,y:Y-oy,box,t}}if(best)break}
  if(best){st.were.set(t.id,best.id);const pad=2*px,b=best.box;done.push([b[0]-pad,b[1]-pad,b[2]+pad,b[3]+pad]);out.push({t,C:best.C,x:best.x/k,y:best.y/k})}}
 return out}

/* ---- One frame ---- */

const states=new WeakMap,stateOf=cv=>{let st=states.get(cv);if(!st)states.set(cv,st={zoom:1,x:null,y:null,places:new Map,stamps:new Map,moved:-1e9});return st};

/* Whose colour lies on each parcel. A people without bounds has its own only round its houses and on its fields: the rest of its range is open country. */
function grounds(G,v,T){const lived=new Set;for(const t of v.tribes||[])if(unbounded(t))for(const [c] of t.camps||[]){lived.add(c);for(let i=0;i<G.sides;i++)lived.add(G.across(c,i))}
 return v.owner.map((o,c)=>{const t=T.get(o);return t&&unbounded(t)&&!lived.has(c)&&!v.plots?.[c]?-1:o})}
/* Take in a new view: what is where now, and where camps glide to. */
function adopt(st,v,o){const key=[v.seed,v.side,!!v.hex,(v.terrain||[]).join(''),(v.rivers||[]).join()].join('|');if(st.world!==key){st.world=key;st.g=survey(v);st.places=new Map;st.zoom=1;st.x=st.y=null;st.held=st.faithful=st.spoken=st.beside=null;st.were=null;const g=st.g;g.steppe=new Set(v.steppe||[]);const open=[...g.terrain.keys()].filter(c=>g.terrain[c]===PLAINS);g.lushness=v=>{let n=0;for(const c of open)n+=v.season[c];return open.length?clamp((n/open.length-.6)/.8,0,1)*.85:0};berth(st)}
 st.v=v;st.T=new Map((v.tribes||[]).map(t=>[t.id,t]));const {G}=st.g,ground=grounds(G,v,st.T),held=ground.join()+'|'+v.owner.join();if(st.held?.key!==held){st.held={key:held,...regions(st.g,ground)};st.pieces=pieces(G,v.owner,st.g.terrain)}
 const next=new Map;for(const t of v.tribes||[]){const era=eraOf(t);for(const [c,n,farm,goats,cattle,fort,who,tier,san] of t.camps||[]){const x=G.X[c],y=G.Y[c],old=st.places.get(who);next.set(who,{t,era,c,n,farm,goats,cattle,fort,tier,san,who,x,y,px:old&&!o.still?old.px:x,py:old&&!o.still?old.py:y})}}st.places=next;
 st.at=new Map;for(const p of next.values()){const q=st.at.get(p.c);if(!q||p.n>q.n)st.at.set(p.c,p)}}
/* The largest piece of land each people holds in one. */
function pieces(G,owner,terrain){const seen=new Uint8Array(G.N),out=new Map;for(let c=0;c<G.N;c++){if(seen[c]||owner[c]<0||terrain[c]===SEA)continue;const all=[c];seen[c]=1;for(let i=0;i<all.length;i++)for(let k=0;k<G.sides;k++){const n=G.across(all[i],k);if(n>=0&&!seen[n]&&owner[n]===owner[c]&&terrain[n]!==SEA){seen[n]=1;all.push(n)}}if(all.length>(out.get(owner[c])?.length||0))out.set(owner[c],all)}return out}
/* The emptiest stretch of sea, for the compass. */
function berth(st){const {G,dry}=st.g;let best=null;for(let y=.2;y<G.h;y+=.25)for(let x=.2;x<G.w;x+=.25){let r=.35;for(;r<1.7;r+=.1){let hit=false;for(let a=0;a<16&&!hit;a++)hit=dry(x+cos(a*TAU/16)*r,y+sin(a*TAU/16)*r);if(hit)break}r=min(r,x+.25,y+.2,G.w+.25-x,G.h+.2-y);if(!best||r>best[2]+.02)best=[x,y,r]}st.rose=best&&best[2]>.85?[best[0],best[1]+best[2]*.08,min(1.35,best[2]*.72)]:null}

/* How large everything is, and which part of the sheet is seen. */
function look(st,W,H,px){const {G}=st.g,rim=st.rim=round(clamp(min(W,H)*.014,5*px,11*px)),m=.42,w=G.w+2*m,h=G.h+2*m,k0=min((W-2*rim)/w,(H-2*rim)/h),most=max(4,240*px/k0);st.zoom=clamp(st.zoom,1,most);const k=k0*st.zoom;if(st.x==null){st.x=G.w/2;st.y=G.h/2}
 const hold=(at,size,span,low)=>{const free=span-2*rim-(size+2*m)*k;return free>=0?rim+free*low+m*k:clamp(span/2-at*k,span-rim-(size+m)*k,rim+m*k)},ox=hold(st.x,G.w,W,.5),oy=hold(st.y,G.h,H,.38);st.x=(W/2-ox)/k;st.y=(H/2-oy)/k;const css=k/px;
 if(st.cornerFor!==W+'x'+H){st.cornerFor=W+'x'+H;const hid=left=>{let n=0;for(let i=0;i<12;i++)for(let j=0;j<4;j++){const x=rim+(8+i*18)*px;n+=st.g.dry(((left?x:W-x)-ox)/k,(H-rim-(8+j*11)*px-oy)/k)}return n};st.barRight=st.zoom===1&&hid(true)>hid(false)}
 Object.assign(st,{W,H,px,k,k0,most,ox,oy,fitted:st.zoom===1,s:px*(css<56?max(css*1.16,24):65*(css/56)**.62)})}

function atlas(ctx,v,o={}){const cv=ctx.canvas,W=cv.width,H=cv.height,st=stateOf(cv),now=o.now??performance.now(),px=o.dpr??(cv.clientWidth?max(.5,W/cv.clientWidth):globalThis.devicePixelRatio||1);if(!v||!W||!H)return false;
 const show={...SHOWN,...o.layers},dt=min(100,now-(st.last??now));st.last=now;const fresh=st.v!==v;if(fresh)adopt(st,v,o);
 st.colour=o.colour||colour;if(st.picked!==(o.picked??null))st.were=null;st.picked=o.picked??null;look(st,W,H,px);const {k,ox,oy,g,s,T}=st,{G}=g,u=k;
 if(st.stampSize!==s+'/'+px||st.stamps.size>900){st.stamps.clear();st.stampSize=s+'/'+px}
 st.art=(key,make)=>{let c=st.stamps.get(key);if(!c)st.stamps.set(key,c=make());return c};
 /* while the sheet is being moved, slide what there is; ink it anew once it lies still */
 const moving=[k,ox,oy].join()!==st.drawn,size=[W,H,px,st.world,show.terrain].join('|');st.drawn=[k,ox,oy].join();if(moving&&st.groundAt)st.moved=now;const settled=now-st.moved>140,place=[k,ox,oy].join(),blank=st.groundSize!==size;
 const inkGround=blank||st.groundAt!==place&&settled;if(inkGround){layGround(st,show);st.groundSize=size;st.groundAt=place;st.under=[k,ox,oy];if(o.probe)o.probe('ground',performance.now()-now)}
 const aligned=st.groundAt===place,what=[st.picked,o.fast&&1,JSON.stringify(show),o.colour?1:0].join('|');let redone=inkGround;
 if(aligned&&(inkGround||fresh||st.landWhat!==what)||fresh&&!aligned){if(aligned)layLand(st,v,o,show);else{const now=[st.k,st.ox,st.oy,st.s];[st.k,st.ox,st.oy]=st.under;layLand(st,v,o,show);[st.k,st.ox,st.oy,st.s]=now}st.landWhat=what;redone=true;st.sheetFits=aligned?st.fitted:st.sheetFits}
 /* the whole sheet, as it was before it was moved, to lie under what has not been inked yet */
 if(!aligned&&st.sheetFits){const m=min(1,1400/max(W,H)),w=ceil(W*m),h=ceil(H*m),U=st.whole=st.whole?.width===w&&st.whole.height===h?st.whole:sheet(w,h);U.getContext('2d').drawImage(st.sheet,0,0,w,h);st.wholeAt=st.under;st.sheetFits=false}

 /* camps glide to where they are now */
 let gliding=false;const pull=o.fast||o.still?1:min(1,dt/140);for(const p of st.places.values()){p.px+=(p.x-p.px)*pull;p.py+=(p.y-p.py)*pull;if(abs(p.x-p.px)+abs(p.y-p.py)>.004)gliding=true;else{p.px=p.x;p.py=p.y}}
 const live=l=>(l||[]).filter(f=>now-f.start<f.ms),fights=live(o.fights),heists=live(o.heists),strikes=live(o.strikes);
 const acting=fights.length+heists.length+strikes.length>0,frame=[place,o.cell,o.you,o.gang,what].join('/');if(!redone&&!gliding&&!acting&&!st.acted&&st.frame===frame&&!o.force)return !settled;st.frame=frame;st.acted=acting;

 const c=ctx;c.save();c.setTransform(1,0,0,1,0,0);c.globalAlpha=1;c.globalCompositeOperation='source-over';c.lineCap=c.lineJoin='round';
 if(aligned)c.drawImage(st.sheet,0,0);else{c.fillStyle=DEEP;c.fillRect(0,0,W,H);const under=(im,[a,x,y],z=1)=>{const f=k/a;c.drawImage(im,ox-x*f,oy-y*f,im.width*f*z,im.height*f*z)};if(st.whole&&st.wholeAt)under(st.whole,st.wholeAt,W/st.whole.width);under(st.sheet,st.under)}
 const X=x=>x*k+ox,Y=y=>y*k+oy,at=n=>{const p=st.at.get(n);return p?[X(p.px),Y(p.py)]:[X(G.X[n]),Y(G.Y[n])]},seen=(x,y)=>x>-s&&y>-s&&x<W+s&&y<H+s,hue=t=>t?st.colour(t):'#8a8578',dimmed=id=>st.picked!=null&&st.picked!==id?.35:1,put=(C,x,y)=>c.drawImage(C,round(x-C.width/2),round(y-C.height/2)),F={c,st,v,o,k,u,s,px,X,Y,at,now,hue,dimmed,put,T,G,still:!!o.still};
 if(show.trade)lanes(F);

 /* what hangs over each place, side by side */
 const signs=new Map,hang=(n,kind,tribe,gang)=>{if(n<0||n>=G.N)return;const l=signs.get(n)||[];signs.set(n,l);const q=l.find(x=>x.kind===kind&&kind!=='mask');if(q)q.mine||=tribe===st.picked;else l.push({kind,mine:tribe===st.picked,gang})};
 if(show.politics)for(const [id,way,,n] of v.rule||[])hang(n,'rule'+way,id);
 const tiny=u/px<15;if(!tiny){for(const h of [...v.guilds||[]].sort((a,b)=>a[1]-b[1]))hang(h[4],'guild'+h[1],h[3]);const lords=new Map;for(const h of v.noble_houses||[])if(h[8]>=0&&(h[5]||h[6]))lords.set(h[8]+'|'+h[2],h[6]>0||lords.get(h[8]+'|'+h[2]));for(const [n,t] of v.chariot_camps||[])lords.set(n+'|'+t,true);for(const [q,wheel] of lords){const [n,t]=q.split('|').map(Number);hang(n,wheel?'wheel':'noble',t)}}
 for(const m of v.gangs||[])hang(m.boss[1],'mask',m.tribe,m.id);
 const b=max(8.6*px,s*.19),taken=[],labels=[],stalls=show.trade?new Map((v.markets||[]).map(m=>[m[0],m[1]])):new Map,bands=new Map;for(const w of v.warbands||[])if(w[2]>=0)bands.set(w[2],[...bands.get(w[2])||[],w]);const camps=[...st.places.values()].sort((a,b)=>a.py-b.py||a.n-b.n),shut=new Map((v.sieges||[]).map(x=>[x[0],x]));
 for(const p of camps){const x=X(p.px),y=Y(p.py),top=st.at.get(p.c)===p;if(!seen(x,y))continue;const herd=[p.goats,p.cattle].map(n=>ceil(n/6)*6),col=hue(p.t),look={...p,goats:herd[0],cattle:herd[1]},C=st.art([show.density,p.tier,round(p.n/4),2*p.farm>p.n,plan(p).wall,herd,p.who%997,p.san>=75?2:p.san>=25?1:0,p.era,col].join('|'),()=>settlement(look,col,s,px,show.density)),R=C.R;
  c.globalAlpha=dimmed(p.t.id);put(C,x,y);taken.push([x-R,y-R*.95,x+R,y+R*.85]);
  if(!top)continue;
  (bands.get(p.c)||[]).slice(0,4).forEach((w,i)=>{const P=st.art('pennant'+!!w[7],()=>pennant(b*1.15,px,w[7]));c.globalAlpha=o.gang!=null?.25:dimmed(w[1]);c.drawImage(P,round(x-R-b*.12-i*b*.5-P.width),round(y+b*.35+i*b*.16-P.height))});
  if(stalls.has(p.c)){const S=st.art('stall',()=>stall(b*1.25,px));c.globalAlpha=dimmed(stalls.get(p.c));const a=x+R*.82+b*.55,d=y+R*.5+b*.25;put(S,a,d);taken.push([a-b*.7,d-b*.7,a+b*.7,d+b*.6]);stalls.delete(p.c)}
  if(shut.has(p.c)){host(F,x,y,R,shut.get(p.c));shut.delete(p.c)}
  row(F,signs.get(p.c),x,y-R*.8-b*(p.tier===2?1.15:.85),b,taken);signs.delete(p.c);
  /* what the place was called, where anybody knows */
  const known=v.named?.[p.c];if(known&&s/px>26){const f=max(11*px,s*.17);c.font=`600 ${f}px ${SERIF}`;const a=x+max(R,s*.52)+3*px;labels.push(()=>{c.globalAlpha=dimmed(p.t.id);c.font=`600 ${f}px ${SERIF}`;c.textAlign='left';c.textBaseline='middle';c.lineJoin='round';c.lineWidth=3*px;c.strokeStyle='rgba(243,230,198,.85)';c.strokeText(known,a,y);c.fillStyle=INK;c.fillText(known,a,y);});taken.push([a,y-f/2,a+c.measureText(known).width,y+f/2])}}
 for(const [n,l] of signs)row(F,l,X(G.X[n]),Y(G.Y[n])-b,b,taken);for(const [n,t] of stalls){c.globalAlpha=dimmed(t);put(st.art('stall',()=>stall(b*1.25,px)),X(G.X[n])+b,Y(G.Y[n])+b*.6)}for(const [n,x] of shut)host(F,X(G.X[n]),Y(G.Y[n]),s*.25,x);
 c.globalAlpha=1;
 if(o.cell!=null&&o.cell>=0&&o.cell<G.N){const path=new Path2D;for(let i=0;i<G.sides;i++){const [x,y]=G.corner(o.cell,i);path.lineTo(X(mix(G.X[o.cell],x,.95)),Y(mix(G.Y[o.cell],y,.95)))}path.closePath();for(const [w,col] of [[max(4*px,s*.075),INK],[max(2*px,s*.04),'#ffe9a8']]){c.lineWidth=w;c.strokeStyle=col;c.stroke(path)}}
 mobs(F,heists);waylaid(F,strikes);battles(F,fights);
 /* whoever the reader is living as: a red pin over their camp */
 if(o.you!=null&&o.you>=0&&o.you<G.N){const [x,y]=at(o.you),r=max(5*px,s*.11),h=y-max(12*px,s*.3);c.beginPath();c.moveTo(x,y);c.bezierCurveTo(x-r*.35,h+r*1.5,x-r,h+r*.8,x-r,h);c.arc(x,h,r,PI,TAU);c.bezierCurveTo(x+r,h+r*.8,x+r*.35,h+r*1.5,x,y);c.closePath();c.lineWidth=max(3.5*px,r*.45);c.strokeStyle='#fdf3d8';c.stroke();c.fillStyle='#b3261e';c.fill();c.lineWidth=max(px,r*.14);c.strokeStyle=INK;c.stroke();c.beginPath();c.arc(x,h,r*.4,0,TAU);c.fillStyle='#fdf3d8';c.fill()}
 dots(c,st,max(1,round(DOT*px*min(2,sqrt(st.zoom||1)))));for(const f of labels)f();c.globalAlpha=1;
 const bar=scaleBar(F);
 /* names, kept where they are until something changes */
 if(show.politics||show.faiths||show.tongues){if(redone||moving||!st.names||st.namesFor!==frame){st.names=placeNames(st,v,[...taken,bar]);st.namesFor=frame;st.names.push()}for(const n of st.names){c.globalAlpha=st.picked!=null&&st.picked!==n.t.id?.55:1;put(n.C,X(n.x),Y(n.y))}c.globalAlpha=1}
 border(F);scaleBar(F,true);c.restore();
 return gliding||acting||!settled||!aligned}

/* The signs over a place, in a row. */
function row({c,st,o,put,px},l,x,y,b,taken){if(!l)return;const wide=l.reduce((s,q)=>s+(q.kind==='mask'?1.15:.98),0)*b;let a=x-wide/2;for(const q of l){const w=(q.kind==='mask'?1.15:.98)*b,big=q.kind==='mask'?q.gang===o.gang?1.5:1.18:1;c.globalAlpha=o.gang!=null?q.gang===o.gang?1:.25:st.picked!=null&&!q.mine?.35:1;put(st.art(['sign',q.kind,big].join(),()=>sign(q.kind,b*big,px)),a+w/2,y);a+=w}c.globalAlpha=1;taken.push([x-wide/2,y-b*.55,x+wide/2,y+b*.55])}

/* The sheet's edge: a margin of bare paper, two lines and a measure between them. */
function border({c,st,px}){const {W,H,rim}=st,l=max(1,round(px));c.fillStyle=PAPER;for(const r of [[0,0,W,rim],[0,H-rim,W,rim],[0,0,rim,H],[W-rim,0,rim,H]])c.fillRect(...r);const a=round(rim*.28),b=rim-a-l,n=2*max(4,round(W/(92*px))),m=2*max(4,round(H/(92*px)));c.fillStyle=INK;for(let i=0;i<n;i+=2){const x=rim+(W-2*rim)*i/n,w=(W-2*rim)/n;c.fillRect(x,a+l,w,b-a-l);c.fillRect(x+w,H-b,w,b-a-l)}for(let i=0;i<m;i+=2){const y=rim+(H-2*rim)*i/m,h=(H-2*rim)/m;c.fillRect(a+l,y,b-a-l,h);c.fillRect(W-b,y+h,b-a-l,h)}
 c.lineWidth=l;c.strokeStyle=INK;for(const q of [a+l/2,b+l/2])c.strokeRect(q,q,W-2*q,H-2*q);c.lineWidth=l*.7;c.globalAlpha=.6;c.strokeRect(rim+l*1.6,rim+l*1.6,W-2*rim-l*3.2,H-2*rim-l*3.2);c.globalAlpha=1}
/* A measure of distance: two equal lengths, a round number of kilometres, about a quarter of what is seen. Without paint it only says where it goes. */
function scaleBar({c,st,v,px},paint){const {W,H,k,rim}=st,per=k/((v.parcel_meters||1000)/1000),most=min((W-2*rim)*.15,130*px)/per;let km=0;for(let p=.001;p<=most;p*=10)for(const q of [1,2,5])if(q*p<=most)km=+(q*p).toPrecision(1);
 const w=km*per,f=11.5*px,h=5*px,pad=11*px,wide=2*w+2*pad+f*1.7,x=(st.barRight?W-rim-7*px-wide:rim+8*px)+pad,y=H-rim-10*px-f*1.45-h,box=[x-pad,y-9*px,x-pad+wide,H-rim-6*px];if(!paint||!km||!v.parcel_meters)return box;const far=km>=1?n=>n.toLocaleString('en'):n=>round(n*1000),unit=km>=1?'km':'m';
 c.fillStyle='rgba(248,238,214,.94)';c.strokeStyle=INK;c.lineWidth=max(1,.9*px);c.beginPath();c.rect(box[0],box[1],box[2]-box[0],box[3]-box[1]);c.fill();c.stroke();c.lineWidth=max(.5,.5*px);c.globalAlpha=.6;c.strokeRect(box[0]+2.4*px,box[1]+2.4*px,box[2]-box[0]-4.8*px,box[3]-box[1]-4.8*px);c.globalAlpha=1;
 c.lineWidth=max(1,.9*px);for(let i=0;i<4;i++){c.fillStyle=i%2?'#f8eed6':INK;c.fillRect(x+i*w/2,y,w/2,h);c.strokeRect(x+i*w/2,y,w/2,h)}
 c.fillStyle=INK;c.font=`600 ${f}px ${SERIF}`;c.textBaseline='top';c.textAlign='center';c.fillText('0',x,y+h+2.5*px);c.fillText(far(km),x+w,y+h+2.5*px);c.fillText(`${far(2*km)} ${unit}`,x+2*w,y+h+2.5*px);return box}

/* ---- What moves ---- */

/* Ships under way along the sea lanes, over a wake, and at anchor off the camps they belong to. */
function lanes({c,st,v,s,px,u,X,Y,T,hue,dimmed,put,G}){const sea=n=>st.g.terrain[n]===SEA,all=(v.routes||[]).filter(r=>r[6]!=null&&(sea(r[0])||sea(r[1])));if(!all.length&&!v.fleet?.length&&!v.landfalls?.length)return;
 c.setLineDash([max(3*px,s*.05),max(4*px,s*.085)]);c.lineWidth=max(1.5*px,s*.032);c.strokeStyle='rgba(252,253,246,.9)';c.beginPath();for(const [a,b] of all){const x=X(G.X[a]),y=Y(G.Y[a]),x1=X(G.X[b]),y1=Y(G.Y[b]);c.moveTo(x,y);c.quadraticCurveTo((x+x1)/2+(rnd(min(a,b),max(a,b))-.5)*u*.3,(y+y1)/2+(rnd(max(a,b),min(a,b))-.5)*u*.3,x1,y1)}c.stroke();c.setLineDash([]);
 const ship=(h,size,t)=>st.art(['ship',h,size,hue(t)].join(),()=>vessel(size,px,h,hue(t)));
 /* one ship to every few steps, where the lane is all sea */
 const seen=new Set;for(const [a,b,,tribe,,,hull] of all){if(!sea(a)||seen.has(a)||seen.has(b))continue;for(const n of [a,b]){seen.add(n);for(let i=0;i<G.sides;i++)seen.add(G.across(n,i))}c.globalAlpha=dimmed(tribe);put(ship(hull,max(13*px,s*.42),T.get(tribe)),X(G.X[a]),Y(G.Y[a])-s*.1)}
 for(const [n,tribe,...many] of v.fleet||[]){let i=0;while(i<G.sides&&!(G.across(n,i)>=0&&sea(G.across(n,i))))i++;if(i===G.sides)continue;const m=G.across(n,i),x=X(mix(G.X[n],G.X[m],.68)),y=Y(mix(G.Y[n],G.Y[m],.68));c.globalAlpha=dimmed(tribe);many.slice(0,3).map((q,h)=>[q,h]).filter(q=>q[0]).forEach(([,h],j,l)=>put(ship(h,max(10*px,s*.3),T.get(tribe)),x+(j-(l.length-1)/2)*s*.3,y+j*s*.07))}
 /* those from beyond the sea, a little further out: traders under a grey hull, raiders under a black one */
 for(const [n,kind] of v.landfalls||[]){let i=0;while(i<G.sides&&!(G.across(n,i)>=0&&sea(G.across(n,i))))i++;if(i===G.sides)continue;const m=G.across(n,i),h=kind===1?2:kind===3?0:1;c.globalAlpha=1;put(st.art(['far',h,s,kind].join(),()=>vessel(max(12*px,s*.36),px,h,kind===1?INK:'#8a8578')),X(mix(G.X[n],G.X[m],.95)),Y(mix(G.Y[n],G.Y[m],.95)))}c.globalAlpha=1}
/* A host round a town: tents in its colour, their fires, and a broken red line that nobody crosses. */
function host({c,st,s,px,T,hue},x,y,R,[,by,on,n]){const t=T.get(by),many=max(7,min(16,round(n/4))),q=R+s*.13,r=max(2.4*px,s*.05);c.globalAlpha=st.picked!=null&&st.picked!==by&&st.picked!==on?.35:1;c.setLineDash([max(3*px,s*.055),max(2.4*px,s*.04)]);for(const [w,col] of [[max(3*px,s*.05),'rgba(248,237,211,.8)'],[max(1.6*px,s*.028),BLOOD]]){c.beginPath();c.ellipse(x,y,q-r*.6,(q-r*.6)*.8,0,0,TAU);c.lineWidth=w;c.strokeStyle=col;c.stroke()}c.setLineDash([]);for(let i=0;i<many;i++){const a=(i+.5)/many*TAU-PI/2;tent(c,x+cos(a)*(q+r*1.1),y+sin(a)*(q+r*1.1)*.84,r,hue(t),px)}c.globalAlpha=1}
const bend=(ax,ay,bx,by,k)=>[(ax+bx)/2-(by-ay)*k,(ay+by)/2+(bx-ax)*k],along=(a,m,b,t)=>[(1-t)**2*a[0]+2*t*(1-t)*m[0]+t*t*b[0],(1-t)**2*a[1]+2*t*(1-t)*m[1]+t*t*b[1]];
/* A few people on foot, seen from afar: a head over a cloak, and what they carry. */
function walker(c,x,y,r,col,px,load,spear){c.lineWidth=max(.7*px,r*.2);c.strokeStyle=INK;c.lineCap=c.lineJoin='round';if(spear){c.beginPath();c.moveTo(x+r*.85,y+r*1.1);c.lineTo(x+r*.85,y-r*2);c.stroke()}c.beginPath();c.moveTo(x,y-r*.8);c.quadraticCurveTo(x+r*.95,y-r*.4,x+r*.8,y+r*1.1);c.lineTo(x-r*.8,y+r*1.1);c.quadraticCurveTo(x-r*.95,y-r*.4,x,y-r*.8);c.closePath();c.fillStyle=col;c.fill();c.stroke();c.beginPath();c.arc(x,y-r*1.05,r*.55,0,TAU);c.fillStyle='#e8c79a';c.fill();c.stroke();if(load){c.beginPath();c.arc(x-r*.6,y-r*1.3,r*.62,0,TAU);c.fillStyle='#ffd35a';c.fill();c.stroke()}}
/* The gang picked out: who works for the boss and who pays them; and thieves on their way. */
function mobs({c,st,v,o,s,px,at,now,still},heists){const m=(v.gangs||[]).find(m=>m.id===o.gang);if(m){const cells=l=>[...new Set(l.map(p=>p[1]))].filter(n=>n>=0);if(m.boss[1]>=0){const A=at(m.boss[1]);for(const [l,col,dash] of [[cells(m.men),INK,[]],[cells(m.payers),'#8a6200',[max(4*px,s*.08),max(4*px,s*.07)]]])for(const n of l){if(n===m.boss[1])continue;const B=at(n);for(const [w,q,d] of [[max(4*px,s*.075),PALE,[]],[max(2*px,s*.036),col,dash]]){c.setLineDash(d);c.lineWidth=w;c.strokeStyle=q;c.beginPath();c.moveTo(...A);c.quadraticCurveTo(...bend(...A,...B,.08),...B);c.stroke()}c.setLineDash([])}}
  /* a coin for each who pays, a black dot for each who works for the boss */
  const count=new Map;for(const [l,i] of [[m.men,0],[m.payers,1]])for(const [,n] of l)if(n>=0){const q=count.get(n)||[0,0];q[i]++;count.set(n,q)}const r=max(2.2*px,s*.04);for(const [n,q] of count){const [x,y]=at(n);q.forEach((many,i)=>{for(let j=0;j<many;j++){c.beginPath();c.arc(x+(j%7-3)*r*2.4,y+s*(i?.36:-.38)+(i?1:-1)*floor(j/7)*r*2.4,r,0,TAU);c.fillStyle=i?'#ffd35a':INK;c.strokeStyle=i?INK:PALE;c.lineWidth=max(.8*px,s*.016);c.fill();c.stroke()}})}}
 for(const h of heists){const [,from,to,food,caught]=h.j,q=(now-h.start)/h.ms,A=at(from),B=at(to),near=from===to,M=bend(...A,...B,.1);c.globalAlpha=min(1,(1-q)*5);const out=q<.45,t=still?1:out?q/.45:q<.55?1:1-(q-.55)/.45,r=max(2.4*px,s*.044);if(!near){c.lineWidth=max(1.1*px,s*.02);c.strokeStyle=INK;c.setLineDash([max(2*px,s*.03),max(3*px,s*.05)]);c.beginPath();c.moveTo(...A);c.quadraticCurveTo(...M,...B);c.stroke();c.setLineDash([])}
  if(!out&&caught)for(const [w,col] of [[max(4*px,s*.1),PALE],[max(2.2*px,s*.055),BLOOD]]){const d=max(4*px,s*.12);c.lineWidth=w;c.strokeStyle=col;c.beginPath();c.moveTo(B[0]-d,B[1]-d);c.lineTo(B[0]+d,B[1]+d);c.moveTo(B[0]+d,B[1]-d);c.lineTo(B[0]-d,B[1]+d);c.stroke()}
  for(let i=0;i<3;i++){const a=now/500+i*2.1,[x,y]=near?[A[0]+cos(a)*s*.3,A[1]+sin(a)*s*.24]:along(A,M,B,t);walker(c,near?x:x+(i-1)*r*2.4,near?y:y+(i%2)*r*1.4,r,'#2a2230',px,!out&&food>0)}c.globalAlpha=1}}
/* Travellers stopped on the road: crossed blades in a red ring for a fight, a coin for a toll. */
function waylaid({c,s,px,X,Y,G,now,still},strikes){for(const a of strikes){const q=(now-a.start)/a.ms,x=X(G.X[a.c]),y=Y(G.Y[a.c]),r=max(7*px,s*.19)*(still?1:min(1,.5+q*4)),col=a.toll?'#7a4a22':BLOOD,all=min(1,(1-q)*3);c.globalAlpha=all;if(!still){const w=q*3%1;c.globalAlpha=all*(1-w);c.beginPath();c.arc(x,y,r*(1.2+w*1.5),0,TAU);c.lineWidth=max(1.4*px,s*.034);c.strokeStyle=col;c.stroke();c.globalAlpha=all}
  c.beginPath();c.arc(x,y,r*1.2,0,TAU);c.fillStyle='#f8eed6';c.fill();c.lineWidth=max(3.2*px,r*.26);c.strokeStyle=INK;c.stroke();c.lineWidth=max(1.8*px,r*.15);c.strokeStyle=col;c.stroke();
  if(a.toll){c.beginPath();c.arc(x,y,r*.66,0,TAU);c.fillStyle='#c98b45';c.fill();c.lineWidth=max(px,r*.12);c.strokeStyle=INK;c.stroke();c.beginPath();c.arc(x,y,r*.36,0,TAU);c.lineWidth=max(.7*px,r*.08);c.stroke()}else for(const d of [-1,1]){const f=(p,w,z)=>{c.lineWidth=w;c.strokeStyle=z;c.beginPath();c.moveTo(x+d*p[0]*r,y+p[1]*r);c.lineTo(x+d*p[2]*r,y+p[3]*r);c.stroke()};f([-.62,.62,.7,-.7],max(2.4*px,r*.24),INK);f([-.4,.4,.64,-.64],max(.9*px,r*.1),'#e8e6dc');f([-.66,.12,-.14,.64],max(1.5*px,r*.15),INK)}c.globalAlpha=1}}
/* A battle: the party marches out, they clash, raiders go home with what they took. */
function battles({c,st,o,s,px,X,Y,G,T,hue,now},fights){const who=id=>T.get(id)||o.people?.get(id);
 for(const f of fights){const [aim,from,to,,won]=f.b,q=(now-f.start)/f.ms,A=[X(G.X[from]),Y(G.Y[from])],B=[X(G.X[to]),Y(G.Y[to])],mine=who(f.e[3])?hue(who(f.e[3])):INK,theirs=who(f.b[3])?hue(who(f.b[3])):INK,far=hypot(B[0]-A[0],B[1]-A[1]),M=bend(...A,...B,.12),clash=f.march?.42:0,home=f.march&&aim===0?.68:1;
  if(f.march&&far>1){const t=min(1,q/clash);c.setLineDash([max(4*px,s*.075),max(4*px,s*.075)]);for(const [w,col] of [[max(3.4*px,s*.06),'rgba(248,237,211,.75)'],[max(1.7*px,s*.032),mine]]){c.lineWidth=w;c.strokeStyle=col;c.beginPath();for(let i=0;i<=16;i++)c.lineTo(...along(A,M,B,t*i/16));c.stroke()}c.setLineDash([])}
  if(aim>0&&won&&q>=clash){const z=(q-clash)/(1-clash),big=aim===2?1.55:1;c.globalAlpha=max(0,1-max(0,z-.55)/.45);for(const [w,col] of [[max(5*px,s*.12),PALE],[max(3*px,s*.075),mine]]){c.lineWidth=w;c.strokeStyle=col;c.beginPath();for(let i=0;i<G.sides;i++){const [x,y]=G.corner(to,i),a=big*min(1,z*7);c.lineTo(X(mix(G.X[to],x,a)),Y(mix(G.Y[to],y,a)))}c.closePath();c.stroke()}c.globalAlpha=1}
  if(f.march&&(q<clash||q>home)){const back=q>home,t=back?1-(q-home)/(1-home):q/clash,n=back&&!won?3:6,r=max(2.7*px,s*.05),[x1,y1]=along(A,M,B,t),men=[];for(let i=0;i<n;i++)men.push([x1+(i%3-1)*r*2.5+(floor(i/3)%2)*r*1.2,y1+floor(i/3)*r*2.1+sin(now/90+i*1.7)*r*.25]);for(const [x,y] of men)walker(c,x,y,r,mine,px,back&&won,!back)}
  if(q>=clash){const z=(q-clash)/(1-clash),pop=min(1,z*7),big=(aim===2?1.3:1)*pop,r=max(10*px,s*.3)*big,[x,y]=B;c.globalAlpha=max(0,1-max(0,z-.55)/.45);
   c.beginPath();for(let i=0;i<22;i++){const a=i*PI/11+.1,d=r*(i%2?.74:1.18+.14*rnd(i,170));c.lineTo(x+cos(a)*d,y+sin(a)*d)}c.closePath();c.lineWidth=max(3.4*px,s*.06);c.strokeStyle=PALE;c.stroke();c.fillStyle='#d8502a';c.fill();c.lineWidth=max(1.2*px,s*.024);c.strokeStyle=INK;c.stroke();c.beginPath();c.arc(x,y,r*.76,0,TAU);c.fillStyle='#fbe7b0';c.fill();c.lineWidth=max(px,s*.016);c.stroke();
   /* crossed spears, the winner's on top */
   const l=r*.92,spear=(d,col)=>{const dir=[d*.75,-.75];for(const [w,k] of [[max(3.6*px,r*.26),INK],[max(2*px,r*.15),col]]){c.lineWidth=w;c.strokeStyle=k;c.beginPath();c.moveTo(x-dir[0]*l,y-dir[1]*l);c.lineTo(x+dir[0]*l*.9,y+dir[1]*l*.9);c.stroke()}shape(c,[[x+d*l*1.05,y-l*1.05],[x+d*l*.55,y-l*.85],[x+d*l*.62,y-l*.62],[x+d*l*.85,y-l*.55]]);c.fillStyle='#f2efe4';c.strokeStyle=INK;c.lineWidth=max(px,s*.018);c.fill();c.stroke()};won?(spear(-1,theirs),spear(1,mine)):(spear(1,mine),spear(-1,theirs));c.globalAlpha=1}}}

/* ---- Moving about ---- */

/* How many canvas pixels there are to one on the page, and where a point on the page is on the canvas, whatever way it sits in its box. */
const onto=(cv,X,Y)=>{const r=cv.getBoundingClientRect(),fit=getComputedStyle(cv).objectFit==='contain',q=fit?min(r.width/cv.width,r.height/cv.height):r.width/cv.width,z=fit?q:r.height/cv.height;return [(X-r.left-(r.width-cv.width*q)/2)/q,(Y-r.top-(r.height-cv.height*z)/2)/z,1/q]};
const parcel=(cv,X,Y)=>{const st=states.get(cv);if(!st?.g||!st.k)return -1;const [x,y]=onto(cv,X,Y);return x<0||y<0||x>cv.width||y>cv.height?-1:st.g.G.at((x-st.ox)/st.k,(y-st.oy)/st.k)};
/* Closer or farther by so many times, about a point of the canvas; the middle if none is given. */
function zoom(cv,times,x=cv.width/2,y=cv.height/2){const st=stateOf(cv);if(!st.k)return;const wx=(x-st.ox)/st.k,wy=(y-st.oy)/st.k;st.zoom=clamp(st.zoom*times,1,st.most);const k=st.k=st.k0*st.zoom;st.ox=x-wx*k;st.oy=y-wy*k;st.x=(cv.width/2-st.ox)/k;st.y=(cv.height/2-st.oy)/k;grip(cv,st)}
const shift=(cv,dx,dy)=>{const st=stateOf(cv);if(!st.k)return;st.ox+=dx;st.oy+=dy;st.x-=dx/st.k;st.y-=dy/st.k},grip=(cv,st)=>{const on=st.movable;if(on)cv.style.touchAction=st.zoom>1.001?'none':'pan-y'};
/* Let a canvas be moved about: drag, pinch, the wheel, a double tap, and the arrows, +, - and 0 when it has the focus. pick gets the parcel that is clicked (-1 for none), over the one pointed at. Where the page around it scrolls, the wheel only works with Ctrl held or once closer. scrolls may be a function that says whether it does just now. With keys off the arrows are left to the page. changed is called after every move, for pages that don't draw all the time. */
function hold(cv,{pick,over,scrolls=false,keys=true,changed=()=>{}}={}){const held=()=>typeof scrolls==='function'?scrolls():scrolls,st=stateOf(cv),down=new Map;st.movable=true;grip(cv,st);let far=0,from=null,tapped=[0,0,0];if(!cv.hasAttribute('tabindex'))cv.tabIndex=0;
 const pair=()=>{const [a,b]=[...down.values()];return [(a[0]+b[0])/2,(a[1]+b[1])/2,hypot(a[0]-b[0],a[1]-b[1])||1]};
 cv.addEventListener('pointerdown',e=>{if(e.pointerType==='mouse'&&e.button)return;down.set(e.pointerId,[e.clientX,e.clientY]);if(down.size===1)far=0;if(down.size===2){far=99;from=pair()}});
 cv.addEventListener('pointermove',e=>{const p=down.get(e.pointerId);if(!p){if(e.pointerType==='mouse'&&over)over(parcel(cv,e.clientX,e.clientY),e);return}const q=onto(cv,0,0)[2],dx=e.clientX-p[0],dy=e.clientY-p[1];if(down.size===1){far+=hypot(dx,dy);if(far<5)return;if(!cv.hasPointerCapture(e.pointerId))cv.setPointerCapture(e.pointerId);if(st.zoom>1){cv.style.cursor='grabbing';shift(cv,dx*q,dy*q);changed()}}
  down.set(e.pointerId,[e.clientX,e.clientY]);if(down.size===2){const to=pair(),[x,y]=onto(cv,to[0],to[1]);shift(cv,(to[0]-from[0])*q,(to[1]-from[1])*q);zoom(cv,to[2]/from[2],x,y);from=to;changed()}});
 const up=e=>{if(!down.delete(e.pointerId))return;cv.style.cursor='';if(e.type!=='pointerup'||far>=5||down.size)return;const [t,x,y]=tapped,twice=e.timeStamp-t<320&&hypot(e.clientX-x,e.clientY-y)<24;tapped=twice?[0,0,0]:[e.timeStamp,e.clientX,e.clientY];if(twice){const [a,b]=onto(cv,e.clientX,e.clientY);zoom(cv,2,a,b);changed()}else pick?.(parcel(cv,e.clientX,e.clientY),e)};cv.addEventListener('pointerup',up);cv.addEventListener('pointercancel',up);
 cv.addEventListener('wheel',e=>{if(held()&&!e.ctrlKey&&!e.metaKey&&st.zoom<=1.001)return;e.preventDefault();const [x,y]=onto(cv,e.clientX,e.clientY);zoom(cv,Math.exp(-clamp(e.deltaY*(e.deltaMode===1?30:1),-160,160)*(e.ctrlKey?.008:.0022)),x,y);changed()},{passive:false});
 cv.addEventListener('keydown',e=>{if(e.ctrlKey||e.metaKey||e.altKey)return;const d=cv.width*.12,to={ArrowLeft:[d,0],ArrowRight:[-d,0],ArrowUp:[0,d],ArrowDown:[0,-d]}[e.key];if(to&&!keys)return;if(to&&st.zoom>1)shift(cv,...to);else if(e.key==='+'||e.key==='=')zoom(cv,1.4);else if(e.key==='-')zoom(cv,1/1.4);else if(e.key==='0')whole(cv);else return;e.preventDefault();changed()})}
const whole=cv=>{const st=stateOf(cv);st.zoom=1;st.x=st.y=null;grip(cv,st)};
/* Give a canvas as many pixels as its box has on this screen. Says whether there is anything to draw on. */
const fit=(cv,most=2.5)=>{const q=min(globalThis.devicePixelRatio||1,most),w=round(cv.clientWidth*q),h=round(cv.clientHeight*q);if(!w||!h)return false;if(cv.width!==w)cv.width=w;if(cv.height!==h)cv.height=h;return true};
/* The colours of a layer, as [name, colour, id of the faith or the tongue], for a key beside the map. */
function key(v,layer){if(layer==='faiths'&&v.faiths){const held=v.tribes.filter(t=>!t.outcast),shown=new Set(held.flatMap(t=>[faithOf(v,t),secondOf(v,t)]));return v.faiths.filter(f=>shown.has(f.id)).map(f=>[f.name,godColour(v.faiths,f.id),f.id])}if(layer==='faiths'){const all=beliefs(v);return all.map(f=>{const t=v.tribes.find(t=>faithOf(v,t)===f);return [Array.isArray(t.faith)?t.faith[1]:`Faith ${f}`,WASHES[all.indexOf(f)%WASHES.length],f]})}if(layer==='tongues')return speech(v).map((n,i)=>[n,WASHES[(i+5)%WASHES.length],n]);if(layer==='politics')return v.tribes.filter(t=>!t.outcast).map(t=>[t.name,colour(t)]);if(layer==='density')return [['Two people','#5c100a']];return []}

/* A mark of the map by itself, as a canvas so many pixels wide, for a key beside it: name is the sign of row() or one of those below. */
const MARKS={camp:{n:14},farm:{n:14,farm:14},village:{n:26,farm:26,tier:1},town:{n:60,farm:60,tier:2},palisade:{n:14,fort:30},wall:{n:20,farm:20,tier:1,fort:60},stone:{n:46,farm:46,tier:2,fort:260},drains:{n:20,farm:20,tier:1,san:80},
 era0:{n:14,era:0},era1:{n:26,farm:26,tier:1,fort:55,era:1},era2:{n:26,farm:26,tier:1,fort:55,era:2},era3:{n:52,farm:52,tier:2,fort:130,era:3},era4:{n:56,farm:56,tier:2,fort:200,era:4}};
function mark(name,size,col='#2c5f98'){const C=sheet(size,size),c=C.getContext('2d'),px=size/26,m=size/2,s=size*2.2,on=im=>{const f=min(size/im.width,size/im.height);c.drawImage(im,m-im.width*f/2,m-im.height*f/2,im.width*f,im.height*f)};c.lineJoin=c.lineCap='round';
 if(MARKS[name]){const p={farm:0,goats:0,cattle:0,fort:0,tier:0,san:0,who:7,era:-1,...MARKS[name]},im=settlement(p,col,size*6,px*2),r=min(im.width/2,im.R*1.12);c.drawImage(im,im.width/2-r,im.height/2-r,2*r,2*r,0,0,size,size);return C}
 const ink={tree:()=>{for(const [x,y] of [[.3,.62],[.7,.62],[.5,.9]])tree(c,size*x,size*y,size*.24,3,px)},hill:()=>{hill(c,m*.8,size*.62,size*.75,size*.36,5,px);hill(c,m*1.25,size*.86,size*.7,size*.34,9,px)},peak:()=>peak(c,m,size*.94,size*.86,size*.86,4,px),dune:()=>{dune(c,m*.85,size*.55,size*.7,4,px);dune(c,m*1.2,size*.8,size*.7,8,px)},
  goats:()=>{for(const [x,y,l] of [[.3,.35],[.72,.42,1],[.45,.75]])goat(c,size*x,size*y,size*.13,px,false,l)},cattle:()=>{for(const [x,y,l] of [[.33,.36],[.62,.72,1]])goat(c,size*x,size*y,size*.18,px,true,l)},
  bridge:()=>bridge(c,m,m*1.1,-.35,size*2.8,px),mill:()=>mill(c,m,m*1.1,size*2.8,px),arches:()=>arches(c,size*.06,size*.72,size*2.3,px),grove:()=>grove(c,m,m,size*1.05,px),stones:()=>stones(c,m,size*.6,size*3,1,px),den:()=>den(c,m,size*.6,size*2.5,px),
  baths:()=>work(c,m,m,size*3,px,0,100,1),arena:()=>work(c,m,m,size*3,px,1,100,1),forum:()=>work(c,m,m,size*3,px,2,100,1),temple:()=>work(c,m,m*1.05,size*3,px,3,100,1),scaffold:()=>work(c,m,m*1.05,size*3,px,3,45,0),ruins:()=>work(c,m,m,size*3,px,3,30,1)};
 if(ink[name])ink[name]();else if(name.startsWith('ore'))ore(c,m,m,s,[0,+name[3],0,0],px);else if(name==='mine')ore(c,m,m,s*.9,[0,0,1,0],px);else if(name==='spent')ore(c,m,m,s*.9,[0,0,1,1],px);
 else on(name==='stall'?stall(size,px):name==='pennant'?pennant(size,px,true):name.startsWith('ship')?vessel(size,px,+name[4],col):sign(name,size,px));return C}
/* Bring a parcel into sight, if the sheet has been moved so that it isn't. */
function reach(cv,n){const st=stateOf(cv);if(!st.k||!st.g||!(st.zoom>1))return;const {G}=st.g,x=G.X[n]*st.k+st.ox,y=G.Y[n]*st.k+st.oy,m=st.k;shift(cv,clamp(x,m,max(m,cv.width-m))-x,clamp(y,m,max(m,cv.height-m))-y)}

/* The pens, for whoever else draws (see walk.js). */
const art={tree,tent,leanTo,house,roundHut,mudbrickHouse,bronzeHouse,ironHouse,goat,hearth,work,stones,tuft,rnd,noise,sheet};
return Object.assign(atlas,{art,LAYERS,mark,reach,SHOWN,STRIPED,colour,overlord,godColour,polityNoun,fit,hold,zoom,whole,key,at:parcel})})();
