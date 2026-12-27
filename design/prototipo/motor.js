// ---- motor de gota: une retangulos arredondados numa so forma liquida
const calmo=matchMedia('(prefers-reduced-motion:reduce)').matches;let lento=1;
const rr=(s,x,y)=>{const r=Math.min(s.r,s.w/2,s.h/2),qx=Math.abs(x-s.x-s.w/2)-s.w/2+r,qy=Math.abs(y-s.y-s.h/2)-s.h/2+r;return Math.hypot(Math.max(qx,0),Math.max(qy,0))+Math.min(Math.max(qx,qy),0)-r};
const une=(a,b,k)=>{if(k<.5)return Math.min(a,b);const h=Math.max(k-Math.abs(a-b),0)/k;return Math.min(a,b)-h*h*k/4};
const SEG={1:[3,0],2:[0,1],4:[1,2],8:[2,3],3:[3,1],6:[0,2],12:[1,3],9:[2,0],14:[0,3],13:[1,0],11:[2,1],7:[3,2],5:[3,0,1,2],10:[0,1,2,3]};
function contorno(fs){let x0=1e9,y0=1e9,x1=-1e9,y1=-1e9;for(const s of fs){x0=Math.min(x0,s.x);y0=Math.min(y0,s.y);x1=Math.max(x1,s.x+s.w);y1=Math.max(y1,s.y+s.h)}x0-=22;y0-=22;x1+=22;y1+=22;
 const p=Math.max(3,Math.sqrt((x1-x0)*(y1-y0)/14000)),W=Math.ceil((x1-x0)/p)+1,H=Math.ceil((y1-y0)/p)+1,f=new Float32Array(W*H);
 for(let j=0;j<H;j++)for(let i=0;i<W;i++){const X=x0+i*p,Y=y0+j*p;let v=rr(fs[0],X,Y);for(let n=1;n<fs.length;n++)v=une(v,rr(fs[n],X,Y),fs[n].k||0);f[j*W+i]=v}
 const nx=new Map(),pt=e=>{const c=e>>1,i=c%W,j=(c/W)|0,a=f[c],b=e&1?f[c+W]:f[c+1],t=a/(a-b);return e&1?[i*p,(j+t)*p]:[(i+t)*p,j*p]};
 for(let j=0;j<H-1;j++)for(let i=0;i<W-1;i++){const c=j*W+i,m=(f[c]<0)|(f[c+1]<0)<<1|(f[c+W+1]<0)<<2|(f[c+W]<0)<<3,s=SEG[m];if(!s)continue;const e=[c*2,(c+1)*2+1,(c+W)*2,c*2+1];for(let q=0;q<s.length;q+=2)nx.set(e[s[q]],e[s[q+1]])}
 let d='';while(nx.size){const i=nx.keys().next().value;let e=i;const P=[];while(nx.has(e)){P.push(pt(e));const n=nx.get(e);nx.delete(e);e=n}if(P.length<4)continue;const md=(a,b)=>`${((a[0]+b[0])/2).toFixed(1)} ${((a[1]+b[1])/2).toFixed(1)}`;d+='M'+md(P.at(-1),P[0]);for(let q=0;q<P.length;q++)d+=`Q${P[q][0].toFixed(1)} ${P[q][1].toFixed(1)} ${md(P[q],P[(q+1)%P.length])}`;d+='Z'}
 return{d,x:x0,y:y0,w:x1-x0,h:y1-y0}}
class Gota{constructor(z=14){this.v=document.createElement('div');this.v.className='gota';this.s=document.createElement('div');this.s.className='gota-fio';this.v.style.zIndex=this.s.style.zIndex=z;this.s.innerHTML='<svg width=100% height=100%><path fill=none /></svg>';st.append(this.v,this.s);this.p=this.s.firstChild.firstChild}
 pinta(fs){const c=contorno(fs);for(const e of[this.v,this.s]){e.style.left=c.x+'px';e.style.top=c.y+'px';e.style.width=c.w+'px';e.style.height=c.h+'px'}this.v.style.clipPath=`path("${c.d}")`;this.p.setAttribute('d',c.d)}
 fim(){this.v.remove();this.s.remove()}}
const mola=(t,w,z)=>{if(t<=0)return 0;const d=w*Math.sqrt(1-z*z);return 1-Math.exp(-z*w*t)*(Math.cos(d*t)+z*w/d*Math.sin(d*t))};
const suave=(a,b,x)=>{x=Math.min(1,Math.max(0,(x-a)/(b-a)));return x*x*(3-2*x)};
const cx=e=>{const r=e.getBoundingClientRect();return{x:r.left/esc,y:r.top/esc,w:r.width/esc,h:r.height/esc}};
const mix2=(a,b,t)=>a+(b-a)*t;
// origem -> destinos, cada destino nasce esticando e se solta
function nasce(origem,alvos,volta,fim){const g=new Gota(),o={...cx(origem),r:21},A=alvos.map(a=>({e:a.e,d:a.d||0,b:{x:a.e.offsetLeft,y:a.e.offsetTop,w:a.e.offsetWidth,h:a.e.offsetHeight,r:a.r},de:a.de}));origem.classList.add('liq');A.forEach(a=>a.e.classList.add('liq'));
 let t0=null,morto=false;const dur=(volta?.26:.62)+Math.max(...A.map(a=>a.d))*(volta?0:1);
 const acaba=(limpa=true)=>{if(morto)return;morto=true;g.fim();if(!$('.pill.drag'))origem.classList.remove('liq');A.forEach(a=>{a.e.classList.remove('liq');a.e.style.clipPath='';a.e.style.removeProperty('--c')});fim&&fim(limpa)};
 const q=n=>{if(morto)return;t0??=n;const T=(n-t0)/1000/lento;if(T>=dur)return acaba();const fs=[o];
  A.forEach((a,i)=>{const s=a.de!=null?fs[a.de+1]:o,b=a.b;let L,R,C,B,k,op;const t=T-a.d;if(!volta&&a.d&&t<=0){fs.push({...fs[a.de+1],k:0});a.e.style.clipPath='inset(50%)';return}
   if(volta){const u=suave(0,dur,T);L=mix2(b.x,o.x,u);R=mix2(b.x+b.w,o.x+o.w,u);C=mix2(b.y,o.y,Math.pow(u,1.25));B=mix2(b.y+b.h,o.y+o.h,Math.min(1,u*1.35));k=40*suave(0,.35,u);op=1-suave(0,.3,u)}
   else{const w=mola(t,15,.82),h=mola(t,16.5,.76),m=mola(t-.07,17,.86);const sx=a.de!=null?{x:b.x+6,y:s.y+6,w:b.w-12,h:b.h-8}:s;L=mix2(sx.x,b.x,w);R=mix2(sx.x+sx.w,b.x+b.w,w);C=mix2(sx.y,b.y,h);B=mix2(sx.y+sx.h,b.y+b.h,m);k=46*(1-suave(.26,.52,t));op=suave(.13,.34,t)}
   const f={x:L,y:C,w:Math.max(8,R-L),h:Math.max(8,B-C),k};f.r=mix2(b.r,21,volta?suave(0,1,T/dur):1-Math.min(1,mola(t,16,.9)));fs.push(f);
   a.e.style.clipPath=`inset(${f.y-b.y}px ${b.x+b.w-f.x-f.w}px ${b.y+b.h-f.y-f.h}px ${f.x-b.x}px round ${f.r}px)`;a.e.style.setProperty('--c',op)});
  g.pinta(fs);requestAnimationFrame(q)};
 requestAnimationFrame(q);return acaba}
