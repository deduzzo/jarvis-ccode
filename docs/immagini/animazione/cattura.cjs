const {chromium}=require(process.env.PLAYWRIGHT || 'playwright');
(async()=>{const b=await chromium.launch({channel:'chrome'});const p=await b.newPage({viewport:{width:1280,height:720},deviceScaleFactor:1});
await p.goto('file://'+__dirname+'/index.html');
const fps=12,T=24;const only=process.argv[2];
const times=only?only.split(',').map(Number):[...Array(T*fps).keys()].map(i=>i/fps);
for(const [i,t] of times.entries()){await p.evaluate(s=>tempo(s),t);await p.screenshot({path:only?`prova-${t}.png`:`f/${String(i).padStart(4,'0')}.png`});}
await b.close()})();
